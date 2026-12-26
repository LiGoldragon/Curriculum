//! The sole authored module registry: three server-configured repository roots, each holding the modules its modules.datom declares.
use crate::generated::ModuleDeclarations;
use crate::generated::{DeclaredNumber, ModuleDeclaration};
use crate::startup_metadata::{
    declared_placement, description, framed_source, instructions, sha256,
};
use meta_signal_curriculum_nexus::{FrontMatterRule, KindDeclaration, Placement};
use signal_curriculum_nexus::{
    BodySha256, DeclaredPlacement, Diagnostic, FrontmatterFault, IntegrityFailure, Module,
    ModuleFault, ModuleFile, ModuleIdentity, ModuleKind, ModuleReference, ModuleSelector,
    ModuleSubject, Number, ReferenceVersion, Refusal, RepositoryName, RequestFault, ResolvedModule,
    Revision, SourceFailure, SourceFault, SourcePath, SourceRelativePath, SourceRevision,
    SourceRoot, SourceSha256, Subversion, SubversionPrefix, Version, markdown::AuthoredModuleName,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

/// The file at a source's root that declares the modules the source holds.
pub const DECLARATIONS_FILE: &str = "modules.datom";

/// A module kind as it is written in a module's name.
pub trait Worded {
    fn word(&self) -> String;
}

/// The written form of an admitted module's identity; none when it cannot be spelled.
pub trait IdentityText {
    fn identity_text(&self) -> Option<String>;
    fn authored_identity_text(&self, source: &Path) -> Option<String>;
}
impl IdentityText for ModuleIdentity {
    fn identity_text(&self) -> Option<String> {
        module_name(
            &self.module_kind,
            &self.module_subject,
            &self.number.version_name()?,
        )
    }

    fn authored_identity_text(&self, source: &Path) -> Option<String> {
        let source = SourceRelativePath(source.to_str()?.into());
        self.with_authored_name(&source, |name| name.id())
    }
}

/// Recognize the grouped source spelling without inferring a module's
/// identity from a pathname. Only the presentation helper sees the extracted
/// version basename; reads and provenance always use the actual source path.
pub(crate) trait NamesAuthoredSource {
    fn grouped_version_file<'a>(&self, source: &'a str) -> Option<&'a str>;

    fn with_authored_name<T>(
        &self,
        source: &SourceRelativePath,
        use_name: impl FnOnce(AuthoredModuleName<'_>) -> T,
    ) -> Option<T>;
}

impl NamesAuthoredSource for ModuleIdentity {
    fn grouped_version_file<'a>(&self, source: &'a str) -> Option<&'a str> {
        let (kind, file) = source.split_once('/')?;
        if kind != self.module_kind.word()
            || file.contains('/')
            || source.chars().any(char::is_control)
        {
            return None;
        }
        let version_file = file
            .strip_prefix(self.module_subject.0.as_str())?
            .strip_prefix('_')?;
        version_file
            .strip_suffix(".md")?
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
            .then_some(version_file)
    }

    fn with_authored_name<T>(
        &self,
        source: &SourceRelativePath,
        use_name: impl FnOnce(AuthoredModuleName<'_>) -> T,
    ) -> Option<T> {
        if let Some(version_file) = self.grouped_version_file(&source.0) {
            let version_source = SourceRelativePath(version_file.into());
            AuthoredModuleName::from_source(self, &version_source).map(use_name)
        } else {
            AuthoredModuleName::from_source(self, source).map(use_name)
        }
    }
}

fn module_name(kind: &ModuleKind, subject: &ModuleSubject, version: &str) -> Option<String> {
    valid_segment(&subject.0).then(|| format!("{}:{}:{version}", kind.word(), subject.0))
}

/// The written form of a reference; a reference that cannot be spelled is an invalid reference.
pub trait ReferenceText {
    fn reference_text(&self) -> Result<String, RequestFault>;
}

impl ReferenceText for ModuleReference {
    fn reference_text(&self) -> Result<String, RequestFault> {
        self.reference_version
            .version_name()
            .and_then(|version| module_name(&self.module_kind, &self.module_subject, &version))
            .ok_or_else(|| RequestFault::InvalidReference(self.clone()))
    }
}

/// A written selector read as a reference; a selector that is no reference is an invalid selector.
pub trait ModuleReferenceConversion {
    fn module_reference(&self, kinds: &[KindDeclaration]) -> Result<ModuleReference, RequestFault>;
}

impl ModuleReferenceConversion for str {
    fn module_reference(&self, kinds: &[KindDeclaration]) -> Result<ModuleReference, RequestFault> {
        let parsed = ParsedReference::read(self, kinds)
            .ok_or_else(|| RequestFault::InvalidSelector(ModuleSelector(self.into())))?;
        Ok(ModuleReference {
            module_kind: parsed.kind,
            module_subject: ModuleSubject(parsed.topic.into()),
            reference_version: parsed.version,
        })
    }
}

/// Converts the written identity of an admitted module to its concrete wire identity.
pub trait ModuleIdentityConversion {
    fn module_identity(&self, kinds: &[KindDeclaration]) -> Option<ModuleIdentity>;
}
impl ModuleIdentityConversion for str {
    fn module_identity(&self, kinds: &[KindDeclaration]) -> Option<ModuleIdentity> {
        let parsed = self.parsed_identity(kinds)?;
        Some(ModuleIdentity {
            module_kind: parsed.kind,
            module_subject: ModuleSubject(parsed.topic.into()),
            number: parsed.number,
        })
    }
}
impl Worded for ModuleKind {
    fn word(&self) -> String {
        self.0.to_ascii_lowercase()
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
    /// The declared kind is in no row of the configured kind table.
    UnknownKind,
    /// The module's own declaration, source or dependencies failed as
    /// written; the registry holds the rest without it.
    Refused(SourceFailure),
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
            DeclarationFinding::UnknownKind => {
                write!(
                    formatter,
                    "{declarations}: {name}: its kind is in no row of the kind table"
                )
            }
            DeclarationFinding::Refused(failure) => {
                write!(formatter, "{declarations}: {name}: refused: {failure:?}")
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
    pub(crate) placement: signal_curriculum_nexus::StartupPlacement,
}
impl SkillEntry {
    /// A fault of this module, as the integrity failure that names it.
    fn held(&self, fault: ModuleFault) -> IntegrityFailure {
        fault.in_module(&self.identity)
    }

    fn verify_source(&self) -> Result<(), IntegrityFailure> {
        let unreadable = |error: io::Error| self.held(ModuleFault::Unreadable(error.diagnostic()));
        if fs::canonicalize(&self.path).map_err(unreadable)? != self.path
            || fs::read(&self.path).map_err(unreadable)? != self.body.as_bytes()
        {
            return Err(self.held(ModuleFault::SourceChanged));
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
    front_matter: Vec<FrontMatterRule>,
    pub(crate) kinds: Vec<KindDeclaration>,
}

/// A fault of a held module, as the integrity failure that names the module.
pub(crate) trait FaultsHeldModule {
    fn in_module(self, identity: &ModuleIdentity) -> IntegrityFailure;
}

impl FaultsHeldModule for ModuleFault {
    fn in_module(self, identity: &ModuleIdentity) -> IntegrityFailure {
        IntegrityFailure::HeldModule(signal_curriculum_nexus::HeldModule_Data {
            module_identity: identity.clone(),
            module_fault: self,
        })
    }
}

/// An operating-system error, as the text the contract carries it in.
pub(crate) trait Diagnosing {
    fn diagnostic(&self) -> Diagnostic;
}

impl Diagnosing for io::Error {
    fn diagnostic(&self) -> Diagnostic {
        Diagnostic(self.to_string())
    }
}

/// The path as the contract names a source path.
pub(crate) trait NamesSourcePath {
    fn source_path(&self) -> SourcePath;
}

impl NamesSourcePath for Path {
    fn source_path(&self) -> SourcePath {
        SourcePath(self.to_string_lossy().into_owned())
    }
}

pub(crate) fn invalid(path: &Path, fault: SourceFault) -> SourceFailure {
    SourceFailure::InvalidSource(signal_curriculum_nexus::InvalidSource_Data {
        source_path: path.source_path(),
        source_fault: fault,
    })
}
/// The failure of a source at this path that the operating system could not read.
pub(crate) fn unreadable(path: &Path) -> impl FnOnce(io::Error) -> SourceFailure + '_ {
    move |error| invalid(path, SourceFault::Unreadable(error.diagnostic()))
}
fn canonical(path: &Path) -> Result<PathBuf, SourceFailure> {
    fs::canonicalize(path).map_err(unreadable(path))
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
    fn parsed_identity(&self, kinds: &[KindDeclaration]) -> Option<ParsedIdentity<'_>>;
}

impl ParsesModuleIdentity for str {
    fn parsed_identity(&self, kinds: &[KindDeclaration]) -> Option<ParsedIdentity<'_>> {
        let (kind, topic, version) = module_name_parts(self, kinds)?;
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

fn module_name_parts<'a>(
    text: &'a str,
    kinds: &[KindDeclaration],
) -> Option<(ModuleKind, &'a str, &'a str)> {
    let (kind, rest) = text.split_once(':')?;
    let (topic, version) = rest.split_once(':')?;
    let row = kinds.iter().find(|row| row.module_kind.word() == kind)?;
    let kind = row.module_kind.clone();
    valid_segment(topic).then_some((kind, topic, version))
}

struct ParsedReference<'a> {
    kind: ModuleKind,
    topic: &'a str,
    version: ReferenceVersion,
}

impl<'a> ParsedReference<'a> {
    fn read(text: &'a str, kinds: &[KindDeclaration]) -> Option<Self> {
        let (kind, topic, version) = module_name_parts(text, kinds)?;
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

/// The written form of a version; none when a component is negative.
trait NamesModuleVersion {
    fn version_name(&self) -> Option<String>;
}

impl NamesModuleVersion for Number {
    fn version_name(&self) -> Option<String> {
        let (version, subversion, revision) = (self.version.0, self.subversion.0, self.revision.0);
        (version >= 0 && subversion >= 0 && revision >= 0)
            .then(|| format!("{version}.{subversion}.{revision}"))
    }
}

impl NamesModuleVersion for ReferenceVersion {
    fn version_name(&self) -> Option<String> {
        match self {
            Self::Single(version) => (version.0 >= 0).then(|| version.0.to_string()),
            Self::Exact(number) => number.version_name(),
            Self::Pair(prefix) => {
                let (version, subversion) = (prefix.version.0, prefix.subversion.0);
                (version >= 0 && subversion >= 0).then(|| format!("{version}.{subversion}"))
            }
        }
    }
}

/// A declared number as the version a reference would name.
trait ReferencesDeclaredNumber {
    fn reference_version(&self) -> ReferenceVersion;
}

impl ReferencesDeclaredNumber for DeclaredNumber {
    fn reference_version(&self) -> ReferenceVersion {
        match self {
            Self::Single(version) => ReferenceVersion::Single(*version),
            Self::Number(number) => ReferenceVersion::Exact(number.clone()),
        }
    }
}

impl NamesModuleVersion for DeclaredNumber {
    fn version_name(&self) -> Option<String> {
        self.reference_version().version_name()
    }
}

/// The historical basenames a declaration may name. A legacy `Single.N`
/// keeps its written ID even when its filename carries three numbers.
trait NamesModuleFile {
    fn file_names(&self, version_name: &str) -> Vec<String>;
}

impl NamesModuleFile for DeclaredNumber {
    fn file_names(&self, version_name: &str) -> Vec<String> {
        match self {
            Self::Single(_) => vec![
                format!("{version_name}.md"),
                format!("{version_name}.0.0.md"),
            ],
            Self::Number(_) => vec![format!("{version_name}.md")],
        }
    }
}

trait DeclaresModuleIdentity {
    fn declared_version(&self) -> Result<String, SourceFault>;
    fn declared_identity(&self) -> Result<String, SourceFault>;
    fn concrete_identity(&self) -> Option<ModuleIdentity>;
}

impl DeclaresModuleIdentity for ModuleDeclaration {
    fn declared_version(&self) -> Result<String, SourceFault> {
        let number = &self.declared_module_identity.declared_number;
        number
            .version_name()
            .ok_or_else(|| SourceFault::NegativeVersion(number.reference_version()))
    }

    fn declared_identity(&self) -> Result<String, SourceFault> {
        let identity = &self.declared_module_identity;
        Ok(format!(
            "{}:{}:{}",
            identity.module_kind.word(),
            identity.module_subject.0,
            self.declared_version()?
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

pub fn valid_id(value: &str, kinds: &[KindDeclaration]) -> bool {
    value.parsed_identity(kinds).is_some()
}

pub fn valid_reference(value: &str, kinds: &[KindDeclaration]) -> bool {
    ParsedReference::read(value, kinds).is_some()
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceConfiguration {
    pub roots: [PathBuf; 3],
    pub kinds: Vec<KindDeclaration>,
}
/// The sources a registry is read from: the three context repositories.
impl SourceConfiguration {
    /// The registry as its sources stand.
    pub fn standing(&self) -> Result<SkillRegistry, SourceFailure> {
        let revisions = self
            .roots
            .iter()
            .map(|root| repository_revision(root))
            .collect::<Result<Vec<_>, _>>()?;
        let revisions: [String; 3] = revisions.try_into().expect("three source roots");
        SkillRegistry::from_context_repositories(&self.roots, &revisions, &self.kinds)
    }
}

fn repository_revision(root: &Path) -> Result<String, SourceFailure> {
    let head_path = root.join(".git/HEAD");
    let head = fs::read_to_string(&head_path).map_err(unreadable(&head_path))?;
    let value = head.trim();
    let revision = if let Some(reference) = value.strip_prefix("ref: ") {
        if !reference.starts_with("refs/heads/")
            || reference
                .split('/')
                .any(|part| part == ".." || part.is_empty())
        {
            return Err(invalid(root, SourceFault::DetachedHead));
        }
        let reference_path = root.join(".git").join(reference);
        match fs::read_to_string(&reference_path) {
            Ok(revision) => revision.trim().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let packed_path = root.join(".git/packed-refs");
                let packed = fs::read_to_string(&packed_path).map_err(unreadable(&packed_path))?;
                packed
                    .lines()
                    .find_map(|line| {
                        let mut fields = line.split_whitespace();
                        let revision = fields.next()?;
                        let name = fields.next()?;
                        (name == reference).then(|| revision.to_owned())
                    })
                    .ok_or_else(|| invalid(root, SourceFault::UnbornBranch))?
            }
            Err(error) => return Err(unreadable(&reference_path)(error)),
        }
    } else {
        value.to_owned()
    };
    if !valid_revision(&revision) {
        return Err(invalid(root, SourceFault::InvalidRevision));
    }
    Ok(revision)
}

pub(crate) fn valid_revision(revision: &str) -> bool {
    revision.len() == 40
        && revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl SkillRegistry {
    pub fn from_context_repositories(
        input: &[PathBuf; 3],
        revisions: &[String; 3],
        kinds: &[KindDeclaration],
    ) -> Result<Self, SourceFailure> {
        let roots = [
            canonical(&input[0])?,
            canonical(&input[1])?,
            canonical(&input[2])?,
        ];
        let mut declarations = Vec::new();
        let mut reports = Vec::new();
        for (i, root) in roots.iter().enumerate() {
            if !valid_revision(&revisions[i]) {
                return Err(invalid(root, SourceFault::InvalidRevision));
            }
            if roots
                .iter()
                .enumerate()
                .any(|(j, r)| i != j && (root.starts_with(r) || r.starts_with(root)))
            {
                return Err(invalid(root, SourceFault::OverlappingRoots));
            }
            for declaration in read_declarations(root)? {
                let kind = &declaration.declared_module_identity.module_kind;
                if let Some(row) = kinds.iter().find(|row| row.module_kind == *kind) {
                    declarations.push((i, declaration, row));
                } else {
                    let declarations = root.join(DECLARATIONS_FILE);
                    reports.push(DeclarationReport {
                        name: declaration
                            .declared_identity()
                            .map_err(|fault| invalid(&declarations, fault))?,
                        declarations,
                        finding: DeclarationFinding::UnknownKind,
                    });
                }
            }
        }
        let mut identities = HashSet::new();
        let mut declared_files = BTreeMap::new();
        for (root_index, declaration, _) in &declarations {
            let identity = declaration
                .declared_identity()
                .map_err(|fault| invalid(&roots[*root_index].join(DECLARATIONS_FILE), fault))?;
            if let Some(concrete) = declaration.concrete_identity()
                && !identities.insert(concrete.clone())
            {
                return Err(SourceFailure::DuplicateModule(concrete));
            }
            let file = (*root_index, declaration.module_file.0.clone());
            if let Some(first) = declared_files.insert(file, identity.clone()) {
                return Err(invalid(
                    &roots[*root_index].join(DECLARATIONS_FILE),
                    SourceFault::SharedSourceFile(signal_curriculum_nexus::SharedSourceFile_Data {
                        first_module_selector: ModuleSelector(first),
                        second_module_selector: ModuleSelector(identity),
                    }),
                ));
            }
        }
        let mut entries = BTreeMap::new();
        for (root_index, declaration, row) in declarations {
            let root = &roots[root_index];
            let name = declaration
                .declared_identity()
                .expect("every declaration's identity was spelled above");
            if let Err(failure) = admit(root, declaration, row, kinds, &mut entries, &mut reports) {
                reports.push(DeclarationReport {
                    declarations: root.join(DECLARATIONS_FILE),
                    name,
                    finding: DeclarationFinding::Refused(failure),
                });
            }
        }
        let mut registry = Self {
            entries,
            roots,
            revisions: revisions.clone(),
            reports,
            front_matter: Vec::new(),
            kinds: kinds.to_vec(),
        };
        registry.release_unresolved();
        Ok(registry)
    }
    /// Apply the front matter rules for resolving source bodies and composing context.
    pub fn with_front_matter(mut self, front_matter: Vec<FrontMatterRule>) -> Self {
        self.front_matter = front_matter;
        self
    }
    /// The declarations that put no module in the registry, as reported when the sources were read.
    pub fn reports(&self) -> &[DeclarationReport] {
        &self.reports
    }
    /// Resolve the requested bindings without following their dependencies.
    /// Exactness is determined by each reference, not by this traversal.
    pub fn resolve_exact(&self, ids: &[String]) -> Result<Vec<ResolvedSkill>, Refusal> {
        let mut seen_bindings = BTreeSet::new();
        let mut bound = Vec::new();
        for id in ids {
            if !seen_bindings.insert(id) {
                return Err(Refusal::RequestFault(RequestFault::Duplicate(
                    ModuleSelector(id.clone()),
                )));
            }
            bound.push(self.resolve_binding(id)?);
        }
        Ok(Self::unique_bindings(bound))
    }
    pub fn resolved_exact_sources(&self, ids: &[String]) -> Result<Vec<ResolvedModule>, Refusal> {
        self.resolve_exact(ids)?
            .iter()
            .map(|s| self.describe(s).map_err(Refusal::IntegrityFailure))
            .collect()
    }
    pub fn resolved_sources(&self, ids: &[String]) -> Result<Vec<ResolvedModule>, Refusal> {
        self.expand_skills(ids)?
            .iter()
            .map(|s| self.describe(s).map_err(Refusal::IntegrityFailure))
            .collect()
    }

    /// The verified inventory, keeping the declaration spelling alongside its
    /// concrete identity and source. A file's basename cannot supply the spelling.
    pub fn admitted_sources(&self) -> Result<Vec<&ResolvedSkill>, IntegrityFailure> {
        self.entries
            .values()
            .map(|skill| {
                skill.verify_source()?;
                Ok(skill)
            })
            .collect()
    }

    /// Lists each admitted module once, preserving its actual identity and file.
    pub fn listed_modules(&self) -> Result<Vec<Module>, IntegrityFailure> {
        Ok(self
            .admitted_sources()?
            .into_iter()
            .map(SkillEntry::listed_module)
            .collect())
    }

    pub fn listed_modules_verbose(
        &self,
    ) -> Result<Vec<signal_curriculum_nexus::ModuleDescription>, IntegrityFailure> {
        self.admitted_sources()?
            .into_iter()
            .map(|skill| {
                let module = skill.listed_module();
                let value = description(&skill.body).map_err(|fault| skill.held(fault))?;
                Ok(signal_curriculum_nexus::ModuleDescription {
                    module,
                    description_text: signal_curriculum_nexus::DescriptionText(value),
                })
            })
            .collect()
    }
    pub(crate) fn describe(
        &self,
        skill: &ResolvedSkill,
    ) -> Result<ResolvedModule, IntegrityFailure> {
        skill.verify_source()?;
        let i = self
            .roots
            .iter()
            .position(|r| skill.path.starts_with(r))
            .ok_or_else(|| skill.held(ModuleFault::OutsideRoots))?;
        let text = instructions(&skill.body, &self.front_matter)
            .map_err(|fault| skill.held(ModuleFault::FrontmatterFault(fault)))?;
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
    /// Releases every entry whose dependencies do not close: one unheld or
    /// cyclic, directly or through another entry. Each is reported, and
    /// the registry holds the rest. Inventory entries are already selected;
    /// a short spelling must not switch this check to a newer sibling and
    /// hide an entry's errors.
    fn release_unresolved(&mut self) {
        loop {
            let refused: Vec<(PathBuf, String, SourceFailure)> = self
                .entries
                .values()
                .filter_map(|entry| {
                    self.visit(
                        entry,
                        &mut BTreeSet::new(),
                        &mut BTreeSet::new(),
                        &mut Vec::new(),
                    )
                    .err()
                    .map(|failure| (entry.path.clone(), entry.name.clone(), failure))
                })
                .collect();
            if refused.is_empty() {
                return;
            }
            for (path, name, failure) in refused {
                self.entries.remove(&name);
                let root = self.roots.iter().find(|root| path.starts_with(root));
                self.reports.push(DeclarationReport {
                    declarations: root.map_or(path.clone(), |root| root.join(DECLARATIONS_FILE)),
                    name,
                    finding: DeclarationFinding::Refused(failure),
                });
            }
        }
    }

    fn visit(
        &self,
        source: &SkillEntry,
        visiting: &mut BTreeSet<String>,
        seen: &mut BTreeSet<String>,
        output: &mut Vec<ResolvedSkill>,
    ) -> Result<(), SourceFailure> {
        if seen.contains(&source.name) {
            return Ok(());
        }
        if !visiting.insert(source.name.clone()) {
            return Err(SourceFailure::DependencyCycle(source.identity.clone()));
        }
        for dependency in &source.dependencies {
            let actual = self.resolve_dependency(dependency).ok_or_else(|| {
                SourceFailure::UnheldDependency(signal_curriculum_nexus::UnheldDependency_Data {
                    module_identity: source.identity.clone(),
                    module_selector: ModuleSelector(dependency.clone()),
                })
            })?;
            self.visit(actual, visiting, seen, output)?;
        }
        visiting.remove(&source.name);
        seen.insert(source.name.clone());
        output.push(source.clone());
        Ok(())
    }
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

impl SkillRegistry {
    /// The held module a written dependency names, if it is a reference and one is held.
    fn resolve_dependency(&self, dependency: &str) -> Option<&SkillEntry> {
        let requested = dependency.module_reference(&self.kinds).ok()?;
        self.resolve_reference(&requested)
    }

    /// The held module a written ID names: an invalid selector, or a module not held, refuses.
    pub(crate) fn resolve_binding(&self, binding: &str) -> Result<&SkillEntry, Refusal> {
        let requested = binding
            .module_reference(&self.kinds)
            .map_err(Refusal::RequestFault)?;
        self.resolve_held(&requested)
    }

    /// The newest held module the reference selects, or none.
    pub(crate) fn resolve_reference(&self, requested: &ModuleReference) -> Option<&SkillEntry> {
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
    }

    /// The newest held module the reference selects; a module not held is an unknown module.
    pub(crate) fn resolve_held(&self, requested: &ModuleReference) -> Result<&SkillEntry, Refusal> {
        self.resolve_reference(requested)
            .ok_or_else(|| Refusal::UnknownModule(requested.clone()))
    }

    pub(crate) fn unique_bindings<'a>(
        bindings: impl IntoIterator<Item = &'a SkillEntry>,
    ) -> Vec<ResolvedSkill> {
        let mut seen = BTreeSet::new();
        let mut selected = Vec::new();
        for module in bindings {
            if seen.insert(&module.name) {
                selected.push(module.clone());
            }
        }
        selected
    }

    pub(crate) fn expand_bindings<'a>(
        &self,
        bindings: impl IntoIterator<Item = &'a SkillEntry>,
    ) -> Result<Vec<ResolvedSkill>, IntegrityFailure> {
        let mut visiting = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut output = Vec::new();
        for actual in bindings {
            self.visit(actual, &mut visiting, &mut seen, &mut output)
                .map_err(IntegrityFailure::SourceFailure)?;
        }
        Ok(output)
    }
}

#[cfg(test)]
impl SkillRegistry {
    /// The registry after its sources changed under it: the entry is no longer held.
    pub(crate) fn drop_entry(&mut self, name: &str) {
        self.entries.remove(name);
    }

    /// The registry after its sources changed under it: the entry names one more dependency.
    pub(crate) fn depend(&mut self, name: &str, dependency: &str) {
        self.entries
            .get_mut(name)
            .expect("an admitted entry")
            .dependencies
            .push(dependency.into());
    }
}

pub trait ExpandsSkills {
    fn expand_skills(&self, roots: &[String]) -> Result<Vec<ResolvedSkill>, Refusal>;
    fn skill_names(&self) -> Result<Vec<String>, Refusal>;
    fn actual_skills(&self) -> Vec<ResolvedSkill>;
}
impl ExpandsSkills for SkillRegistry {
    fn expand_skills(&self, roots: &[String]) -> Result<Vec<ResolvedSkill>, Refusal> {
        let bound = roots
            .iter()
            .map(|root| self.resolve_binding(root))
            .collect::<Result<Vec<_>, _>>()?;
        self.expand_bindings(bound)
            .map_err(Refusal::IntegrityFailure)
    }
    fn skill_names(&self) -> Result<Vec<String>, Refusal> {
        Ok(self.entries.keys().cloned().collect())
    }
    fn actual_skills(&self) -> Vec<ResolvedSkill> {
        self.entries.values().cloned().collect()
    }
}

/// Reads the declarations of the source at this root: its modules.datom, whole.
fn read_declarations(root: &Path) -> Result<Vec<ModuleDeclaration>, SourceFailure> {
    crate::datom::read_file(&root.join(DECLARATIONS_FILE))
        .map(|ModuleDeclarations(declarations)| declarations)
}
/// Gives the declaration's identity to its correspondingly named file.
/// Recoverable source findings are reported. A failure of this one
/// declaration or its source is returned, and the caller reports it and
/// holds the rest; only an unreadable or conflicting declarations file
/// refuses the registry.
fn admit(
    root: &Path,
    declaration: ModuleDeclaration,
    row: &KindDeclaration,
    kinds: &[KindDeclaration],
    entries: &mut BTreeMap<String, SkillEntry>,
    reports: &mut Vec<DeclarationReport>,
) -> Result<(), SourceFailure> {
    let declarations = root.join(DECLARATIONS_FILE);
    let mut report = |name: String, finding| {
        reports.push(DeclarationReport {
            declarations: declarations.clone(),
            name,
            finding,
        })
    };
    let version = declaration
        .declared_version()
        .map_err(|fault| invalid(&declarations, fault))?;
    let name = declaration
        .declared_identity()
        .map_err(|fault| invalid(&declarations, fault))?;
    let file_names = declaration
        .declared_module_identity
        .declared_number
        .file_names(&version);
    let identity = declaration.concrete_identity();
    let relative = Path::new(&declaration.module_file.0);
    let file_name = relative.file_name().and_then(|file| file.to_str());
    let historical_name = file_names
        .iter()
        .any(|expected| Some(expected.as_str()) == file_name);
    let flat_name = identity
        .as_ref()
        .and_then(IdentityText::identity_text)
        .map(|name| format!("{name}.md"));
    let canonical_flat_name = flat_name
        .as_deref()
        .is_some_and(|name| relative.as_os_str() == Path::new(name).as_os_str());
    let grouped_name = identity
        .as_ref()
        .and_then(|identity| identity.grouped_version_file(&declaration.module_file.0))
        .is_some_and(|version_file| file_names.iter().any(|expected| expected == version_file));
    if !historical_name && !canonical_flat_name && !grouped_name {
        return Err(invalid(
            &declarations,
            SourceFault::MisnamedFile(signal_curriculum_nexus::MisnamedFile_Data {
                module_selector: ModuleSelector(name),
                module_file: ModuleFile(declaration.module_file.0.clone()),
            }),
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
        Err(e) => return Err(unreadable(&path)(e)),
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
    let Some(identity) = identity else {
        report(name, DeclarationFinding::InvalidName);
        return Ok(());
    };
    if entries.contains_key(&name) {
        return Err(SourceFailure::DuplicateModule(identity));
    }
    if let Some(held) = entries.values().find(|entry| entry.path == path) {
        return Err(invalid(
            &declarations,
            SourceFault::SharedSourceFile(signal_curriculum_nexus::SharedSourceFile_Data {
                first_module_selector: ModuleSelector(held.name.clone()),
                second_module_selector: ModuleSelector(name),
            }),
        ));
    }
    let authored = |fault| {
        invalid(
            &path,
            SourceFault::ModuleFault(ModuleFault::FrontmatterFault(fault)),
        )
    };
    let text = fs::read_to_string(&path).map_err(unreadable(&path))?;
    let (header, _) = framed_source(&text).map_err(authored)?;
    let dependencies = dependencies(header, kinds).map_err(authored)?;
    entries.insert(
        name.clone(),
        SkillEntry {
            path,
            name,
            identity,
            body: text,
            dependencies,
            placement: match row.placement {
                Placement::System => signal_curriculum_nexus::StartupPlacement::System,
                Placement::Prompt => signal_curriculum_nexus::StartupPlacement::User,
            },
        },
    );
    Ok(())
}

fn dependencies(header: &str, kinds: &[KindDeclaration]) -> Result<Vec<String>, FrontmatterFault> {
    let mut lines = header.lines();
    let Some(value) = lines
        .by_ref()
        .find_map(|line| line.strip_prefix("dependencies:"))
    else {
        return Ok(vec![]);
    };
    if lines.clone().any(|line| line.starts_with("dependencies:")) {
        return Err(FrontmatterFault::DuplicateKey);
    }
    let inner = value
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .ok_or(FrontmatterFault::DependenciesNotList)?
        .trim();
    let ids: Vec<String> = if inner.starts_with(['"', '\'']) {
        inner
            .strip_suffix(',')
            .unwrap_or(inner)
            .split(',')
            .map(|item| {
                quoted_dependency(item.trim(), kinds).ok_or(FrontmatterFault::InvalidDependency)
            })
            .collect::<Result<_, _>>()?
    } else {
        // Keep reading the old selector lists while the authored modules migrate.
        inner
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let mut seen = BTreeSet::new();
    if ids
        .iter()
        .any(|id| !valid_reference(id, kinds) || !seen.insert(id))
    {
        return Err(FrontmatterFault::InvalidDependency);
    }
    Ok(ids)
}

/// The quoted form uses the same three plain Datom fields as a module
/// heading. The resolver and wire still use colon selectors.
fn quoted_dependency(item: &str, kinds: &[KindDeclaration]) -> Option<String> {
    let quote = item.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let datom = item.strip_prefix(quote)?.strip_suffix(quote)?.trim();
    let fields = datom.strip_prefix('{')?.strip_suffix('}')?;
    let mut fields = fields.split_ascii_whitespace();
    let kind = fields.next()?;
    let name = fields.next()?;
    let version = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    let row = kinds.iter().find(|row| row.module_kind.0 == kind)?;
    Some(format!("{}:{name}:{version}", row.module_kind.word()))
}

#[cfg(test)]
pub(crate) fn test_kinds() -> Vec<KindDeclaration> {
    use meta_signal_curriculum_nexus::Set;
    let Ok(Set::Kinds(kinds)) = crate::datom::read(include_str!("../reference/kinds.datom")) else {
        panic!("the reference kind table is a Kinds setting");
    };
    kinds
}
