//! A role packet of the roles file, composed for its surface. The roles file
//! names modules only; their text is the registry's, and both are read for
//! each composition.
use crate::{
    context_render::{ModuleContext, RenderedModule},
    generated::{RoleDefinition, Roles},
    registry::{ResolvedSkill, SkillRegistry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextPayloadSha256, ContextRendering, ContextText, DescriptionPayloadSha256, DescriptionText,
    ModuleReference, Refusal, RegistryFailure, ResolvedModule, RoleComposition, RoleFault,
    RoleSelection, StartupPlacement, Surface, Target,
};

impl Roles {
    /// The role `selection` names. One the file defines twice is no role.
    pub fn compose(
        &self,
        registry: &SkillRegistry,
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
    fn compose(
        &self,
        model_id: signal_curriculum_nexus::ModelId,
        registry: &SkillRegistry,
    ) -> Result<RoleComposition, Refusal> {
        let target = match self.surface {
            Surface::ClaudeAgent => Target::Claude,
            Surface::CodexAgent => Target::Codex,
            Surface::PiAgent => Target::Pi,
        };
        let rendered = |reference: &ModuleReference| {
            let source = registry.resolve_held(reference)?;
            let module = registry
                .describe(source)
                .map_err(Refusal::IntegrityFailure)?;
            let rendered = RenderedModule::from_entry(&target, source, &module)
                .map_err(Refusal::IntegrityFailure)?;
            Ok::<(&ResolvedSkill, ResolvedModule, RenderedModule), Refusal>((
                source, module, rendered,
            ))
        };
        let (_, module, description) = rendered(&self.description_module.0)?;
        let description_text = module.string.trim().to_owned();
        let mut provenance = vec![description.provenance(
            module,
            StartupPlacement::System,
            0,
            ContextRendering::SeparateDescription,
        )];
        let mut context = ModuleContext::default();
        for reference in &self.context_modules.0 {
            let (source, module, rendered) = rendered(reference)?;
            let ordinal = context.len() + 1;
            let rendering = context
                .push(&source.name, &module, &rendered)
                .map_err(Refusal::IntegrityFailure)?;
            provenance.push(rendered.provenance(
                module,
                StartupPlacement::System,
                ordinal,
                rendering,
            ));
        }
        let context_text = context.role_text();
        Ok(RoleComposition {
            role_name: self.role_name.clone(),
            surface: self.surface.clone(),
            model_id,
            effort: self.effort.clone(),
            permission: self.permission.clone(),
            description_payload_sha256: DescriptionPayloadSha256(sha256(
                description_text.as_bytes(),
            )),
            context_payload_sha256: ContextPayloadSha256(sha256(context_text.as_bytes())),
            description_text: DescriptionText(description_text),
            context_text: ContextText(context_text),
            role_tools: self.role_tools.clone(),
            role_callers: self.role_callers.clone(),
            context_provenance_vector: provenance,
        })
    }
}
