//! The modules of the three context repositories, as their checkouts stand:
//! each repository's modules.datom declares them, and each is read whole. A
//! module that cannot be given is kept with what is wrong with it; the others
//! stand.

use crate::{
    datom,
    front_matter::FrontMatter,
    generated::{DeclaredNumber, ModuleDeclaration, ModuleDeclarations},
    kinds::{Kinds, Selector},
};
use meta_signal_curriculum_nexus::FrontMatterRule;
use pulldown_cmark::{Event, Parser, Tag};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    BodySha256, ContextProvenance, ContextRendering, DeclaredPlacement, DescriptionText,
    Diagnostic, IntegrityFailure, MarkdownSegment, MisnamedFile_Data, Module, ModuleDescription,
    ModuleFault, ModuleFile, ModuleIdentity, ModuleReference, Number, ReferenceVersion, Refusal,
    RenderedDescription, RenderedSha256, RepositoryName, ResolvedModule, Revision,
    SegmentByteLength, SegmentSha256, SourceFailure, SourceFault, SourcePath, SourceRelativePath,
    SourceRevision, SourceRoot, SourceSha256, StartupPlacement, Subversion, UnheldDependency_Data,
    markdown::AuthoredModuleName,
};
use std::{
    collections::{BTreeMap, btree_map},
    fs, io,
    path::{Path, PathBuf},
};

/// The file at a repository's root that declares its modules.
pub const DECLARATIONS_FILE: &str = "modules.datom";

/// What a registry is read from: the three context repositories, the kind
/// table and the front matter table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceConfiguration {
    pub roots: [PathBuf; 3],
    pub kinds: Kinds,
    pub front_matter: Vec<FrontMatterRule>,
}

impl SourceConfiguration {
    /// The registry as its repositories stand.
    pub fn standing(&self) -> Result<Registry, SourceFailure> {
        let mut modules = BTreeMap::new();
        for root in &self.roots {
            let revision = revision(root)?;
            let ModuleDeclarations(declarations) = datom::read_file(&root.join(DECLARATIONS_FILE))?;
            for declaration in declarations {
                let identity = declaration.identity();
                let name = identity.selector().0;
                match modules.entry(name) {
                    btree_map::Entry::Vacant(place) => {
                        place.insert(Declared {
                            read: self.entry(root, &revision, &declaration),
                            identity,
                        });
                    }
                    btree_map::Entry::Occupied(mut held) => {
                        held.get_mut().read = Err(SourceFailure::DuplicateModule(identity));
                    }
                }
            }
        }
        Ok(Registry {
            kinds: self.kinds.clone(),
            modules,
        })
    }

    /// The module a declaration of the repository at `root` declares.
    fn entry(
        &self,
        root: &Path,
        revision: &str,
        declaration: &ModuleDeclaration,
    ) -> Result<Entry, SourceFailure> {
        let identity = declaration.identity();
        let placement = self.kinds.placement(&identity.module_kind).ok_or_else(|| {
            invalid(
                &root.join(DECLARATIONS_FILE),
                SourceFault::DeclarationsUnsupported,
            )
        })?;
        let ModuleFile(file) = &declaration.module_file;
        let path = root.join(file);
        let source = fs::read_to_string(&path).map_err(unreadable(&path))?;
        let faulty = |fault| invalid(&path, SourceFault::ModuleFault(fault));
        let (front_matter, text) = FrontMatter::read(&source, &self.front_matter)
            .map_err(|fault| faulty(ModuleFault::FrontmatterFault(fault)))?;
        let dependencies = front_matter
            .dependencies(&self.kinds)
            .map_err(|fault| faulty(ModuleFault::FrontmatterFault(fault)))?;
        let description = front_matter
            .description()
            .map(|description| Some(RenderedDescription(description)))
            .map_err(|fault| faulty(ModuleFault::DescriptionFault(fault)))?
            .filter(|description| !description.0.trim().is_empty());
        let opening = identity
            .opening(file, description.as_ref())
            .ok_or_else(|| misnamed(root, &identity, file))?;
        Ok(Entry {
            placement,
            segment: opening + &nested(text),
            module: ResolvedModule {
                module_identity: identity,
                repository_name: RepositoryName(
                    root.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                ),
                source_revision: SourceRevision(revision.to_owned()),
                source_root: SourceRoot(root.to_string_lossy().into_owned()),
                source_relative_path: SourceRelativePath(file.clone()),
                declared_placement: DeclaredPlacement(
                    front_matter.value("placement").unwrap_or_default().into(),
                ),
                source_sha256: SourceSha256(sha256(&source)),
                body_sha256: BodySha256(sha256(text)),
                string: text.to_owned(),
                string_vector: dependencies
                    .iter()
                    .map(|dependency| dependency.selector().0)
                    .collect(),
            },
            description,
            dependencies,
        })
    }
}

/// The commit a checkout stands at, as its .git says.
fn revision(root: &Path) -> Result<String, SourceFailure> {
    let git = root.join(".git");
    let read = |file: &str| {
        let path = git.join(file);
        fs::read_to_string(&path).map_err(unreadable(&path))
    };
    let head = read("HEAD")?;
    let Some(reference) = head.trim().strip_prefix("ref: ") else {
        return Ok(head.trim().to_owned());
    };
    if git.join(reference).exists() {
        return Ok(read(reference)?.trim().to_owned());
    }
    read("packed-refs")?
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, name)| *name == reference)
        .map(|(revision, _)| revision.to_owned())
        .ok_or_else(|| invalid(root, SourceFault::UnbornBranch))
}

/// A module's text with its headings pushed down together, so that the
/// shallowest stands at level three, under the title and the description.
fn nested(text: &str) -> String {
    let headings: Vec<_> = Parser::new(text)
        .into_offset_iter()
        .filter_map(|(event, place)| match event {
            Event::Start(Tag::Heading { level, .. }) => Some((level as usize, place.start)),
            _ => None,
        })
        .filter(|(_, start)| text[*start..].starts_with('#'))
        .collect();
    let shallowest = headings.iter().map(|(level, _)| *level).min();
    let deeper = shallowest.map_or(0, |level| 3_usize.saturating_sub(level));
    let mut nested = text.to_owned();
    for (level, start) in headings.into_iter().rev() {
        nested.insert_str(start, &"#".repeat(deeper.min(6 - level)));
    }
    nested
}

fn misnamed(root: &Path, identity: &ModuleIdentity, file: &str) -> SourceFailure {
    invalid(
        &root.join(DECLARATIONS_FILE),
        SourceFault::MisnamedFile(MisnamedFile_Data {
            module_selector: identity.selector(),
            module_file: ModuleFile(file.to_owned()),
        }),
    )
}

pub(crate) fn invalid(path: &Path, fault: SourceFault) -> SourceFailure {
    SourceFailure::InvalidSource(signal_curriculum_nexus::InvalidSource_Data {
        source_path: SourcePath(path.to_string_lossy().into_owned()),
        source_fault: fault,
    })
}

/// The failure of a file the operating system did not give.
pub(crate) fn unreadable(path: &Path) -> impl FnOnce(io::Error) -> SourceFailure + '_ {
    move |error| invalid(path, SourceFault::Unreadable(Diagnostic(error.to_string())))
}

pub(crate) fn sha256(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

impl ModuleDeclaration {
    fn identity(&self) -> ModuleIdentity {
        let declared = &self.declared_module_identity;
        ModuleIdentity {
            module_kind: declared.module_kind.clone(),
            module_subject: declared.module_subject.clone(),
            number: match &declared.declared_number {
                DeclaredNumber::Number(number) => number.clone(),
                DeclaredNumber::Single(version) => Number {
                    version: *version,
                    subversion: Subversion(0),
                    revision: Revision(0),
                },
            },
        }
    }
}

trait Opens {
    /// The title and the description a module begins with in a prompt; none
    /// when its file is not named for it: `intent/seat/0.1.0.md`, or
    /// `intent/seat_0.1.0.md`, or `intent:seat:0.1.0.md`.
    fn opening(&self, file: &str, description: Option<&RenderedDescription>) -> Option<String>;
}

impl Opens for ModuleIdentity {
    fn opening(&self, file: &str, description: Option<&RenderedDescription>) -> Option<String> {
        let grouped = format!(
            "{}/{}_",
            self.module_kind.0.to_ascii_lowercase(),
            self.module_subject.0
        );
        let file = file.strip_prefix(&grouped).unwrap_or(file);
        AuthoredModuleName::from_source(self, &SourceRelativePath(file.to_owned()))?
            .opening(description)
    }
}

trait Selects {
    fn selects(&self, identity: &ModuleIdentity) -> bool;
}

impl Selects for ModuleReference {
    fn selects(&self, identity: &ModuleIdentity) -> bool {
        let number = &identity.number;
        self.module_kind == identity.module_kind
            && self.module_subject == identity.module_subject
            && match &self.reference_version {
                ReferenceVersion::Single(version) => *version == number.version,
                ReferenceVersion::Pair(pair) => {
                    (pair.version, pair.subversion) == (number.version, number.subversion)
                }
                ReferenceVersion::Exact(exact) => exact == number,
            }
    }
}

/// A module as it is given.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub module: ResolvedModule,
    pub description: Option<RenderedDescription>,
    pub placement: StartupPlacement,
    /// Its title, its description and its text, as they stand in a prompt.
    pub segment: String,
    dependencies: Vec<ModuleReference>,
}

impl Entry {
    /// Its name in writing, all three numbers in it.
    pub fn name(&self) -> String {
        self.module.module_identity.selector().0
    }

    /// The file its text is in.
    pub fn file(&self) -> PathBuf {
        Path::new(&self.module.source_root.0).join(&self.module.source_relative_path.0)
    }

    fn listed(&self) -> Module {
        Module {
            module_identity: self.module.module_identity.clone(),
            module_file: ModuleFile(self.file().to_string_lossy().into_owned()),
        }
    }

    /// Where it stands in a prompt as a segment of its own, and from what.
    pub(crate) fn placed(&self, placement: StartupPlacement, ordinal: usize) -> ContextProvenance {
        self.provenance(
            placement,
            ordinal,
            ContextRendering::MarkdownSegment(MarkdownSegment {
                rendered_description_option: self.description.clone(),
                segment_byte_length: SegmentByteLength(self.segment.len() as i64),
                segment_sha256: SegmentSha256(sha256(&self.segment)),
            }),
        )
    }

    pub(crate) fn provenance(
        &self,
        placement: StartupPlacement,
        ordinal: usize,
        rendering: ContextRendering,
    ) -> ContextProvenance {
        let module = self.module.clone();
        let rendered = match &self.description {
            Some(description) => sha256(&format!("{}\n\n{}", description.0, module.string)),
            None => sha256(&module.string),
        };
        ContextProvenance {
            module_identity: module.module_identity,
            repository_name: module.repository_name,
            source_revision: module.source_revision,
            source_relative_path: module.source_relative_path,
            source_sha256: module.source_sha256,
            body_sha256: module.body_sha256,
            rendered_sha256: RenderedSha256(rendered),
            startup_placement: placement,
            integer: ordinal as i64,
            context_rendering: rendering,
        }
    }
}

/// A declared module, or what is wrong with it.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Declared {
    identity: ModuleIdentity,
    read: Result<Entry, SourceFailure>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registry {
    pub kinds: Kinds,
    /// Each declared module by its name.
    modules: BTreeMap<String, Declared>,
}

impl Registry {
    /// The newest module a reference selects. One that cannot be given is
    /// refused by what is wrong with it; no older one is given in its place.
    pub fn resolve(&self, reference: &ModuleReference) -> Result<&Entry, Refusal> {
        self.newest(reference)
            .ok_or_else(|| Refusal::UnknownModule(reference.clone()))?
            .given()
            .map_err(refused)
    }

    fn newest(&self, reference: &ModuleReference) -> Option<&Declared> {
        self.modules
            .values()
            .filter(|declared| reference.selects(&declared.identity))
            .max_by_key(|declared| {
                let Number {
                    version,
                    subversion,
                    revision,
                } = &declared.identity.number;
                (*version, *subversion, *revision)
            })
    }

    /// These modules and all they depend on, each once, and each after what
    /// it depends on.
    pub fn expanded<'a>(
        &'a self,
        entries: impl IntoIterator<Item = &'a Entry>,
    ) -> Result<Vec<&'a Entry>, SourceFailure> {
        let mut given = Vec::new();
        for entry in entries {
            self.give(entry, &mut Vec::new(), &mut given)?;
        }
        Ok(given)
    }

    fn give<'a>(
        &'a self,
        entry: &'a Entry,
        above: &mut Vec<&'a Entry>,
        given: &mut Vec<&'a Entry>,
    ) -> Result<(), SourceFailure> {
        if given.iter().any(|other| std::ptr::eq(*other, entry)) {
            return Ok(());
        }
        let identity = &entry.module.module_identity;
        if above.iter().any(|other| std::ptr::eq(*other, entry)) {
            return Err(SourceFailure::DependencyCycle(identity.clone()));
        }
        above.push(entry);
        for dependency in &entry.dependencies {
            let declared = self.newest(dependency).ok_or_else(|| {
                SourceFailure::UnheldDependency(UnheldDependency_Data {
                    module_identity: identity.clone(),
                    module_selector: dependency.selector(),
                })
            })?;
            self.give(declared.given()?, above, given)?;
        }
        above.pop();
        given.push(entry);
        Ok(())
    }

    /// Each declared module that can be given with all it depends on.
    pub fn modules(&self) -> Vec<Module> {
        self.givable().map(Entry::listed).collect()
    }

    pub fn modules_verbose(&self) -> Vec<ModuleDescription> {
        self.givable()
            .map(|entry| ModuleDescription {
                module: entry.listed(),
                description_text: DescriptionText(
                    entry
                        .description
                        .as_ref()
                        .map_or_else(String::new, |description| description.0.clone()),
                ),
            })
            .collect()
    }

    fn givable(&self) -> impl Iterator<Item = &Entry> {
        self.modules
            .values()
            .filter_map(|declared| self.with_dependencies(declared).ok())
    }

    fn with_dependencies<'a>(&'a self, declared: &'a Declared) -> Result<&'a Entry, SourceFailure> {
        let entry = declared.given()?;
        self.expanded([entry]).map(|_| entry)
    }

    /// Each declared module that `modules` leaves out, and why.
    pub fn left_out(&self) -> Vec<String> {
        self.modules
            .iter()
            .filter_map(|(name, declared)| {
                let failure = self.with_dependencies(declared).err()?;
                Some(format!("{name} is left out: {}", datom::written(&failure)))
            })
            .collect()
    }
}

impl Declared {
    fn given(&self) -> Result<&Entry, SourceFailure> {
        self.read.as_ref().map_err(Clone::clone)
    }
}

/// The refusal of an answer that needs a module which cannot be given.
pub(crate) fn refused(failure: SourceFailure) -> Refusal {
    Refusal::IntegrityFailure(IntegrityFailure::SourceFailure(failure))
}
