//! Inspect or bind the registry from one caller-pinned source cohort.
use super::{RegistryError, ResolvesBindings, SkillEntry, SkillRegistry, invalid};
use crate::{
    client::{BudgetedActualizing, DatomFaulting, PresentsOutput},
    generated::{
        AdmittedModule, ContextSnapshots, DeclaredModuleName, ModuleSelection, OfflineContextReply,
        OfflineContextRequest, RepositorySnapshot, SkillProjection,
    },
    startup_metadata::sha256,
};
use datom_codec::Potential;
use signal_curriculum_nexus::{SourceRelativePath, SourceSha256};
use std::{collections::HashSet, path::PathBuf};

pub fn run(request: &str) -> Result<String, String> {
    Potential::<OfflineContextRequest>::from(request)
        .actualize_with_limit(i64::try_from(request.len()).map_err(|error| error.to_string())?)
        .map_err(|error| error.datom_fault().to_string())
        .and_then(|request| request.answer().map_err(|error| error.to_string()))
        .map(|reply| reply.datom_text())
}

impl OfflineContextRequest {
    pub fn answer(self) -> Result<OfflineContextReply, RegistryError> {
        match self {
            Self::Inspect(snapshots) => {
                let context = PinnedContext::open(snapshots)?;
                let modules = context
                    .registry
                    .admitted_sources()?
                    .into_iter()
                    .map(|module| context.describe(module))
                    .collect::<Result<_, _>>()?;
                Ok(OfflineContextReply::Inspected(modules))
            }
            Self::Resolve(selection) => {
                let context = PinnedContext::open(selection.context_snapshots)?;
                let selections = selection
                    .module_selector_vector
                    .into_iter()
                    .map(|selector| {
                        let module = context.registry.resolve_binding(&selector.0)?;
                        module.verify_source()?;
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
    fn open(source: ContextSnapshots) -> Result<Self, RegistryError> {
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
                return Err(invalid(
                    &PathBuf::from(&snapshot.source_root.0),
                    "invalid or duplicate repository name",
                ));
            }
        }
        let roots = snapshots
            .each_ref()
            .map(|snapshot| PathBuf::from(&snapshot.source_root.0));
        let revisions = snapshots
            .each_ref()
            .map(|snapshot| snapshot.source_revision.0.clone());
        let registry = SkillRegistry::from_context_repositories(&roots, &revisions)?;
        if let Some(report) = registry.reports().first() {
            return Err(invalid(&report.declarations, report));
        }
        Ok(Self {
            registry,
            snapshots,
        })
    }

    fn describe(&self, module: &SkillEntry) -> Result<AdmittedModule, RegistryError> {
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
            .ok_or_else(|| invalid(&module.path, "outside configured roots"))?;
        let snapshot = &self.snapshots[index];
        let relative = relative
            .to_str()
            .ok_or_else(|| invalid(&module.path, "source path is not UTF-8"))?;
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
