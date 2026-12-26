//! What answers one ordinary input: the registry as its sources stand when
//! the input arrives, the roles file, and the directory the remembered
//! flows' records are read from.

use crate::{
    datom,
    generated::Roles,
    registry::{Entry, Registry, refused},
    startup,
};
use signal_curriculum_nexus::{
    Answering, MatchedStartupComposition, MatchedStartupSelection, Module, ModuleDescription,
    ModuleIdentity, ModuleReference, Output, Refusal, RegistryFailure, ResolvedModule,
    RoleComposition, RoleSelection, StartupComposition, StartupSelection,
};
use std::path::PathBuf;

/// What answers one input: the registry read for it, and the roles file and
/// the records directory configured then.
pub struct Curriculum {
    pub registry: Registry,
    pub roles_file: Option<PathBuf>,
    pub records_root: PathBuf,
}

impl Curriculum {
    /// The modules these references select and all they depend on.
    fn expanded(&self, references: &[ModuleReference]) -> Result<Vec<&Entry>, Refusal> {
        let selected = references
            .iter()
            .map(|reference| self.registry.resolve(reference))
            .collect::<Result<Vec<_>, _>>()?;
        self.registry.expanded(selected).map_err(refused)
    }
}

impl Answering for Curriculum {
    fn modules(&self) -> Result<Vec<Module>, Output> {
        Ok(self.registry.modules())
    }

    fn modules_verbose(&self) -> Result<Vec<ModuleDescription>, Output> {
        Ok(self.registry.modules_verbose())
    }

    fn resolve_skills(
        &self,
        module_reference_vector: &Vec<ModuleReference>,
    ) -> Result<Vec<ModuleIdentity>, Output> {
        self.expanded(module_reference_vector)
            .map(|entries| {
                let entries = entries.into_iter();
                entries
                    .map(|entry| entry.module.module_identity.clone())
                    .collect()
            })
            .map_err(Output::Rejected)
    }

    fn resolve_sources(
        &self,
        module_reference_vector: &Vec<ModuleReference>,
    ) -> Result<Vec<ResolvedModule>, Output> {
        self.expanded(module_reference_vector)
            .map(|entries| {
                entries
                    .into_iter()
                    .map(|entry| entry.module.clone())
                    .collect()
            })
            .map_err(Output::Rejected)
    }

    fn compose_startup(
        &self,
        startup_selection: &StartupSelection,
    ) -> Result<StartupComposition, Output> {
        startup::compose(&self.registry, &self.records_root, startup_selection)
            .map_err(Output::Rejected)
    }

    fn compose_role(&self, role_selection: &RoleSelection) -> Result<RoleComposition, Output> {
        let unread = |failure| Output::Rejected(Refusal::RegistryFailure(failure));
        let roles_file = self
            .roles_file
            .as_deref()
            .ok_or_else(|| unread(RegistryFailure::RolesUndeclared))?;
        datom::read_file::<Roles>(roles_file)
            .map_err(|failure| unread(RegistryFailure::SourceFailure(failure)))?
            .compose(&self.registry, role_selection)
            .map_err(Output::Rejected)
    }

    fn compose_matched_startup(
        &self,
        matched_startup_selection: &MatchedStartupSelection,
    ) -> Result<MatchedStartupComposition, Output> {
        startup::compose_matched(
            &self.registry,
            &self.records_root,
            matched_startup_selection,
        )
        .map_err(Output::Rejected)
    }
}
