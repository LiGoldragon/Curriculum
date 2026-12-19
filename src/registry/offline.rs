//! Inspect or bind the registry from one caller-pinned source cohort.
use super::{
    DeclarationFinding, DeclarationReport, FaultsHeldModule, KindConfiguration, NamesSourcePath,
    RegistryConfiguration, SkillEntry, SkillRegistry,
};
use crate::{
    client::{BudgetedActualizing, DatomFaulting, PresentsOutput},
    generated::{
        AdmittedModule, ContextSnapshots, DeclaredModuleName, ModuleSelection, OfflineContextReply,
        OfflineContextRequest, RepositorySnapshot, SkillProjection,
    },
    startup_metadata::sha256,
};
use datom_codec::{Datomizable, Potential};
use meta_signal_curriculum_nexus::{
    FrontMatterRule, KindDeclaration, LegacyHarnessVisibility_Data, Set,
};
use signal_curriculum_nexus::{
    BranchName, ModuleFault, ModuleFile, ModuleSelector, Refusal, SourceFailure, SourcePath,
    SourceRelativePath, SourceSha256,
};
use std::{collections::HashSet, path::PathBuf};

/// Why the offline reader refused: what the registry refuses with, or what only
/// a cohort pinned by a caller can fail.
#[derive(Clone, Debug, Eq, PartialEq, Datomizable)]
pub enum OfflineFailure {
    /// The sources could not be read as a registry.
    Source(SourceFailure),
    /// A selector or a held module was refused as it is by the Nexus.
    Refused(Refusal),
    /// A repository name is not a valid segment, or is given twice, at this root.
    InvalidRepositoryName(SourcePath),
    /// A declaration put no module in the registry.
    Unadmitted(UnadmittedDeclaration),
    /// A module's path cannot be written as text.
    PathNotText(SourcePath),
}

/// A declaration of a pinned cohort that admitted no module.
#[derive(Clone, Debug, Eq, PartialEq, Datomizable)]
pub struct UnadmittedDeclaration {
    pub declarations: SourcePath,
    pub name: ModuleSelector,
    pub finding: UnadmittedFinding,
}

#[derive(Clone, Debug, Eq, PartialEq, Datomizable)]
pub enum UnadmittedFinding {
    /// The declared file does not exist.
    Absent(ModuleFile),
    /// The declared file is not a plain file inside the source, reached through no link.
    Unplaceable(ModuleFile),
    /// The declared kind, subject and version make no valid name.
    InvalidName,
    /// The declared kind is in no row of the configured kind table.
    UnknownKind,
    /// The module's own declaration, source or dependencies failed as written.
    Refused(Box<SourceFailure>),
}

impl From<&DeclarationReport> for UnadmittedDeclaration {
    fn from(report: &DeclarationReport) -> Self {
        let file = |path: &PathBuf| ModuleFile(path.to_string_lossy().into_owned());
        Self {
            declarations: report.declarations.source_path(),
            name: ModuleSelector(report.name.clone()),
            finding: match &report.finding {
                DeclarationFinding::Absent(path) => UnadmittedFinding::Absent(file(path)),
                DeclarationFinding::Unplaceable(path) => UnadmittedFinding::Unplaceable(file(path)),
                DeclarationFinding::InvalidName => UnadmittedFinding::InvalidName,
                DeclarationFinding::UnknownKind => UnadmittedFinding::UnknownKind,
                DeclarationFinding::Refused(failure) => {
                    UnadmittedFinding::Refused(Box::new(failure.clone()))
                }
            },
        }
    }
}

fn read_setting(text: &str) -> Result<Set, String> {
    Potential::<Set>::from(text)
        .actualize_with_limit(i64::try_from(text.len()).map_err(|error| error.to_string())?)
        .map_err(|error| error.datom_fault().to_string())
}

pub fn read_kinds(text: &str) -> Result<Vec<KindDeclaration>, String> {
    match read_setting(text)? {
        Set::Kinds(rows) => Ok(rows),
        _ => Err("expected the Kinds setting".into()),
    }
}

pub fn read_front_matter(text: &str) -> Result<Vec<FrontMatterRule>, String> {
    match read_setting(text)? {
        Set::FrontMatter(rows) => Ok(rows),
        _ => Err("expected the FrontMatter setting".into()),
    }
}

pub fn read_legacy_harness_visibility(text: &str) -> Result<LegacyHarnessVisibility_Data, String> {
    match read_setting(text)? {
        Set::LegacyHarnessVisibility(selection) => Ok(selection),
        _ => Err("expected the LegacyHarnessVisibility setting".into()),
    }
}

pub fn read_edition_main_branch(text: &str) -> Result<BranchName, String> {
    match read_setting(text)? {
        Set::EditionMainBranch(branch) if crate::naming::bare_name(&branch.0) => Ok(branch),
        Set::EditionMainBranch(branch) => Err(format!("invalid EditionMainBranch: {:?}", branch.0)),
        _ => Err("expected the EditionMainBranch setting".into()),
    }
}

/// The kind configuration from the texts of the Kinds and
/// LegacyHarnessVisibility settings.
pub fn kind_configuration(
    kinds: &str,
    legacy_harness_visibility: &str,
) -> Result<KindConfiguration, String> {
    Ok(KindConfiguration {
        kinds: read_kinds(kinds)?,
        legacy_harness_visibility: read_legacy_harness_visibility(legacy_harness_visibility)?,
    })
}

pub fn registry_configuration(
    kinds: &str,
    visibility: &str,
    front_matter: &str,
    edition_main_branch: &str,
) -> Result<RegistryConfiguration, String> {
    Ok(RegistryConfiguration {
        kinds: kind_configuration(kinds, visibility)?,
        front_matter: read_front_matter(front_matter)?,
        edition_main_branch: Some(read_edition_main_branch(edition_main_branch)?),
    })
}

pub fn run(request: &str, configuration: &RegistryConfiguration) -> Result<String, String> {
    Potential::<OfflineContextRequest>::from(request)
        .actualize_with_limit(i64::try_from(request.len()).map_err(|error| error.to_string())?)
        .map_err(|error| error.datom_fault().to_string())
        .and_then(|request| {
            request
                .answer(configuration)
                .map_err(|failure| failure.datom_text())
        })
        .map(|reply| reply.datom_text())
}

impl OfflineContextRequest {
    pub fn answer(
        self,
        configuration: &RegistryConfiguration,
    ) -> Result<OfflineContextReply, OfflineFailure> {
        match self {
            Self::Inspect(snapshots) => {
                let context = PinnedContext::open(snapshots, configuration)?;
                let modules = context
                    .registry
                    .admitted_sources()
                    .map_err(|failure| OfflineFailure::Refused(Refusal::SourceIntegrity(failure)))?
                    .into_iter()
                    .map(|module| context.describe(module))
                    .collect::<Result<_, _>>()?;
                Ok(OfflineContextReply::Inspected(modules))
            }
            Self::Resolve(selection) => {
                let context = PinnedContext::open(selection.context_snapshots, configuration)?;
                let selections = selection
                    .module_selector_vector
                    .into_iter()
                    .map(|selector| {
                        let module = context
                            .registry
                            .resolve_binding(&selector.0)
                            .map_err(OfflineFailure::Refused)?;
                        module.verify_source().map_err(|failure| {
                            OfflineFailure::Refused(Refusal::SourceIntegrity(failure))
                        })?;
                        Ok(ModuleSelection {
                            module_selector: selector,
                            admitted_module: context.describe(module)?,
                        })
                    })
                    .collect::<Result<_, _>>()?;
                Ok(OfflineContextReply::Resolved(selections))
            }
        }
    }
}

struct PinnedContext {
    registry: SkillRegistry,
    snapshots: [RepositorySnapshot; 3],
}

impl PinnedContext {
    fn open(
        source: ContextSnapshots,
        configuration: &RegistryConfiguration,
    ) -> Result<Self, OfflineFailure> {
        let snapshots = [
            source.first_repository_snapshot,
            source.second_repository_snapshot,
            source.third_repository_snapshot,
        ];
        let mut names = HashSet::new();
        for snapshot in &snapshots {
            if !super::valid_segment(&snapshot.repository_name.0)
                || !names.insert(&snapshot.repository_name)
            {
                return Err(OfflineFailure::InvalidRepositoryName(
                    PathBuf::from(&snapshot.source_root.0).source_path(),
                ));
            }
        }
        let roots = snapshots
            .each_ref()
            .map(|snapshot| PathBuf::from(&snapshot.source_root.0));
        let revisions = snapshots
            .each_ref()
            .map(|snapshot| snapshot.source_revision.0.clone());
        let registry = SkillRegistry::from_context_repositories(&roots, &revisions, configuration)
            .map_err(OfflineFailure::Source)?;
        if let Some(report) = registry.reports().first() {
            return Err(OfflineFailure::Unadmitted(report.into()));
        }
        Ok(Self {
            registry,
            snapshots,
        })
    }

    fn describe(&self, module: &SkillEntry) -> Result<AdmittedModule, OfflineFailure> {
        let (index, relative) = self
            .registry
            .roots
            .iter()
            .enumerate()
            .find_map(|(index, root)| {
                module
                    .path
                    .strip_prefix(root)
                    .ok()
                    .map(|path| (index, path))
            })
            .ok_or_else(|| {
                OfflineFailure::Refused(Refusal::SourceIntegrity(
                    ModuleFault::OutsideRoots.in_module(&module.identity),
                ))
            })?;
        let snapshot = &self.snapshots[index];
        let relative = relative
            .to_str()
            .ok_or_else(|| OfflineFailure::PathNotText(module.path.source_path()))?;
        Ok(AdmittedModule {
            declared_module_name: DeclaredModuleName(module.name.clone()),
            module_identity: module.identity.clone(),
            repository_name: snapshot.repository_name.clone(),
            source_revision: snapshot.source_revision.clone(),
            source_relative_path: SourceRelativePath(relative.into()),
            source_sha256: SourceSha256(sha256(module.body.as_bytes())),
            skill_projection: if module.projectable {
                SkillProjection::Projected
            } else {
                SkillProjection::NotProjected
            },
        })
    }
}
