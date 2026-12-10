//! The sole authored module registry: three server-configured repository roots, each holding the modules its modules.datom declares.
use crate::emission::{Emittable, RefreshOutcome, RefreshProgram};
#[cfg(feature = "datom")]
use crate::generated::ModuleDeclarations;
use crate::generated::{DeclaredNumber, ModuleDeclaration};
use crate::refresh::ProcessLauncher;
use crate::startup_metadata::{
    declared_placement, description, framed_source, instructions, sha256,
};
use signal_curriculum_nexus::{
    BodySha256, DeclaredPlacement, Module, ModuleIdentity, ModuleKind, ModuleReference,
    ModuleSubject, Number, ReferenceVersion, RepositoryName, ResolvedModule, Revision,
    SourceRelativePath, SourceRevision, SourceRoot, SourceSha256, Subversion, SubversionPrefix,
    Version,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[cfg(feature = "datom")]
pub mod offline;

/// Every module kind, in the order the kinds are declared.
pub const MODULE_KINDS: [ModuleKind; 11] = [
    ModuleKind::Spirit,
    ModuleKind::Intent,
    ModuleKind::Vision,
    ModuleKind::Knowledge,
    ModuleKind::Inquiry,
    ModuleKind::Compensation,
    ModuleKind::Role,
    ModuleKind::Raw,
    ModuleKind::Notion,
    ModuleKind::State,
    ModuleKind::Rationale,
];

/// The file at a source's root that declares the modules the source holds.
pub const DECLARATIONS_FILE: &str = "modules.datom";

/// A module kind as it is written in a module's name.
pub trait Worded {
    fn word(&self) -> &'static str;
}

pub trait IdentityText {
    fn identity_text(&self) -> Result<String, String>;
    fn authored_identity_text(&self, source: &Path) -> Result<String, String>;
}
impl IdentityText for ModuleIdentity {
    fn identity_text(&self) -> Result<String, String> {
        module_name(
            &self.module_kind,
            &self.module_subject,
            &self.number.version_name()?,
        )
    }

    fn authored_identity_text(&self, source: &Path) -> Result<String, String> {
        let name = source
            .file_stem()
            .filter(|_| {
                source
                    .extension()
                    .is_some_and(|extension| extension == "md")
            })
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("invalid module source path {}", source.display()))?;
        let identity = module_name(&self.module_kind, &self.module_subject, name)?;
        if identity.module_identity()?.number != self.number {
            return Err(format!(
                "module identity does not match source {}",
                source.display()
            ));
        }
        Ok(identity)
    }
}

fn module_name(
    kind: &ModuleKind,
    subject: &ModuleSubject,
    version: &str,
) -> Result<String, String> {
    if !valid_segment(&subject.0) {
        return Err(format!("invalid module subject {:?}", subject.0));
    }
    Ok(format!("{}:{}:{version}", kind.word(), subject.0))
}

pub trait ReferenceText {
    fn reference_text(&self) -> Result<String, String>;
}

impl ReferenceText for ModuleReference {
    fn reference_text(&self) -> Result<String, String> {
        let version = match &self.reference_version {
            ReferenceVersion::Single(version) => {
                if version.0 < 0 {
                    return Err(format!("version {} must be nonnegative", version.0));
                }
                version.0.to_string()
            }
            ReferenceVersion::Exact(number) => number.version_name()?,
            ReferenceVersion::Pair(prefix) => {
                let (version, subversion) = (prefix.version.0, prefix.subversion.0);
                if version < 0 || subversion < 0 {
                    return Err(format!(
                        "version {version}.{subversion} must have nonnegative components"
                    ));
                }
                format!("{version}.{subversion}")
            }
        };
        module_name(&self.module_kind, &self.module_subject, &version)
    }
}

pub trait ModuleReferenceConversion {
    fn module_reference(&self) -> Result<ModuleReference, String>;
}

impl ModuleReferenceConversion for str {
    fn module_reference(&self) -> Result<ModuleReference, String> {
        let parsed = ParsedReference::read(self)
            .ok_or_else(|| format!("invalid module reference {self}"))?;
        Ok(ModuleReference {
            module_kind: parsed.kind,
            module_subject: ModuleSubject(parsed.topic.into()),
            reference_version: parsed.version,
        })
    }
}

/// Converts the written identity of an admitted module to its concrete wire identity.
pub trait ModuleIdentityConversion {
    fn module_identity(&self) -> Result<ModuleIdentity, String>;
}
impl ModuleIdentityConversion for str {
    fn module_identity(&self) -> Result<ModuleIdentity, String> {
        let parsed = self
            .parsed_identity()
            .ok_or_else(|| format!("invalid module identity {self}"))?;
        Ok(ModuleIdentity {
            module_kind: parsed.kind,
            module_subject: ModuleSubject(parsed.topic.into()),
            number: parsed.number,
        })
    }
}
impl Worded for ModuleKind {
    fn word(&self) -> &'static str {
        match self {
            ModuleKind::Spirit => "spirit",
            ModuleKind::Intent => "intent",
            ModuleKind::Vision => "vision",
            ModuleKind::Knowledge => "knowledge",
            ModuleKind::Inquiry => "inquiry",
            ModuleKind::Compensation => "compensation",
            ModuleKind::Role => "role",
            ModuleKind::Raw => "raw",
            ModuleKind::Notion => "notion",
            ModuleKind::State => "state",
            ModuleKind::Rationale => "rationale",
        }
    }
}

/// A declaration that put no module in the registry, or a name it could not give.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclarationReport {
    pub declarations: PathBuf,
    pub name: String,
    pub finding: DeclarationFinding,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeclarationFinding {
    /// The declared file does not exist.
    Absent(PathBuf),
    /// The declared file is not a plain file inside the source, reached through no link.
    Unplaceable(PathBuf),
    /// The declared kind, subject and version make no valid name.
    InvalidName,
}
impl std::fmt::Display for DeclarationReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let declarations = self.declarations.display();
        let name = &self.name;
        match &self.finding {
            DeclarationFinding::Absent(file) => {
                write!(
                    formatter,
                    "{declarations}: {name}: no file {}",
                    file.display()
                )
            }
            DeclarationFinding::Unplaceable(file) => write!(
                formatter,
                "{declarations}: {name}: {} is not a plain file inside the source",
                file.display()
            ),
            DeclarationFinding::InvalidName => {
                write!(
                    formatter,
                    "{declarations}: {name} is not a valid module name"
                )
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillEntry {
    pub path: PathBuf,
    pub name: String,
    pub(crate) identity: ModuleIdentity,
    pub body: String,
    pub dependencies: Vec<String>,
    projectable: bool,
}
impl SkillEntry {
    fn verify_source(&self) -> Result<(), RegistryError> {
        if canonical(&self.path)? != self.path
            || fs::read(&self.path).map_err(|error| invalid(&self.path, error))?
                != self.body.as_bytes()
        {
            return Err(invalid(
                &self.path,
                "source changed since registry admission",
            ));
        }
        Ok(())
    }

    fn listed_module(&self) -> Module {
        Module {
            module_identity: self.identity.clone(),
            module_file: signal_curriculum_nexus::ModuleFile(
                self.path.to_string_lossy().into_owned(),
            ),
        }
    }
}

pub type ResolvedSkill = SkillEntry;
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillRegistry {
    entries: BTreeMap<String, SkillEntry>,
    roots: [PathBuf; 3],
    revisions: [String; 3],
    reports: Vec<DeclarationReport>,
}
#[derive(Debug, Error, Eq, PartialEq)]
pub enum RegistryError {
    #[error("invalid context source {path}: {message}")]
    InvalidSource { path: PathBuf, message: String },
    #[error("missing module {0}")]
    Missing(String),
    #[error("duplicate module {0}")]
    Duplicate(String),
    #[error("dependency cycle at {0}")]
    Cycle(String),
}
fn invalid(path: &Path, message: impl ToString) -> RegistryError {
    RegistryError::InvalidSource {
        path: path.into(),
        message: message.to_string(),
    }
}
fn canonical(path: &Path) -> Result<PathBuf, RegistryError> {
    fs::canonicalize(path).map_err(|e| invalid(path, e))
}
pub fn valid_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn valid_version(value: &str) -> bool {
    !value.is_empty()
        && (value == "0" || !value.starts_with('0'))
        && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn version_component(text: &str) -> Option<i64> {
    if !valid_version(text) {
        return None;
    }
    text.parse().ok()
}

struct ParsedIdentity<'a> {
    kind: ModuleKind,
    topic: &'a str,
    number: Number,
}

trait ParsesModuleIdentity {
    fn parsed_identity(&self) -> Option<ParsedIdentity<'_>>;
}

impl ParsesModuleIdentity for str {
    fn parsed_identity(&self) -> Option<ParsedIdentity<'_>> {
        let (kind, topic, version) = module_name_parts(self)?;
        let number = match read_reference_version(version)? {
            ReferenceVersion::Single(version) => legacy_number(version),
            ReferenceVersion::Exact(number) => number,
            ReferenceVersion::Pair(_) => return None,
        };
        Some(ParsedIdentity {
            kind,
            topic,
            number,
        })
    }
}

fn module_name_parts(text: &str) -> Option<(ModuleKind, &str, &str)> {
    let (kind, rest) = text.split_once(':')?;
    let (topic, version) = rest.split_once(':')?;
    let kind = MODULE_KINDS
        .iter()
        .find(|known| known.word() == kind)?
        .clone();
    valid_segment(topic).then_some((kind, topic, version))
}

struct ParsedReference<'a> {
    kind: ModuleKind,
    topic: &'a str,
    version: ReferenceVersion,
}

impl<'a> ParsedReference<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let (kind, topic, version) = module_name_parts(text)?;
        Some(Self {
            kind,
            topic,
            version: read_reference_version(version)?,
        })
    }
}

fn read_reference_version(text: &str) -> Option<ReferenceVersion> {
    if let Some((version, rest)) = text.split_once('.') {
        let version = Version(version_component(version)?);
        return if let Some((subversion, revision)) = rest.split_once('.') {
            Some(ReferenceVersion::Exact(Number {
                version,
                subversion: Subversion(version_component(subversion)?),
                revision: Revision(version_component(revision)?),
            }))
        } else {
            Some(ReferenceVersion::Pair(SubversionPrefix {
                version,
                subversion: Subversion(version_component(rest)?),
            }))
        };
    }
    Some(ReferenceVersion::Single(Version(version_component(text)?)))
}

trait NamesModuleVersion {
    fn version_name(&self) -> Result<String, String>;
}

impl NamesModuleVersion for Number {
    fn version_name(&self) -> Result<String, String> {
        let (version, subversion, revision) = (self.version.0, self.subversion.0, self.revision.0);
        if version < 0 || subversion < 0 || revision < 0 {
            return Err(format!(
                "version {version}.{subversion}.{revision} must have nonnegative components"
            ));
        }
        Ok(format!("{version}.{subversion}.{revision}"))
    }
}

impl NamesModuleVersion for DeclaredNumber {
    fn version_name(&self) -> Result<String, String> {
        match self {
            Self::Single(version) if version.0 >= 0 => Ok(version.0.to_string()),
            Self::Single(version) => Err(format!("version {} must be nonnegative", version.0)),
            Self::Number(number) => number.version_name(),
        }
    }
}

/// The file names a declaration may name. A legacy `Single.N` names `N.md`
/// or, once its file carries three numbers, `N.0.0.md`; either way its
/// identity is `N.0.0` and its written ID stays `kind:topic:N`. An explicit
/// `Number` names only its own dotted file.
trait NamesModuleFile {
    fn file_names(&self) -> Result<Vec<String>, String>;
}

impl NamesModuleFile for DeclaredNumber {
    fn file_names(&self) -> Result<Vec<String>, String> {
        let version_name = self.version_name()?;
        Ok(match self {
            Self::Single(_) => vec![
                format!("{version_name}.md"),
                format!("{version_name}.0.0.md"),
            ],
            Self::Number(_) => vec![format!("{version_name}.md")],
        })
    }
}

trait DeclaresModuleIdentity {
    fn declared_identity(&self) -> Result<String, String>;
    fn concrete_identity(&self) -> Option<ModuleIdentity>;
}

impl DeclaresModuleIdentity for ModuleDeclaration {
    fn declared_identity(&self) -> Result<String, String> {
        let identity = &self.declared_module_identity;
        let version = identity.declared_number.version_name()?;
        Ok(format!(
            "{}:{}:{version}",
            identity.module_kind.word(),
            identity.module_subject.0
        ))
    }

    fn concrete_identity(&self) -> Option<ModuleIdentity> {
        let declared = &self.declared_module_identity;
        let number = match &declared.declared_number {
            DeclaredNumber::Single(version) => legacy_number(*version),
            DeclaredNumber::Number(number) => number.clone(),
        };
        valid_segment(&declared.module_subject.0).then(|| ModuleIdentity {
            module_kind: declared.module_kind.clone(),
            module_subject: declared.module_subject.clone(),
            number,
        })
    }
}

fn legacy_number(version: Version) -> Number {
    Number {
        version,
        subversion: Subversion(0),
        revision: Revision(0),
    }
}

pub fn valid_id(value: &str) -> bool {
    value.parsed_identity().is_some()
}

pub fn valid_reference(value: &str) -> bool {
    ParsedReference::read(value).is_some()
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceConfiguration {
    pub roots: [PathBuf; 3],
    pub refresh_program: RefreshProgram,
}
impl SourceConfiguration {
    pub fn from_environment() -> Result<Self, String> {
        if std::env::var("CURRICULUM_CONTEXT_LAYOUT").as_deref() != Ok("2") {
            return Err("only authored context layout 2 is supported".into());
        }
        let mut roots: [PathBuf; 3] = Default::default();
        for (i, root) in [
            "CURRICULUM_PSYCHES_REPOSITORY_DIR",
            "CURRICULUM_MIND_CONTEXT_DIR",
            "CURRICULUM_FIELD_CONTEXT_DIR",
        ]
        .iter()
        .enumerate()
        {
            roots[i] = std::env::var_os(root)
                .map(PathBuf::from)
                .ok_or_else(|| format!("missing {root}"))?;
        }
        let refresh_program = std::env::var_os("CURRICULUM_CONTEXT_REFRESH_PROGRAM")
            .ok_or_else(|| "missing CURRICULUM_CONTEXT_REFRESH_PROGRAM".to_owned())?
            .into_string()
            .map(RefreshProgram)
            .map_err(|_| "CURRICULUM_CONTEXT_REFRESH_PROGRAM is not UTF-8".to_owned())?;
        Ok(Self {
            roots,
            refresh_program,
        })
    }
    pub fn read(&self) -> Result<SkillRegistry, RegistryError> {
        let program = Path::new(&self.refresh_program.0);
        match self.refresh_program.emit(&ProcessLauncher) {
            RefreshOutcome::Refreshed => {}
            RefreshOutcome::Failed => return Err(invalid(program, "context refresh failed")),
            RefreshOutcome::Unstarted(error) => {
                return Err(invalid(
                    program,
                    format!("refresh current context: {error}"),
                ));
            }
        }
        let revisions = self
            .roots
            .iter()
            .map(|root| repository_revision(root))
            .collect::<Result<Vec<_>, _>>()?;
        let revisions: [String; 3] = revisions.try_into().expect("three source roots");
        SkillRegistry::from_context_repositories(&self.roots, &revisions)
    }
}

fn repository_revision(root: &Path) -> Result<String, RegistryError> {
    let head_path = root.join(".git/HEAD");
    let head = fs::read_to_string(&head_path)
        .map_err(|e| invalid(&head_path, format!("read current Git revision: {e}")))?;
    let value = head.trim();
    let revision = if let Some(reference) = value.strip_prefix("ref: ") {
        if !reference.starts_with("refs/heads/")
            || reference
                .split('/')
                .any(|part| part == ".." || part.is_empty())
        {
            return Err(invalid(root, "Git HEAD is not a local branch"));
        }
        let reference_path = root.join(".git").join(reference);
        match fs::read_to_string(&reference_path) {
            Ok(revision) => revision.trim().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let packed = fs::read_to_string(root.join(".git/packed-refs"))
                    .map_err(|e| invalid(root, format!("read packed Git refs: {e}")))?;
                packed
                    .lines()
                    .find_map(|line| {
                        let mut fields = line.split_whitespace();
                        let revision = fields.next()?;
                        let name = fields.next()?;
                        (name == reference).then(|| revision.to_owned())
                    })
                    .ok_or_else(|| invalid(root, "current Git branch has no commit"))?
            }
            Err(error) => return Err(invalid(&reference_path, error)),
        }
    } else {
        value.to_owned()
    };
    if revision.len() != 40
        || !revision
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid(
            root,
            "current Git revision must be 40 lowercase hex",
        ));
    }
    Ok(revision)
}

impl SkillRegistry {
    pub fn from_context_repositories(
        input: &[PathBuf; 3],
        revisions: &[String; 3],
    ) -> Result<Self, RegistryError> {
        let roots = [
            canonical(&input[0])?,
            canonical(&input[1])?,
            canonical(&input[2])?,
        ];
        let mut declarations = Vec::new();
        for (i, root) in roots.iter().enumerate() {
            if revisions[i].len() != 40
                || !revisions[i]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(invalid(
                    root,
                    "immutable source revision must be 40 lowercase hex",
                ));
            }
            if roots
                .iter()
                .enumerate()
                .any(|(j, r)| i != j && (root.starts_with(r) || r.starts_with(root)))
            {
                return Err(invalid(root, "repository roots overlap"));
            }
            declarations.extend(
                read_declarations(root)?
                    .into_iter()
                    .map(|declaration| (i, declaration)),
            );
        }
        let mut identities = HashSet::new();
        let mut declared_files = BTreeMap::new();
        for (root_index, declaration) in &declarations {
            let identity = declaration
                .declared_identity()
                .map_err(|message| invalid(&roots[*root_index].join(DECLARATIONS_FILE), message))?;
            if let Some(concrete) = declaration.concrete_identity()
                && !identities.insert(concrete)
            {
                return Err(RegistryError::Duplicate(identity));
            }
            let file = (*root_index, declaration.module_file.0.clone());
            if let Some(first) = declared_files.insert(file, identity.clone()) {
                return Err(invalid(
                    &roots[*root_index].join(DECLARATIONS_FILE),
                    format!("{first} and {identity} declare the same source file"),
                ));
            }
        }
        let mut entries = BTreeMap::new();
        let mut reports = Vec::new();
        for (root_index, declaration) in declarations {
            admit(&roots[root_index], declaration, &mut entries, &mut reports)?;
        }
        let registry = Self {
            entries,
            roots,
            revisions: revisions.clone(),
            reports,
        };
        registry.validate_dependencies()?;
        Ok(registry)
    }
    /// The declarations that put no module in the registry, as reported when the sources were read.
    pub fn reports(&self) -> &[DeclarationReport] {
        &self.reports
    }
    /// Resolve the requested bindings without following their dependencies.
    /// Exactness is determined by each reference, not by this traversal.
    pub fn resolve_exact(&self, ids: &[String]) -> Result<Vec<ResolvedSkill>, RegistryError> {
        let mut seen_bindings = BTreeSet::new();
        self.unique_bindings(ids.iter().map(|id| {
            if !seen_bindings.insert(id) {
                return Err(RegistryError::Duplicate(id.clone()));
            }
            self.resolve_binding(id)
        }))
    }
    pub fn resolved_exact_sources(
        &self,
        ids: &[String],
    ) -> Result<Vec<ResolvedModule>, RegistryError> {
        self.resolve_exact(ids)?
            .iter()
            .map(|s| self.describe(s))
            .collect()
    }
    pub fn resolved_sources(&self, ids: &[String]) -> Result<Vec<ResolvedModule>, RegistryError> {
        self.expand_skills(ids)?
            .iter()
            .map(|s| self.describe(s))
            .collect()
    }

    /// The verified inventory, keeping the declaration spelling alongside its
    /// concrete identity and source. A file's basename cannot supply the spelling.
    pub fn admitted_sources(&self) -> Result<Vec<&ResolvedSkill>, RegistryError> {
        self.entries
            .values()
            .map(|skill| {
                skill.verify_source()?;
                Ok(skill)
            })
            .collect()
    }

    /// Lists each admitted module once, preserving its actual identity and file.
    pub fn listed_modules(&self) -> Result<Vec<Module>, RegistryError> {
        Ok(self
            .admitted_sources()?
            .into_iter()
            .map(SkillEntry::listed_module)
            .collect())
    }

    pub fn listed_modules_verbose(
        &self,
    ) -> Result<Vec<signal_curriculum_nexus::ModuleDescription>, RegistryError> {
        self.admitted_sources()?
            .into_iter()
            .map(|skill| {
                let module = skill.listed_module();
                let value = description(&skill.body)
                    .map_err(|e| invalid(&skill.path, format!("{} ({})", skill.name, e)))?;
                Ok(signal_curriculum_nexus::ModuleDescription {
                    module,
                    description_text: signal_curriculum_nexus::DescriptionText(value),
                })
            })
            .collect()
    }
    pub(crate) fn describe(&self, skill: &ResolvedSkill) -> Result<ResolvedModule, RegistryError> {
        skill.verify_source()?;
        let i = self
            .roots
            .iter()
            .position(|r| skill.path.starts_with(r))
            .ok_or_else(|| invalid(&skill.path, "outside configured roots"))?;
        let text = instructions(&skill.body).map_err(|e| invalid(&skill.path, e))?;
        Ok(ResolvedModule {
            module_identity: skill.identity.clone(),
            repository_name: RepositoryName(
                ["psyche-belief", "mind-belief", "field-belief"][i].into(),
            ),
            source_revision: SourceRevision(self.revisions[i].clone()),
            source_root: SourceRoot(self.roots[i].to_string_lossy().into_owned()),
            source_relative_path: SourceRelativePath(
                skill
                    .path
                    .strip_prefix(&self.roots[i])
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            ),
            declared_placement: DeclaredPlacement(declared_placement(&skill.body).into()),
            source_sha256: SourceSha256(sha256(skill.body.as_bytes())),
            body_sha256: BodySha256(sha256(text.as_bytes())),
            string: text.to_owned(),
            string_vector: skill.dependencies.clone(),
        })
    }
    fn validate_dependencies(&self) -> Result<(), RegistryError> {
        let mut visiting = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut output = Vec::new();
        // Inventory entries are already selected. A short spelling must not
        // switch this check to a newer sibling and hide this entry's errors.
        for identity in self.entries.keys() {
            self.visit(identity, &mut visiting, &mut seen, &mut output)?;
        }
        Ok(())
    }

    fn visit(
        &self,
        identity: &str,
        visiting: &mut BTreeSet<String>,
        seen: &mut BTreeSet<String>,
        output: &mut Vec<ResolvedSkill>,
    ) -> Result<(), RegistryError> {
        if seen.contains(identity) {
            return Ok(());
        }
        if !visiting.insert(identity.into()) {
            return Err(RegistryError::Cycle(identity.into()));
        }
        let source = self
            .entries
            .get(identity)
            .ok_or_else(|| RegistryError::Missing(identity.into()))?;
        for dependency in &source.dependencies {
            let actual = self.resolve_binding(dependency)?;
            self.visit(&actual.name, visiting, seen, output)?;
        }
        visiting.remove(identity);
        seen.insert(identity.into());
        output.push(source.clone());
        Ok(())
    }
}

pub(crate) trait ResolvesBindings {
    fn resolve_binding(&self, binding: &str) -> Result<&SkillEntry, RegistryError>;
}

trait SelectsConcreteVersion {
    fn selects(&self, actual: &Number) -> bool;
}

impl SelectsConcreteVersion for ReferenceVersion {
    fn selects(&self, actual: &Number) -> bool {
        match self {
            Self::Single(version) => *version == actual.version,
            Self::Pair(prefix) => {
                prefix.version == actual.version && prefix.subversion == actual.subversion
            }
            Self::Exact(number) => number == actual,
        }
    }
}

fn version_order(number: &Number) -> (Version, Subversion, Revision) {
    (number.version, number.subversion, number.revision)
}

impl ResolvesBindings for SkillRegistry {
    fn resolve_binding(&self, binding: &str) -> Result<&SkillEntry, RegistryError> {
        let requested = binding
            .module_reference()
            .map_err(|_| RegistryError::Missing(binding.into()))?;
        self.resolve_reference(&requested, binding)
    }
}

impl SkillRegistry {
    pub(crate) fn resolve_reference(
        &self,
        requested: &ModuleReference,
        spelling: &str,
    ) -> Result<&SkillEntry, RegistryError> {
        self.entries
            .values()
            .filter(|module| {
                let actual = &module.identity;
                actual.module_kind == requested.module_kind
                    && actual.module_subject == requested.module_subject
                    && requested.reference_version.selects(&actual.number)
            })
            .map(|module| (version_order(&module.identity.number), module))
            .max_by_key(|(number, _)| *number)
            .map(|(_, module)| module)
            .ok_or_else(|| RegistryError::Missing(spelling.into()))
    }

    pub(crate) fn unique_bindings<'a>(
        &self,
        bindings: impl IntoIterator<Item = Result<&'a SkillEntry, RegistryError>>,
    ) -> Result<Vec<ResolvedSkill>, RegistryError> {
        let mut seen = BTreeSet::new();
        let mut selected = Vec::new();
        for binding in bindings {
            let module = binding?;
            if seen.insert(&module.name) {
                selected.push(module.clone());
            }
        }
        Ok(selected)
    }

    pub(crate) fn expand_bindings<'a>(
        &self,
        bindings: impl IntoIterator<Item = Result<&'a SkillEntry, RegistryError>>,
    ) -> Result<Vec<ResolvedSkill>, RegistryError> {
        let mut visiting = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut output = Vec::new();
        for actual in bindings {
            self.visit(&actual?.name, &mut visiting, &mut seen, &mut output)?;
        }
        Ok(output)
    }
}

pub trait ExpandsSkills {
    fn expand_skills(&self, roots: &[String]) -> Result<Vec<ResolvedSkill>, RegistryError>;
    fn skill_names(&self) -> Result<Vec<String>, RegistryError>;
    fn actual_skills(&self) -> Vec<ResolvedSkill>;
}
impl ExpandsSkills for SkillRegistry {
    fn expand_skills(&self, roots: &[String]) -> Result<Vec<ResolvedSkill>, RegistryError> {
        self.expand_bindings(roots.iter().map(|root| self.resolve_binding(root)))
    }
    fn skill_names(&self) -> Result<Vec<String>, RegistryError> {
        Ok(self.entries.keys().cloned().collect())
    }
    fn actual_skills(&self) -> Vec<ResolvedSkill> {
        self.entries.values().cloned().collect()
    }
}

/// Projects the authoritative registry into plain harness skill directories.
/// All source text comes from the resolved registry; this code never scans a
/// second skill repository or follows generated symlinks.
pub mod workspace {
    use super::{RegistryError, ResolvedSkill, SkillRegistry, invalid, sha256};
    use crate::generated::{
        DeploymentDestination, ProjectionCandidate, PublishedContentDigest,
        PublishedInventoryDigest, RendererVersion, RepositoryRevision, SkillDirectory,
    };
    use signal_curriculum_nexus::{RepositoryName, SourceRevision, Target};
    use std::{
        collections::BTreeMap,
        fs,
        io::Write,
        path::{Component, Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    pub const RENDERER_VERSION: &str = "curriculum-workspace-projector-v2";

    /// Every directory a projection writes each module into.
    const SKILL_DIRECTORIES: [SkillDirectory; 4] = [
        SkillDirectory::Claude,
        SkillDirectory::Agents,
        SkillDirectory::Pi,
        SkillDirectory::OpenCode,
    ];

    /// A skill directory sits at its path under the workspace, and the
    /// harness reading it is the target its modules are rendered for.
    trait PlacesSkills {
        fn path(&self) -> &'static str;
        fn target(&self) -> Target;
    }

    impl PlacesSkills for SkillDirectory {
        fn path(&self) -> &'static str {
            match self {
                SkillDirectory::Claude => ".claude/skills",
                SkillDirectory::Agents => ".agents/skills",
                SkillDirectory::Codex => ".codex/skills",
                SkillDirectory::Pi => ".pi/skills",
                SkillDirectory::OpenCode => ".opencode/skills",
            }
        }

        fn target(&self) -> Target {
            match self {
                SkillDirectory::Claude => Target::Claude,
                SkillDirectory::Agents | SkillDirectory::Codex => Target::Codex,
                SkillDirectory::Pi => Target::Pi,
                SkillDirectory::OpenCode => Target::OpenCode,
            }
        }
    }

    /// A module's whole source, frontmatter included, rendered for a target.
    trait RendersSkill {
        fn render(&self, skill: &ResolvedSkill) -> Result<String, RegistryError>;
    }

    impl RendersSkill for Target {
        fn render(&self, skill: &ResolvedSkill) -> Result<String, RegistryError> {
            let mut rendered = String::new();
            let mut branches = Vec::<(bool, bool)>::new();
            let mut raw = false;

            for (index, line) in skill.body.split_inclusive('\n').enumerate() {
                let line_number = index + 1;
                let directive = line.trim();
                if raw {
                    if directive == "{% endraw %}" {
                        raw = false;
                    } else if branches.iter().all(|(selected, _)| *selected) {
                        rendered.push_str(line);
                    }
                    continue;
                }

                let selected = match directive {
                    "{% if claude %}" => Some(*self == Target::Claude),
                    "{% if codex %}" => Some(*self == Target::Codex),
                    "{% if opencode %}" => Some(*self == Target::OpenCode),
                    "{% if pi %}" => Some(*self == Target::Pi),
                    "{% raw %}" => {
                        raw = true;
                        continue;
                    }
                    "{% endraw %}" => {
                        return Err(invalid(
                            &skill.path,
                            format!("line {line_number}: endraw without raw"),
                        ));
                    }
                    "{% else %}" => {
                        let Some((selected, saw_else)) = branches.last_mut() else {
                            return Err(invalid(
                                &skill.path,
                                format!("line {line_number}: else without if"),
                            ));
                        };
                        if *saw_else {
                            return Err(invalid(
                                &skill.path,
                                format!("line {line_number}: repeated else"),
                            ));
                        }
                        *selected = !*selected;
                        *saw_else = true;
                        continue;
                    }
                    "{% endif %}" => {
                        if branches.pop().is_none() {
                            return Err(invalid(
                                &skill.path,
                                format!("line {line_number}: endif without if"),
                            ));
                        }
                        continue;
                    }
                    _ => None,
                };
                if let Some(selected) = selected {
                    branches.push((selected, false));
                    continue;
                }
                if branches.iter().all(|(selected, _)| *selected) {
                    if *self == Target::Claude && directive == "user-only: true" {
                        rendered.push_str("disable-model-invocation: true\n");
                    } else {
                        rendered.push_str(line);
                    }
                }
            }

            if !branches.is_empty() || raw {
                return Err(invalid(
                    &skill.path,
                    "unclosed target conditional or raw block",
                ));
            }
            if *self == Target::OpenCode {
                let name = format!("name: {}\n", skill.name);
                rendered = match rendered.strip_prefix("---\n") {
                    Some(rest) => format!("---\n{name}{rest}"),
                    None => format!("---\n{name}---\n{rendered}"),
                };
            }
            Ok(rendered)
        }
    }

    pub struct WorkspaceProjector {
        root: PathBuf,
    }

    impl WorkspaceProjector {
        pub fn new(root: impl Into<PathBuf>) -> Self {
            Self { root: root.into() }
        }

        pub fn write(&self, registry: &SkillRegistry) -> Result<(), RegistryError> {
            self.project(registry).map(|_| ())
        }

        pub fn project(
            &self,
            registry: &SkillRegistry,
        ) -> Result<ProjectionCandidate, RegistryError> {
            fs::create_dir_all(&self.root).map_err(|e| invalid(&self.root, e))?;
            let skills = registry
                .entries
                .values()
                .filter(|skill| skill.projectable)
                .cloned()
                .collect::<Vec<_>>();
            let ids = skills
                .iter()
                .map(|skill| skill.name.clone())
                .collect::<Vec<_>>();
            let modules = skills
                .iter()
                .map(|skill| registry.describe(skill))
                .collect::<Result<Vec<_>, _>>()?;
            let mut outputs = BTreeMap::<PathBuf, String>::new();
            for directory in &SKILL_DIRECTORIES {
                self.remove_stale(directory, &ids)?;
            }
            // Retire the duplicate Codex surface only where our prior
            // inventory proves ownership. Leave unrelated entries in place.
            self.remove_stale(&SkillDirectory::Codex, &[])?;
            if self.safe(Path::new("modules"))?.is_file() {
                let root = self.safe(Path::new(SkillDirectory::Codex.path()))?;
                match fs::remove_dir(&root) {
                    Ok(()) => (),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                        ) => {}
                    Err(error) => return Err(invalid(&root, error)),
                }
            }
            for skill in &skills {
                for directory in &SKILL_DIRECTORIES {
                    let relative = Path::new(directory.path())
                        .join(&skill.name)
                        .join("SKILL.md");
                    outputs.insert(relative, directory.target().render(skill)?);
                }
                if user_only(&skill.body) {
                    for directory in SKILL_DIRECTORIES
                        .iter()
                        .filter(|directory| directory.target() == Target::Codex)
                    {
                        outputs.insert(
                            Path::new(directory.path())
                                .join(&skill.name)
                                .join("agents/openai.yaml"),
                            "policy:\n  allow_implicit_invocation: false\n".into(),
                        );
                    }
                }
            }
            let inventory = skills
                .iter()
                .zip(&modules)
                .map(|(skill, module)| {
                    format!(
                        "{} {} {}\n",
                        skill.name, module.source_revision.0, module.source_relative_path.0
                    )
                })
                .collect::<String>();
            outputs.insert(PathBuf::from("modules"), inventory.clone());
            let mut content_manifest = String::new();
            for (relative, contents) in &outputs {
                content_manifest.push_str(&format!(
                    "{} {}\n",
                    relative.to_string_lossy(),
                    sha256(contents.as_bytes())
                ));
            }
            for (relative, contents) in &outputs {
                let path = self.safe(relative)?;
                let parent = path.parent().expect("skill output parent");
                fs::create_dir_all(parent).map_err(|e| invalid(parent, e))?;
                write_atomic(&path, contents.clone())?;
            }
            let destination = fs::canonicalize(&self.root).map_err(|e| invalid(&self.root, e))?;
            let repositories = registry
                .roots
                .iter()
                .zip(registry.revisions.iter())
                .enumerate()
                .map(|(index, (_root, revision))| RepositoryRevision {
                    repository_name: RepositoryName(
                        ["psyche-context", "mind-context", "field-context"][index].into(),
                    ),
                    source_revision: SourceRevision(revision.clone()),
                })
                .collect();
            Ok(ProjectionCandidate {
                deployment_destination: DeploymentDestination(
                    destination.to_string_lossy().into_owned(),
                ),
                repository_revision_vector: repositories,
                published_inventory_digest: PublishedInventoryDigest(sha256(inventory.as_bytes())),
                published_content_digest: PublishedContentDigest(sha256(
                    content_manifest.as_bytes(),
                )),
                renderer_version: RendererVersion(RENDERER_VERSION.into()),
            })
        }

        fn remove_stale(
            &self,
            directory: &SkillDirectory,
            current: &[String],
        ) -> Result<(), RegistryError> {
            // A prior inventory is the ownership receipt. Without one, existing
            // directories may belong to the user and are left untouched.
            let inventory = self.safe(Path::new("modules"))?;
            let previous = match fs::read_to_string(&inventory) {
                Ok(text) => text
                    .lines()
                    .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
                    .collect::<Vec<_>>(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(invalid(&inventory, error)),
            };
            let surface = self.safe(Path::new(directory.path()))?;
            let entries = match fs::read_dir(&surface) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(invalid(&surface, e)),
            };
            for entry in entries {
                let entry = entry.map_err(|e| invalid(&surface, e))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                let metadata = fs::symlink_metadata(&path).map_err(|e| invalid(&path, e))?;
                if previous.iter().any(|id| id == &name)
                    && !current.iter().any(|id| id == &name)
                    && !metadata.file_type().is_symlink()
                    && metadata.is_dir()
                {
                    for generated in ["SKILL.md", "agents/openai.yaml"] {
                        // A receipt for the module is not title to arbitrary
                        // files sharing its directory.
                        let file =
                            self.safe(&Path::new(directory.path()).join(&name).join(generated))?;
                        match fs::remove_file(&file) {
                            Ok(()) => (),
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                            Err(error) => return Err(invalid(&file, error)),
                        }
                    }
                    for empty in [path.join("agents"), path] {
                        match fs::remove_dir(&empty) {
                            Ok(()) => (),
                            Err(error)
                                if matches!(
                                    error.kind(),
                                    std::io::ErrorKind::NotFound
                                        | std::io::ErrorKind::DirectoryNotEmpty
                                ) => {}
                            Err(error) => return Err(invalid(&empty, error)),
                        }
                    }
                }
            }
            Ok(())
        }

        fn safe(&self, relative: &Path) -> Result<PathBuf, RegistryError> {
            if relative.is_absolute()
                || relative
                    .components()
                    .any(|component| !matches!(component, Component::Normal(_)))
            {
                return Err(invalid(relative, "workspace output escapes its root"));
            }
            let root = fs::canonicalize(&self.root).map_err(|e| invalid(&self.root, e))?;
            let components = relative.components().collect::<Vec<_>>();
            let mut path = root;
            for (index, component) in components.iter().enumerate() {
                path.push(component.as_os_str());
                match fs::symlink_metadata(&path) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        return Err(invalid(&path, "workspace output crosses a symlink"));
                    }
                    Ok(metadata) if index + 1 < components.len() && !metadata.is_dir() => {
                        return Err(invalid(&path, "workspace output parent is not a directory"));
                    }
                    Ok(_) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(invalid(&path, error)),
                }
            }
            Ok(path)
        }
    }

    fn write_atomic(path: &Path, contents: String) -> Result<(), RegistryError> {
        let parent = path.parent().expect("workspace output parent");
        let mut temporary = None;
        for _ in 0..16 {
            let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let candidate = parent.join(format!(".curriculum-{}-{serial}.tmp", std::process::id()));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(mut file) => {
                    if let Err(error) = file.write_all(contents.as_bytes()) {
                        let _ = fs::remove_file(&candidate);
                        return Err(invalid(&candidate, error));
                    }
                    if let Err(error) = fs::rename(&candidate, path) {
                        let _ = fs::remove_file(&candidate);
                        return Err(invalid(path, error));
                    }
                    temporary = Some(());
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(invalid(&candidate, error)),
            }
        }
        if temporary.is_none() {
            return Err(invalid(path, "cannot allocate an atomic output file"));
        }
        Ok(())
    }

    fn user_only(body: &str) -> bool {
        body.strip_prefix("---\n")
            .and_then(|body| body.split_once("\n---\n"))
            .is_some_and(|(frontmatter, _)| {
                frontmatter
                    .lines()
                    .any(|line| line.trim() == "user-only: true")
            })
    }
}
/// Reads the declarations of the source at this root: its modules.datom, whole.
#[cfg(feature = "datom")]
fn read_declarations(root: &Path) -> Result<Vec<ModuleDeclaration>, RegistryError> {
    use datom_codec::{Actualizing, Budget, Datomizable, Potential};
    use protos::{Protosizable, ReaderBudget, Textualizable};
    let path = root.join(DECLARATIONS_FILE);
    let metadata = fs::symlink_metadata(&path).map_err(|e| invalid(&path, e))?;
    if !metadata.is_file() {
        return Err(invalid(&path, "declarations must be a plain file"));
    }
    let text = fs::read_to_string(&path).map_err(|e| invalid(&path, e))?;
    Potential::<ModuleDeclarations>::from(text)
        .actualize(&mut Budget {
            remaining: 1_048_576,
            reader: ReaderBudget::try_from(1_048_576).expect("a constant reader budget"),
            depth: 0,
            maximum_depth: 1024,
        })
        .map(|ModuleDeclarations(declarations)| declarations)
        .map_err(|e| invalid(&path, e.datomize(vec![]).protosize().textualize()))
}
#[cfg(not(feature = "datom"))]
fn read_declarations(root: &Path) -> Result<Vec<ModuleDeclaration>, RegistryError> {
    Err(invalid(
        &root.join(DECLARATIONS_FILE),
        "source declarations require the datom package feature",
    ))
}

/// Gives the declaration's identity to its correspondingly named file.
/// Recoverable source findings are reported; malformed declarations and
/// duplicate identities refuse the registry.
fn admit(
    root: &Path,
    declaration: ModuleDeclaration,
    entries: &mut BTreeMap<String, SkillEntry>,
    reports: &mut Vec<DeclarationReport>,
) -> Result<(), RegistryError> {
    let declarations = root.join(DECLARATIONS_FILE);
    let mut report = |name: String, finding| {
        reports.push(DeclarationReport {
            declarations: declarations.clone(),
            name,
            finding,
        })
    };
    let name = declaration
        .declared_identity()
        .map_err(|message| invalid(&declarations, message))?;
    let file_names = declaration
        .declared_module_identity
        .declared_number
        .file_names()
        .map_err(|message| invalid(&declarations, message))?;
    let relative = Path::new(&declaration.module_file.0);
    let file_name = relative.file_name().and_then(|file| file.to_str());
    if !file_names
        .iter()
        .any(|expected| Some(expected.as_str()) == file_name)
    {
        return Err(invalid(
            &declarations,
            format!(
                "{name}: declared file {} must be named {}",
                relative.display(),
                file_names.join(" or ")
            ),
        ));
    }
    let path = root.join(relative);
    let placeable = !declaration.module_file.0.is_empty()
        && relative
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)));
    let placed = match fs::canonicalize(&path) {
        _ if !placeable => Err(DeclarationFinding::Unplaceable(relative.into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(DeclarationFinding::Absent(relative.into()))
        }
        Err(e) => return Err(invalid(&path, e)),
        Ok(actual) if actual != path || !actual.is_file() => {
            Err(DeclarationFinding::Unplaceable(relative.into()))
        }
        Ok(actual) => Ok(actual),
    };
    let path = match placed {
        Ok(path) => path,
        Err(finding) => {
            report(name, finding);
            return Ok(());
        }
    };
    let Some(identity) = declaration.concrete_identity() else {
        report(name, DeclarationFinding::InvalidName);
        return Ok(());
    };
    if entries.contains_key(&name) {
        return Err(RegistryError::Duplicate(name));
    }
    if let Some(held) = entries.values().find(|entry| entry.path == path) {
        return Err(invalid(
            &declarations,
            format!("{} and {name} declare the same source file", held.name),
        ));
    }
    let text = fs::read_to_string(&path).map_err(|e| invalid(&path, e))?;
    let (header, _) = framed_source(&text).map_err(|e| invalid(&path, e))?;
    let visibility =
        crate::startup_metadata::Visibility::from_header(header).map_err(|e| invalid(&path, e))?;
    let projectable = visibility == crate::startup_metadata::Visibility::Skill
        && matches!(
            declaration.declared_module_identity.module_kind,
            ModuleKind::Vision | ModuleKind::Knowledge | ModuleKind::Role | ModuleKind::State
        );
    let dependencies = dependencies(&path, &text)?;
    entries.insert(
        name.clone(),
        SkillEntry {
            path,
            name,
            identity,
            body: text,
            dependencies,
            projectable,
        },
    );
    Ok(())
}

fn dependencies(path: &Path, body: &str) -> Result<Vec<String>, RegistryError> {
    let Some((header, _)) = body
        .strip_prefix("---\n")
        .and_then(|b| b.split_once("\n---\n"))
    else {
        return Ok(vec![]);
    };
    let Some(value) = header.lines().find_map(|l| l.strip_prefix("dependencies:")) else {
        return Ok(vec![]);
    };
    let value = value.trim();
    let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
        return Err(invalid(path, "dependencies must be an inline ID list"));
    };
    let ids: Vec<String> = inner
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let mut seen = BTreeSet::new();
    if ids
        .iter()
        .any(|id| !valid_reference(id) || !seen.insert(id))
    {
        return Err(invalid(path, "invalid or duplicate dependency ID"));
    }
    Ok(ids)
}
