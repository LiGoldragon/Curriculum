//! Role metadata contains IDs only. Authored text is resolved by the same registry.
use crate::{
    faculty::NamesFaculty,
    context_render::{ModuleContext, RenderedModule},
    generated::{RoleDefinition, Roles},
    registry::{ReferenceText, SkillRegistry, valid_segment},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextPayloadSha256, ContextRendering, ContextText, DescriptionPayloadSha256, DescriptionText,
    RoleCallers, RoleComposition, RoleSelection, RoleTools, StartupPlacement, Surface, Target,
};

pub fn validate(roles: &Roles) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for role in &roles.role_definition_vector {
        let surface = format!("{:?}", role.surface);
        if !valid_segment(&role.role_name.0)
            || !seen.insert((role.role_name.clone(), surface))
            || role.model_id.0.is_empty()
            || !role
                .model_id
                .0
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        {
            return Err("invalid or duplicate role metadata".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for id in std::iter::once(&role.description_module.0).chain(&role.context_modules.0) {
            let text = id.reference_text().map_err(|_| "invalid role module ID")?;
            if !ids.insert(text) {
                return Err("invalid or duplicate role module ID".into());
            }
        }
        if role.context_modules.0.is_empty() {
            return Err("role context must not be empty".into());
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
                    return Err("invalid or duplicate role tool".into());
                }
            }
        }
        if let RoleCallers::Only(callers) = &role.role_callers {
            let mut seen = std::collections::BTreeSet::new();
            if callers.is_empty() {
                return Err("empty caller allowlist".into());
            }
            for caller in callers {
                if !caller.is_valid_name()
                    || !seen.insert((
                        caller.faculty_role.0.as_str(),
                        caller.faculty_domain.0.as_str(),
                    ))
                {
                    return Err("invalid or duplicate caller faculty".into());
                }
            }
        }
    }
    Ok(())
}

pub fn compose(
    registry: &SkillRegistry,
    roles: &Roles,
    selection: &RoleSelection,
) -> Result<RoleComposition, String> {
    validate(roles)?;
    let role: &RoleDefinition = roles
        .role_definition_vector
        .iter()
        .find(|r| r.role_name == selection.role_name && r.surface == selection.surface)
        .ok_or("unknown role/surface")?;
    let roots = std::iter::once(&role.description_module.0)
        .chain(&role.context_modules.0)
        .map(|reference| Ok((reference, reference.reference_text()?)))
        .collect::<Result<Vec<_>, String>>()?;
    // Binding only: no dependency closure or ambient files. The description
    // reference is first and resolves exactly one concrete module.
    let sources = registry
        .unique_bindings(
            roots
                .iter()
                .map(|(reference, spelling)| registry.resolve_reference(reference, spelling)),
        )
        .map_err(|error| error.to_string())?;
    let target = match role.surface {
        Surface::ClaudeAgent => Target::Claude,
        Surface::CodexAgent => Target::Codex,
        Surface::PiAgent => Target::Pi,
    };
    let mut sources = sources.into_iter();
    let description = sources.next().ok_or("role description was not resolved")?;
    let description_rendered = RenderedModule::from_source(&target, &description.body)?;
    let description_text = description_rendered.interior();
    let mut provenance = vec![description_rendered.provenance(
        registry.describe(&description).map_err(|e| e.to_string())?,
        StartupPlacement::System,
        0,
        ContextRendering::SeparateDescription,
    )];
    let mut context = ModuleContext::default();
    for source in sources {
        let rendered = RenderedModule::from_source(&target, &source.body)?;
        let declared_name = source.name.clone();
        let module = registry.describe(&source).map_err(|e| e.to_string())?;
        let ordinal = context.len() + 1;
        let rendering = context.push(&declared_name, &module, &rendered)?;
        provenance.push(rendered.provenance(module, StartupPlacement::System, ordinal, rendering));
    }
    let context_text = context.role_text();
    Ok(RoleComposition {
        role_name: role.role_name.clone(),
        surface: role.surface.clone(),
        model_id: role.model_id.clone(),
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

#[cfg(feature = "datom")]
pub fn read_declared() -> Result<Option<Roles>, String> {
    use datom_codec::{Actualizing, Budget, Potential};
    use protos::ReaderBudget;
    let Some(path) = std::env::var_os("CURRICULUM_ROLES_FILE") else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let crate::generated::RolesDocument::Roles(roles) =
        Potential::<crate::generated::RolesDocument>::from(text)
            .actualize(&mut Budget {
                remaining: 1_048_576,
                reader: ReaderBudget::try_from(1_048_576).expect("a constant reader budget"),
                depth: 0,
                maximum_depth: 1024,
            })
            .map_err(|_| "invalid ID-only roles declaration".to_owned())?;
    validate(&roles)?;
    Ok(Some(roles))
}
#[cfg(not(feature = "datom"))]
pub fn read_declared() -> Result<Option<Roles>, String> {
    if std::env::var_os("CURRICULUM_ROLES_FILE").is_some() {
        Err("declared roles require the datom package feature".into())
    } else {
        Ok(None)
    }
}
