//! Role metadata contains IDs only. Authored text is resolved by the same registry.
use crate::{
    context_render::{ModuleContext, RenderedModule},
    faculty::NamesFaculty,
    generated::{RoleDefinition, Roles},
    model_table::ModelTable,
    registry::{ReferenceText, SkillRegistry, valid_segment},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextPayloadSha256, ContextRendering, ContextText, DescriptionPayloadSha256, DescriptionText,
    Refusal, RegistryFailure, RoleCallers, RoleComposition, RoleFault, RoleSelection, RoleTools,
    StartupPlacement, Surface, Target,
};

pub fn validate(roles: &Roles) -> Result<(), RoleFault> {
    let mut seen = std::collections::BTreeSet::new();
    for role in &roles.role_definition_vector {
        let surface = format!("{:?}", role.surface);
        if !valid_segment(&role.role_name.0) || !seen.insert((role.role_name.clone(), surface)) {
            return Err(RoleFault::InvalidMetadata);
        }
        let mut ids = std::collections::BTreeSet::new();
        for id in std::iter::once(&role.description_module.0).chain(&role.context_modules.0) {
            let text = id
                .reference_text()
                .map_err(|_| RoleFault::InvalidModuleId)?;
            if !ids.insert(text) {
                return Err(RoleFault::DuplicateModuleId);
            }
        }
        if role.context_modules.0.is_empty() {
            return Err(RoleFault::EmptyContext);
        }
        if let RoleTools::Explicit(tools) = &role.role_tools {
            let mut seen = std::collections::BTreeSet::new();
            for tool in tools {
                if !matches!(
                    tool.as_str(),
                    "Read"
                        | "Grep"
                        | "Glob"
                        | "Bash"
                        | "Edit"
                        | "Write"
                        | "WebFetch"
                        | "WebSearch"
                        | "LSP"
                        | "Agent"
                        | "Artifact"
                        | "ToolSearch"
                        | "ArtifactData"
                        | "ArtifactComments"
                ) || !seen.insert(tool)
                {
                    return Err(RoleFault::InvalidTool);
                }
            }
        }
        if let RoleCallers::Only(callers) = &role.role_callers {
            let mut seen = std::collections::BTreeSet::new();
            if callers.is_empty() {
                return Err(RoleFault::EmptyCallers);
            }
            for caller in callers {
                if !caller.is_valid_name()
                    || !seen.insert((
                        caller.faculty_role.0.as_str(),
                        caller.faculty_domain.0.as_str(),
                    ))
                {
                    return Err(RoleFault::InvalidCaller);
                }
            }
        }
    }
    Ok(())
}

/// The role `selection` names, composed for its surface, on the model
/// `models` gives it.
pub fn compose(
    registry: &SkillRegistry,
    roles: &Roles,
    models: &ModelTable,
    selection: &RoleSelection,
) -> Result<RoleComposition, Refusal> {
    let invalid_roles = |fault| Refusal::RegistryUnavailable(RegistryFailure::InvalidRoles(fault));
    validate(roles).map_err(invalid_roles)?;
    let role: &RoleDefinition = roles
        .role_definition_vector
        .iter()
        .find(|r| r.role_name == selection.role_name && r.surface == selection.surface)
        .ok_or_else(|| Refusal::UnknownRole(selection.clone()))?;
    let model_id = models.model_id(roles, role)?;
    // Binding only: no dependency closure or ambient files. The description
    // reference is first and resolves exactly one concrete module.
    let sources = SkillRegistry::unique_bindings(
        std::iter::once(&role.description_module.0)
            .chain(&role.context_modules.0)
            .map(|reference| registry.resolve_held(reference))
            .collect::<Result<Vec<_>, _>>()?,
    );
    let target = match role.surface {
        Surface::ClaudeAgent => Target::Claude,
        Surface::CodexAgent => Target::Codex,
        Surface::PiAgent => Target::Pi,
    };
    let mut sources = sources.into_iter();
    let description = sources
        .next()
        .ok_or_else(|| invalid_roles(RoleFault::UnresolvedDescription))?;
    let description_rendered =
        RenderedModule::from_entry(&target, &description).map_err(Refusal::SourceIntegrity)?;
    let description_text = description_rendered.interior();
    let mut provenance = vec![
        description_rendered.provenance(
            registry
                .describe(&description)
                .map_err(Refusal::SourceIntegrity)?,
            StartupPlacement::System,
            0,
            ContextRendering::SeparateDescription,
        ),
    ];
    let mut context = ModuleContext::default();
    for source in sources {
        let rendered =
            RenderedModule::from_entry(&target, &source).map_err(Refusal::SourceIntegrity)?;
        let declared_name = source.name.clone();
        let module = registry
            .describe(&source)
            .map_err(Refusal::SourceIntegrity)?;
        let ordinal = context.len() + 1;
        let rendering = context
            .push(&declared_name, &module, &rendered)
            .map_err(Refusal::SourceIntegrity)?;
        provenance.push(rendered.provenance(module, StartupPlacement::System, ordinal, rendering));
    }
    let context_text = context.role_text();
    Ok(RoleComposition {
        role_name: role.role_name.clone(),
        surface: role.surface.clone(),
        model_id,
        effort: role.effort.clone(),
        permission: role.permission.clone(),
        description_payload_sha256: DescriptionPayloadSha256(sha256(description_text.as_bytes())),
        context_payload_sha256: ContextPayloadSha256(sha256(context_text.as_bytes())),
        description_text: DescriptionText(description_text),
        context_text: ContextText(context_text),
        role_tools: role.role_tools.clone(),
        role_callers: role.role_callers.clone(),
        context_provenance_vector: provenance,
    })
}

/// The roles in memory: those the roles file declares, none when no roles
/// file is set, or the failure that kept the file from being read. They are
/// loaded when Curriculum starts and again when the roles file is set or
/// cleared, and never on an unrelated call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldRoles {
    Declared(Roles),
    Undeclared,
    Unloadable(RegistryFailure),
}

impl HeldRoles {
    /// The roles `roles_file` declares, or none when it is not set.
    pub fn loaded(roles_file: Option<&std::path::Path>) -> Self {
        match roles_file.map(read) {
            None => Self::Undeclared,
            Some(Ok(roles)) => Self::Declared(roles),
            Some(Err(failure)) => Self::Unloadable(failure),
        }
    }

    /// The declared roles, or the failure `ComposeRole` is answered with.
    pub fn declared(&self) -> Result<&Roles, RegistryFailure> {
        match self {
            Self::Declared(roles) => Ok(roles),
            Self::Undeclared => Err(RegistryFailure::RolesUndeclared),
            Self::Unloadable(failure) => Err(failure.clone()),
        }
    }
}

/// What reading one of Curriculum's own datom files may spend.
#[cfg(feature = "datom")]
pub(crate) trait FileBudget {
    fn file() -> Self;
}

#[cfg(feature = "datom")]
impl FileBudget for datom_codec::Budget {
    fn file() -> Self {
        Self {
            remaining: 1_048_576,
            reader: protos::ReaderBudget::try_from(1_048_576).expect("a constant reader budget"),
            depth: 0,
            maximum_depth: 1024,
        }
    }
}

/// The roles a roles file declares, validated.
#[cfg(feature = "datom")]
pub fn read(path: &std::path::Path) -> Result<Roles, RegistryFailure> {
    use crate::registry::{invalid, unreadable};
    use datom_codec::{Actualizing, Budget, Datomizable, Potential};
    use protos::{Protosizable, Textualizable};
    use signal_curriculum_nexus::{Diagnostic, SourceFault};
    let text = std::fs::read_to_string(path)
        .map_err(|error| RegistryFailure::Unreadable(unreadable(path)(error)))?;
    let roles = Potential::<Roles>::from(text)
        .actualize(&mut Budget::file())
        .map_err(|error| {
            RegistryFailure::Unreadable(invalid(
                path,
                SourceFault::DeclarationsUnparsable(Diagnostic(
                    error.datomize(vec![]).protosize().textualize(),
                )),
            ))
        })?;
    validate(&roles).map_err(RegistryFailure::InvalidRoles)?;
    Ok(roles)
}

/// Without the datom feature no roles file can be read, as no source's
/// declarations can.
#[cfg(not(feature = "datom"))]
pub fn read(path: &std::path::Path) -> Result<Roles, RegistryFailure> {
    use signal_curriculum_nexus::SourceFault;
    Err(RegistryFailure::Unreadable(crate::registry::invalid(
        path,
        SourceFault::DeclarationsUnsupported,
    )))
}
