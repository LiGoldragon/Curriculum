//! A role packet of the roles file, composed for its surface. The roles file
//! names modules only; their text is the registry's, and both are read for
//! each composition.
use crate::{
    generated::{RoleDefinition, Roles},
    registry::{Registry, sha256},
    startup::texts,
};
use signal_curriculum_nexus::{
    ContextPayloadSha256, ContextRendering, ContextText, DescriptionPayloadSha256, DescriptionText,
    ModelId, Refusal, RegistryFailure, RoleComposition, RoleFault, RoleSelection, StartupPlacement,
    markdown::prelude,
};

impl Roles {
    /// The role `selection` names. One the file defines twice is no role.
    pub fn compose(
        &self,
        registry: &Registry,
        selection: &RoleSelection,
    ) -> Result<RoleComposition, Refusal> {
        let mut named = self
            .role_definition_vector
            .iter()
            .filter(|role| role.role_name == selection.role_name)
            .filter(|role| role.surface == selection.surface);
        let role = named
            .next()
            .ok_or_else(|| Refusal::UnknownRole(selection.clone()))?;
        if named.next().is_some() {
            return Err(Refusal::RegistryFailure(RegistryFailure::RoleFault(
                RoleFault::InvalidMetadata,
            )));
        }
        role.compose(role.model_id(self, registry)?, registry)
    }
}

impl RoleDefinition {
    /// The packet on `model_id`. Its description is the description module's
    /// text; its context is the modules it names, in that order, and none
    /// that they depend on.
    fn compose(&self, model_id: ModelId, registry: &Registry) -> Result<RoleComposition, Refusal> {
        let description = registry.resolve(&self.description_module.0)?;
        let context = self
            .context_modules
            .0
            .iter()
            .map(|reference| registry.resolve(reference))
            .collect::<Result<Vec<_>, _>>()?;
        let mut provenance = vec![description.provenance(
            StartupPlacement::System,
            0,
            ContextRendering::SeparateDescription,
        )];
        provenance.extend(
            context
                .iter()
                .enumerate()
                .map(|(place, entry)| entry.placed(StartupPlacement::System, place + 1)),
        );
        let description_text = description.module.string.trim().to_owned();
        let context_text = if context.is_empty() {
            prelude(&[]) + "\n"
        } else {
            texts(&context).concat()
        };
        Ok(RoleComposition {
            role_name: self.role_name.clone(),
            surface: self.surface.clone(),
            model_id,
            effort: self.effort.clone(),
            permission: self.permission.clone(),
            description_payload_sha256: DescriptionPayloadSha256(sha256(&description_text)),
            context_payload_sha256: ContextPayloadSha256(sha256(&context_text)),
            description_text: DescriptionText(description_text),
            context_text: ContextText(context_text),
            role_tools: self.role_tools.clone(),
            role_callers: self.role_callers.clone(),
            context_provenance_vector: provenance,
        })
    }
}
