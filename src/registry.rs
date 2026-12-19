//! The sole authored module registry: three server-configured repository roots, each holding the modules its modules.datom declares.
use crate::emission::{RefreshOutcome, RefreshProgram};
use crate::emitting::Carried;
#[cfg(feature = "datom")]
use crate::generated::ModuleDeclarations;
use crate::generated::{DeclaredNumber, ModuleDeclaration};
use crate::startup_metadata::{
    declared_edition, declared_placement, description, framed_source, instructions, sha256,
};
use meta_signal_curriculum_nexus::{
    FrontMatterRule, KindDeclaration, LegacyHarnessVisibility_Data, Placement, Projection,
};
use signal_curriculum_nexus::{
    BodySha256, BranchName, DeclaredPlacement, Diagnostic, Edition, EditionSelectionFailure,
    FrontmatterFault, IntegrityFailure, Module, ModuleFault, ModuleFile, ModuleIdentity,
    ModuleKind, ModuleReference, ModuleSelector, ModuleSubject, Number, ReferenceVersion, Refusal,
    RegistryFailure, RepositoryName, RequestFault, ResolvedModule, Revision, SourceFailure,
    SourceFault, SourcePath, SourceRelativePath, SourceRevision, SourceRoot, SourceSha256,
    Subversion, SubversionPrefix, Version, markdown::AuthoredModuleName,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(feature = "datom")]
pub mod offline;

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
            edition_option: None,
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
    projectable: bool,
}
impl SkillEntry {
    pub fn identity(&self) -> &ModuleIdentity {
        &self.identity
    }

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
    entries: Vec<SkillEntry>,
    roots: [PathBuf; 3],
    revisions: [String; 3],
    reports: Vec<DeclarationReport>,
    front_matter: Vec<FrontMatterRule>,
    edition_main_branch: Option<BranchName>,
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
            edition_option: None,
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
/// What Curriculum is configured to know of module kinds: the rows of the
/// kind table, and the front matter key and word that let a module of a
/// LegacyHarness kind appear as a skill to the legacy harnesses.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KindConfiguration {
    pub kinds: Vec<KindDeclaration>,
    pub legacy_harness_visibility: LegacyHarnessVisibility_Data,
}

impl KindConfiguration {
    /// Whether a module of this row, with this front matter header, appears
    /// as a skill to the legacy harnesses: its row says LegacyHarness and its
    /// header holds the configured word under the configured key.
    fn legacy_harness_visible(
        &self,
        row: &KindDeclaration,
        header: &str,
    ) -> Result<bool, FrontmatterFault> {
        let LegacyHarnessVisibility_Data {
            front_matter_key,
            front_matter_word,
        } = &self.legacy_harness_visibility;
        let mut values = header.lines().filter_map(|line| {
            line.split_once(':')
                .filter(|(key, _)| *key == front_matter_key.0)
                .map(|(_, value)| value.trim())
        });
        let value = values.next();
        if values.next().is_some() {
            return Err(FrontmatterFault::DuplicateVisibility);
        }
        Ok(row.projection == Projection::LegacyHarness
            && value == Some(front_matter_word.0.as_str()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryConfiguration {
    pub kinds: KindConfiguration,
    pub front_matter: Vec<FrontMatterRule>,
    pub edition_main_branch: Option<BranchName>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceConfiguration {
    pub roots: [PathBuf; 3],
    pub refresh_program: RefreshProgram,
    pub registry_configuration: RegistryConfiguration,
}
/// The sources a registry is read from: the three context repositories,
/// brought to their origin mains by the refresh program before each read.
impl SourceConfiguration {
    /// The registry as its sources stand once the refresh program has run.
    /// The refresh is an emission `translator` makes: a program that failed,
    /// one that could not be started and an emission that went unobserved
    /// are each their own fault, and no registry is read after any of them.
    pub fn read<Translator>(&self, translator: &Translator) -> Result<SkillRegistry, SourceFailure>
    where
        RefreshProgram: Carried<Translator, Outcome = RefreshOutcome>,
    {
        let program = Path::new(&self.refresh_program.0);
        match self.refresh_program.carried(translator) {
            Ok(RefreshOutcome::Refreshed) => {}
            Ok(RefreshOutcome::Failed) => {
                return Err(invalid(program, SourceFault::RefreshFailed));
            }
            Ok(RefreshOutcome::Unstarted(error)) => {
                return Err(invalid(
                    program,
                    SourceFault::RefreshUnstartable(Diagnostic(error)),
                ));
            }
            Err(unobserved) => {
                return Err(invalid(program, SourceFault::RefreshUnobserved(unobserved)));
            }
        }
        self.standing()
    }

    /// The registry as its sources stand, read with no refresh.
    pub fn standing(&self) -> Result<SkillRegistry, SourceFailure> {
        let revisions = self
            .roots
            .iter()
            .map(|root| repository_revision(root))
            .collect::<Result<Vec<_>, _>>()?;
        let revisions: [String; 3] = revisions.try_into().expect("three source roots");
        SkillRegistry::from_context_repositories(
            &self.roots,
            &revisions,
            &self.registry_configuration,
        )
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
        configuration: &RegistryConfiguration,
    ) -> Result<Self, SourceFailure> {
        let kinds = configuration.kinds.kinds.as_slice();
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
        let mut declared_files = BTreeMap::new();
        for (root_index, declaration, _) in &declarations {
            let identity = declaration
                .declared_identity()
                .map_err(|fault| invalid(&roots[*root_index].join(DECLARATIONS_FILE), fault))?;
            let file = (*root_index, Path::new(&declaration.module_file.0));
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
        let mut entries = Vec::new();
        let mut identities = HashSet::new();
        for (root_index, declaration, row) in declarations {
            let root = &roots[root_index];
            let name = declaration
                .declared_identity()
                .expect("every declaration's identity was spelled above");
            match admit(root, declaration, row, configuration, &mut reports) {
                Ok(Some(entry)) => {
                    if !identities.insert(entry.identity.clone()) {
                        return Err(SourceFailure::DuplicateModule(entry.identity));
                    }
                    entries.push(entry);
                }
                Ok(None) => {}
                Err(failure) => reports.push(DeclarationReport {
                    declarations: root.join(DECLARATIONS_FILE),
                    name,
                    finding: DeclarationFinding::Refused(failure),
                }),
            }
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        let mut registry = Self {
            entries,
            roots,
            revisions: revisions.clone(),
            reports,
            front_matter: configuration.front_matter.clone(),
            edition_main_branch: configuration.edition_main_branch.clone(),
            kinds: kinds.to_vec(),
        };
        registry.release_unresolved();
        Ok(registry)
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
                return Err(Refusal::InvalidRequest(RequestFault::Duplicate(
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
            .map(|s| self.describe(s).map_err(Refusal::SourceIntegrity))
            .collect()
    }
    pub fn resolved_sources(&self, ids: &[String]) -> Result<Vec<ResolvedModule>, Refusal> {
        self.expand_skills(ids)?
            .iter()
            .map(|s| self.describe(s).map_err(Refusal::SourceIntegrity))
            .collect()
    }

    /// The verified inventory, keeping the declaration spelling alongside its
    /// concrete identity and source. A file's basename cannot supply the spelling.
    pub fn admitted_sources(&self) -> Result<Vec<&ResolvedSkill>, IntegrityFailure> {
        self.entries
            .iter()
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
            .map_err(|fault| skill.held(ModuleFault::Frontmatter(fault)))?;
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
    /// Releases uneditioned entries whose dependencies do not close: one unheld or
    /// cyclic, directly or through another entry. Each is reported, and
    /// the registry holds the rest. Inventory entries are already selected;
    /// a short spelling must not switch this check to a newer sibling and
    /// hide an entry's errors. An editioned entry's closure can only be
    /// checked in the requesting edition: Main may be reached from any branch.
    /// Selection refusals leave the declaration held so a request can report
    /// the conflicting reference instead of saying the root does not exist.
    fn release_unresolved(&mut self) {
        loop {
            let mut refused: BTreeMap<_, _> = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.identity.edition_option.is_none())
                .filter_map(|(index, entry)| {
                    self.visit(
                        self.uneditioned_scope(),
                        entry,
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut Vec::new(),
                    )
                    .err()
                    .and_then(|failure| match failure {
                        VisitFailure::Closure(failure) => Some((index, failure)),
                        VisitFailure::Lookup(_) => None,
                    })
                })
                .collect();
            if refused.is_empty() {
                return;
            }
            let mut indices = 0..;
            self.entries.retain(|entry| {
                let index = indices.next().expect("one index per entry");
                let Some(failure) = refused.remove(&index) else {
                    return true;
                };
                let root = self.roots.iter().find(|root| entry.path.starts_with(root));
                self.reports.push(DeclarationReport {
                    declarations: root
                        .map_or_else(|| entry.path.clone(), |root| root.join(DECLARATIONS_FILE)),
                    name: entry.name.clone(),
                    finding: DeclarationFinding::Refused(failure),
                });
                false
            });
        }
    }

    fn visit(
        &self,
        scope: LookupScope<'_>,
        source: &SkillEntry,
        visiting: &mut HashSet<ModuleIdentity>,
        seen: &mut HashSet<ModuleIdentity>,
        output: &mut Vec<ResolvedSkill>,
    ) -> Result<(), VisitFailure> {
        if seen.contains(&source.identity) {
            return Ok(());
        }
        if !visiting.insert(source.identity.clone()) {
            return Err(VisitFailure::Closure(SourceFailure::DependencyCycle(
                source.identity.clone(),
            )));
        }
        for dependency in &source.dependencies {
            let requested = dependency.module_reference(&self.kinds).ok();
            let actual = match requested {
                Some(reference) => self
                    .resolve_in(scope, &reference)
                    .map_err(VisitFailure::Lookup)?,
                None => None,
            };
            let actual = actual.ok_or_else(|| {
                VisitFailure::Closure(SourceFailure::UnheldDependency(
                    signal_curriculum_nexus::UnheldDependency_Data {
                        module_identity: source.identity.clone(),
                        module_selector: ModuleSelector(dependency.clone()),
                    },
                ))
            })?;
            self.visit(scope, actual, visiting, seen, output)?;
        }
        visiting.remove(&source.identity);
        seen.insert(source.identity.clone());
        output.push(source.clone());
        Ok(())
    }
}

enum VisitFailure {
    Closure(SourceFailure),
    Lookup(LookupFailure),
}

impl VisitFailure {
    fn refusal(self) -> Refusal {
        match self {
            Self::Closure(failure) => Refusal::SourceIntegrity(IntegrityFailure::Closure(failure)),
            Self::Lookup(failure) => failure.refusal(),
        }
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

/// One scope for a startup and every edge of its dependency walk.
#[derive(Clone, Copy)]
pub(crate) enum LookupScope<'a> {
    Uneditioned(Option<&'a BranchName>),
    Edition {
        edition: &'a Edition,
        main_branch: &'a BranchName,
    },
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct LookupRank {
    thread_branch: bool,
    number: (Version, Subversion, Revision),
    legacy_identity: bool,
}

enum LookupFailure {
    MainBranchUnavailable,
    Edition(EditionSelectionFailure),
}

impl LookupFailure {
    fn refusal(self) -> Refusal {
        match self {
            Self::MainBranchUnavailable => {
                Refusal::RegistryUnavailable(RegistryFailure::EditionMainBranchUnavailable)
            }
            Self::Edition(failure) => Refusal::EditionSelection(failure),
        }
    }
}

/// Select only from the caller's visible editions. A number ranks releases
/// within an edition, not rival Main editions for an uneditioned caller.
fn uniquely_ranked<'a>(
    candidates: impl Iterator<Item = &'a SkillEntry>,
    scope: LookupScope<'_>,
    requested: &ModuleReference,
) -> Result<Option<&'a SkillEntry>, LookupFailure> {
    let mut best = None;
    let mut visible_edition = None;
    let mut uneditioned_available = false;
    for entry in candidates {
        let identity = &entry.identity;
        let thread_branch = match (scope, identity.edition_option.as_ref()) {
            (LookupScope::Uneditioned(_), None) => false,
            (LookupScope::Uneditioned(main_branch), Some(actual)) => {
                let main_branch = main_branch.ok_or(LookupFailure::MainBranchUnavailable)?;
                if &actual.branch_name != main_branch {
                    continue;
                }
                if visible_edition.is_some_and(|prior| prior != actual) {
                    return Err(LookupFailure::Edition(
                        EditionSelectionFailure::ConflictingEditions(requested.clone()),
                    ));
                }
                visible_edition = Some(actual);
                false
            }
            (LookupScope::Edition { .. }, None) => {
                uneditioned_available = true;
                continue;
            }
            (
                LookupScope::Edition {
                    edition,
                    main_branch,
                },
                Some(actual),
            ) => {
                if actual.project != edition.project
                    || actual.ordinal != edition.ordinal
                    || (&actual.branch_name != main_branch
                        && actual.branch_name != edition.branch_name)
                {
                    continue;
                }
                actual.branch_name == edition.branch_name
            }
        };
        let rank = LookupRank {
            thread_branch,
            number: version_order(&identity.number),
            legacy_identity: identity.edition_option.is_none(),
        };
        match &mut best {
            Some((prior, _)) if rank < *prior => {}
            Some((prior, winner)) if rank == *prior => *winner = None,
            _ => best = Some((rank, Some(entry))),
        }
    }
    if best.is_none() && uneditioned_available {
        return Err(LookupFailure::Edition(
            EditionSelectionFailure::UneditionedModule(requested.clone()),
        ));
    }
    Ok(best.and_then(|(_, winner)| winner))
}

impl SkillRegistry {
    fn uneditioned_scope(&self) -> LookupScope<'_> {
        LookupScope::Uneditioned(self.edition_main_branch.as_ref())
    }

    pub(crate) fn startup_scope<'a>(
        &'a self,
        edition: Option<&'a Edition>,
    ) -> Result<LookupScope<'a>, Refusal> {
        let Some(edition) = edition else {
            return Ok(self.uneditioned_scope());
        };
        let main_branch = self
            .edition_main_branch
            .as_ref()
            .ok_or(Refusal::RegistryUnavailable(
                RegistryFailure::EditionMainBranchUnavailable,
            ))?;
        Ok(LookupScope::Edition {
            edition,
            main_branch,
        })
    }

    /// The held module a written ID names: an invalid selector, or a module not held, refuses.
    pub(crate) fn resolve_binding(&self, binding: &str) -> Result<&SkillEntry, Refusal> {
        let requested = binding
            .module_reference(&self.kinds)
            .map_err(Refusal::InvalidRequest)?;
        self.resolve_held(&requested)
    }

    /// The newest held module the reference selects, or none.
    pub(crate) fn resolve_reference(&self, requested: &ModuleReference) -> Option<&SkillEntry> {
        self.resolve_in(self.uneditioned_scope(), requested)
            .ok()
            .flatten()
    }

    fn resolve_in(
        &self,
        scope: LookupScope<'_>,
        requested: &ModuleReference,
    ) -> Result<Option<&SkillEntry>, LookupFailure> {
        uniquely_ranked(
            self.entries.iter().filter(|module| {
                let actual = &module.identity;
                actual.module_kind == requested.module_kind
                    && actual.module_subject == requested.module_subject
                    && requested.reference_version.selects(&actual.number)
            }),
            scope,
            requested,
        )
    }

    /// The newest held module the reference selects; a module not held is an unknown module.
    pub(crate) fn resolve_held(&self, requested: &ModuleReference) -> Result<&SkillEntry, Refusal> {
        self.resolve_held_in(self.uneditioned_scope(), requested)
    }

    pub(crate) fn resolve_held_in(
        &self,
        scope: LookupScope<'_>,
        requested: &ModuleReference,
    ) -> Result<&SkillEntry, Refusal> {
        self.resolve_in(scope, requested)
            .map_err(LookupFailure::refusal)?
            .ok_or_else(|| Refusal::UnknownModule(requested.clone()))
    }

    pub(crate) fn unique_bindings<'a>(
        bindings: impl IntoIterator<Item = &'a SkillEntry>,
    ) -> Vec<ResolvedSkill> {
        let mut seen = HashSet::new();
        let mut selected = Vec::new();
        for module in bindings {
            if seen.insert(&module.identity) {
                selected.push(module.clone());
            }
        }
        selected
    }

    pub(crate) fn expand_bindings<'a>(
        &self,
        bindings: impl IntoIterator<Item = &'a SkillEntry>,
    ) -> Result<Vec<ResolvedSkill>, Refusal> {
        self.expand_in(self.uneditioned_scope(), bindings)
    }

    pub(crate) fn expand_in<'a>(
        &self,
        scope: LookupScope<'_>,
        bindings: impl IntoIterator<Item = &'a SkillEntry>,
    ) -> Result<Vec<ResolvedSkill>, Refusal> {
        let mut visiting = HashSet::new();
        let mut seen = HashSet::new();
        let mut output = Vec::new();
        for actual in bindings {
            self.visit(scope, actual, &mut visiting, &mut seen, &mut output)
                .map_err(VisitFailure::refusal)?;
        }
        Ok(output)
    }
}

#[cfg(all(test, feature = "datom"))]
impl SkillRegistry {
    /// The registry after its sources changed under it: the entry is no longer held.
    pub(crate) fn drop_entry(&mut self, name: &str) {
        self.entries.retain(|entry| entry.name != name);
    }

    /// The registry after its sources changed under it: the entry names one more dependency.
    pub(crate) fn depend(&mut self, name: &str, dependency: &str) {
        self.entries
            .iter_mut()
            .find(|entry| entry.name == name)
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
    }
    fn skill_names(&self) -> Result<Vec<String>, Refusal> {
        Ok(self
            .entries
            .chunk_by(|left, right| left.name == right.name)
            .map(|entries| entries[0].name.clone())
            .collect())
    }
    fn actual_skills(&self) -> Vec<ResolvedSkill> {
        self.entries.clone()
    }
}

/// Projects the authoritative registry into plain harness skill directories.
/// All source text comes from the resolved registry; this code never scans a
/// second skill repository or follows generated symlinks.
pub mod workspace {
    use super::{
        Diagnosing, LookupFailure, ModuleReferenceConversion, NamesSourcePath, ResolvedSkill,
        SkillRegistry, sha256, uniquely_ranked,
    };
    use crate::generated::{
        DeploymentDestination, ProjectionCandidate, PublishedContentDigest,
        PublishedInventoryDigest, RendererVersion, RepositoryRevision, SkillDirectory,
    };
    use signal_curriculum_nexus::{
        Diagnostic, IntegrityFailure, Refusal, RepositoryName, SourcePath, SourceRevision, Target,
        TemplateFault,
    };
    use std::{
        collections::BTreeMap,
        fs,
        io::Write,
        path::{Component, Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    /// Why a projection into a workspace was refused.
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum WorkspaceFailure {
        /// A module the projection holds could not be described.
        Held(IntegrityFailure),
        /// A module's target conditionals do not close or nest, at a line of its source.
        Template {
            path: SourcePath,
            line: usize,
            fault: TemplateFault,
        },
        /// The operating system refused a read or a write at this path.
        Unwritable(SourcePath, Diagnostic),
        /// An output path leaves the workspace.
        EscapesRoot(SourcePath),
        /// An output path crosses a symlink.
        CrossesSymlink(SourcePath),
        /// A parent of an output path is not a directory.
        ParentNotDirectory(SourcePath),
        /// No free name for an atomic write was found beside this output.
        NoAtomicName(SourcePath),
    }

    /// The refusal of the operating system at a path.
    fn unwritable(path: &Path) -> impl FnOnce(std::io::Error) -> WorkspaceFailure + '_ {
        move |error| WorkspaceFailure::Unwritable(path.source_path(), error.diagnostic())
    }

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
        fn render(&self, skill: &ResolvedSkill) -> Result<String, WorkspaceFailure>;
    }

    impl RendersSkill for Target {
        fn render(&self, skill: &ResolvedSkill) -> Result<String, WorkspaceFailure> {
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
                        return Err(WorkspaceFailure::Template {
                            path: skill.path.source_path(),
                            line: line_number,
                            fault: TemplateFault::UnsupportedDirective,
                        });
                    }
                    "{% else %}" => {
                        let Some((selected, saw_else)) = branches.last_mut() else {
                            return Err(WorkspaceFailure::Template {
                                path: skill.path.source_path(),
                                line: line_number,
                                fault: TemplateFault::ElseWithoutCondition,
                            });
                        };
                        if *saw_else {
                            return Err(WorkspaceFailure::Template {
                                path: skill.path.source_path(),
                                line: line_number,
                                fault: TemplateFault::DuplicateElse,
                            });
                        }
                        *selected = !*selected;
                        *saw_else = true;
                        continue;
                    }
                    "{% endif %}" => {
                        if branches.pop().is_none() {
                            return Err(WorkspaceFailure::Template {
                                path: skill.path.source_path(),
                                line: line_number,
                                fault: TemplateFault::EndifWithoutCondition,
                            });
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
                return Err(WorkspaceFailure::Template {
                    path: skill.path.source_path(),
                    line: skill.body.lines().count(),
                    fault: TemplateFault::Unterminated,
                });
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

        pub fn write(&self, registry: &SkillRegistry) -> Result<(), WorkspaceFailure> {
            self.project(registry).map(|_| ())
        }

        pub fn project(
            &self,
            registry: &SkillRegistry,
        ) -> Result<ProjectionCandidate, WorkspaceFailure> {
            fs::create_dir_all(&self.root).map_err(unwritable(&self.root))?;
            let mut skills = Vec::new();
            for entries in registry
                .entries
                .chunk_by(|left, right| left.name == right.name)
            {
                let name = &entries[0].name;
                let selection = name
                    .module_reference(&registry.kinds)
                    .map_err(Refusal::InvalidRequest)
                    .and_then(|reference| {
                        uniquely_ranked(
                            entries.iter().filter(|skill| skill.projectable),
                            registry.uneditioned_scope(),
                            &reference,
                        )
                        .map_err(LookupFailure::refusal)
                    });
                match selection {
                    Ok(Some(skill)) => skills.push(skill.clone()),
                    Ok(None) => {}
                    Err(refusal) => eprintln!("{name}: projection omitted: {refusal:?}"),
                }
            }
            let ids = skills
                .iter()
                .map(|skill| skill.name.clone())
                .collect::<Vec<_>>();
            let modules = skills
                .iter()
                .map(|skill| registry.describe(skill).map_err(WorkspaceFailure::Held))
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
                    Err(error) => return Err(unwritable(&root)(error)),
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
                fs::create_dir_all(parent).map_err(unwritable(parent))?;
                write_atomic(&path, contents.clone())?;
            }
            let destination = fs::canonicalize(&self.root).map_err(unwritable(&self.root))?;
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
        ) -> Result<(), WorkspaceFailure> {
            // A prior inventory is the ownership receipt. Without one, existing
            // directories may belong to the user and are left untouched.
            let inventory = self.safe(Path::new("modules"))?;
            let previous = match fs::read_to_string(&inventory) {
                Ok(text) => text
                    .lines()
                    .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
                    .collect::<Vec<_>>(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(unwritable(&inventory)(error)),
            };
            let surface = self.safe(Path::new(directory.path()))?;
            let entries = match fs::read_dir(&surface) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(unwritable(&surface)(e)),
            };
            for entry in entries {
                let entry = entry.map_err(unwritable(&surface))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                let metadata = fs::symlink_metadata(&path).map_err(unwritable(&path))?;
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
                            Err(error) => return Err(unwritable(&file)(error)),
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
                            Err(error) => return Err(unwritable(&empty)(error)),
                        }
                    }
                }
            }
            Ok(())
        }

        fn safe(&self, relative: &Path) -> Result<PathBuf, WorkspaceFailure> {
            if relative.is_absolute()
                || relative
                    .components()
                    .any(|component| !matches!(component, Component::Normal(_)))
            {
                return Err(WorkspaceFailure::EscapesRoot(relative.source_path()));
            }
            let root = fs::canonicalize(&self.root).map_err(unwritable(&self.root))?;
            let components = relative.components().collect::<Vec<_>>();
            let mut path = root;
            for (index, component) in components.iter().enumerate() {
                path.push(component.as_os_str());
                match fs::symlink_metadata(&path) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        return Err(WorkspaceFailure::CrossesSymlink(path.source_path()));
                    }
                    Ok(metadata) if index + 1 < components.len() && !metadata.is_dir() => {
                        return Err(WorkspaceFailure::ParentNotDirectory(path.source_path()));
                    }
                    Ok(_) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(unwritable(&path)(error)),
                }
            }
            Ok(path)
        }
    }

    fn write_atomic(path: &Path, contents: String) -> Result<(), WorkspaceFailure> {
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
                        return Err(unwritable(&candidate)(error));
                    }
                    if let Err(error) = fs::rename(&candidate, path) {
                        let _ = fs::remove_file(&candidate);
                        return Err(unwritable(path)(error));
                    }
                    temporary = Some(());
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(unwritable(&candidate)(error)),
            }
        }
        if temporary.is_none() {
            return Err(WorkspaceFailure::NoAtomicName(path.source_path()));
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
fn read_declarations(root: &Path) -> Result<Vec<ModuleDeclaration>, SourceFailure> {
    use datom_codec::{Actualizing, Budget, Datomizable, Potential};
    use protos::{Protosizable, ReaderBudget, Textualizable};
    let path = root.join(DECLARATIONS_FILE);
    let metadata = fs::symlink_metadata(&path).map_err(unreadable(&path))?;
    if !metadata.is_file() {
        return Err(invalid(&path, SourceFault::DeclarationsNotFile));
    }
    let text = fs::read_to_string(&path).map_err(unreadable(&path))?;
    Potential::<ModuleDeclarations>::from(text)
        .actualize(&mut Budget {
            remaining: 1_048_576,
            reader: ReaderBudget::try_from(1_048_576).expect("a constant reader budget"),
            depth: 0,
            maximum_depth: 1024,
        })
        .map(|ModuleDeclarations(declarations)| declarations)
        .map_err(|e| {
            invalid(
                &path,
                SourceFault::DeclarationsUnparsable(Diagnostic(
                    e.datomize(vec![]).protosize().textualize(),
                )),
            )
        })
}
#[cfg(not(feature = "datom"))]
fn read_declarations(root: &Path) -> Result<Vec<ModuleDeclaration>, SourceFailure> {
    Err(invalid(
        &root.join(DECLARATIONS_FILE),
        SourceFault::DeclarationsUnsupported,
    ))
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
    configuration: &RegistryConfiguration,
    reports: &mut Vec<DeclarationReport>,
) -> Result<Option<SkillEntry>, SourceFailure> {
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
            return Ok(None);
        }
    };
    let Some(mut identity) = identity else {
        report(name, DeclarationFinding::InvalidName);
        return Ok(None);
    };
    let authored = |fault| {
        invalid(
            &path,
            SourceFault::Authored(ModuleFault::Frontmatter(fault)),
        )
    };
    let text = fs::read_to_string(&path).map_err(unreadable(&path))?;
    let (header, _) = framed_source(&text).map_err(authored)?;
    identity.edition_option =
        declared_edition(header, &configuration.front_matter).map_err(authored)?;
    let projectable = configuration
        .kinds
        .legacy_harness_visible(row, header)
        .map_err(authored)?;
    let dependencies = dependencies(header, &configuration.kinds.kinds).map_err(authored)?;
    Ok(Some(SkillEntry {
        path,
        name,
        identity,
        body: text,
        dependencies,
        placement: match row.placement {
            Placement::System => signal_curriculum_nexus::StartupPlacement::System,
            Placement::Prompt => signal_curriculum_nexus::StartupPlacement::User,
        },
        projectable,
    }))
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

#[cfg(all(test, feature = "datom"))]
pub(crate) fn test_kinds() -> Vec<KindDeclaration> {
    test_kind_configuration().kinds
}

#[cfg(all(test, feature = "datom"))]
pub(crate) fn test_kind_configuration() -> KindConfiguration {
    offline::kind_configuration(
        include_str!("../reference/kinds.datom"),
        include_str!("../reference/legacy-harness-visibility.datom"),
    )
    .unwrap()
}

#[cfg(all(test, feature = "datom"))]
pub(crate) fn test_registry_configuration() -> RegistryConfiguration {
    offline::registry_configuration(
        include_str!("../reference/kinds.datom"),
        include_str!("../reference/legacy-harness-visibility.datom"),
        include_str!("../reference/front-matter.datom"),
        include_str!("../reference/edition-main-branch.datom"),
    )
    .unwrap()
}
