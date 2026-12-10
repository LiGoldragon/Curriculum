//! In-memory startup composition from the server's three authored repositories.
//! Callers supply module IDs and a faculty name, never paths or text.
use crate::{
    context_render::{ModuleContext, RenderedModule},
    faculty::NamesFaculty,
    registry::{ReferenceText, SkillRegistry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    FlowId, ModuleKind, RecordsPayloadSha256, RecordsText, StartupComposition, StartupPlacement,
    StartupSelection, SystemPayloadSha256, SystemText, UserPayloadSha256, UserText,
};
use std::{collections::BTreeSet, path::Path};

pub fn compose(
    registry: &SkillRegistry,
    records_root: &Path,
    selection: &StartupSelection,
) -> Result<StartupComposition, String> {
    if !selection.caller_faculty.is_valid_name() {
        return Err("invalid startup caller faculty".into());
    }
    let mut explicit = BTreeSet::new();
    let mut roots = Vec::new();
    for (references, placement) in [
        (&selection.system_modules.0, StartupPlacement::System),
        (&selection.user_modules.0, StartupPlacement::User),
    ] {
        for reference in references {
            let spelling = reference.reference_text()?;
            if !explicit.insert(spelling.clone()) {
                return Err("invalid, duplicate or cross-placement module ID".into());
            }
            if module_placement(&reference.module_kind).as_ref() != Some(&placement) {
                return Err(format!(
                    "module has the wrong startup placement: {spelling}"
                ));
            }
            roots.push((reference, spelling));
        }
    }
    if roots.is_empty() {
        return Err("startup requires at least one authored module".into());
    }
    let snapshot = registry
        .expand_bindings(
            roots
                .iter()
                .map(|(reference, spelling)| registry.resolve_reference(reference, spelling)),
        )
        .map_err(|error| error.to_string())?;
    let mut system = ModuleContext::default();
    let mut user = ModuleContext::default();
    let mut spirit = false;
    let mut intent = false;
    let mut provenance = Vec::new();
    for source in snapshot {
        let Some(placement) = module_placement(&source.identity.module_kind) else {
            continue;
        };
        let module = registry
            .describe(&source)
            .map_err(|error| error.to_string())?;
        spirit |= module.module_identity.module_kind == ModuleKind::Spirit;
        intent |= module.module_identity.module_kind == ModuleKind::Intent;
        let output = match placement {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let rendered = RenderedModule::from_source(&selection.target, &source.body)?;
        let ordinal = output.len();
        let rendering = output.push(&source.name, &module, &rendered)?;
        provenance.push(rendered.provenance(module, placement, ordinal, rendering));
    }
    if !spirit || !intent {
        return Err("startup requires explicit Spirit and seat-intent SYSTEM context".into());
    }
    let system_text = system.startup_text();
    let user_text = user.startup_text();
    let records_text = records(records_root, &selection.flow_id_vector)?;
    Ok(StartupComposition {
        system_payload_sha256: SystemPayloadSha256(sha256(system_text.as_bytes())),
        user_payload_sha256: UserPayloadSha256(sha256(user_text.as_bytes())),
        records_payload_sha256: RecordsPayloadSha256(sha256(records_text.as_bytes())),
        system_text: SystemText(system_text),
        user_text: UserText(user_text),
        records_text: RecordsText(records_text),
        context_provenance_vector: provenance,
    })
}

pub(crate) fn records(root: &Path, flows: &[FlowId]) -> Result<String, String> {
    let root =
        std::fs::canonicalize(root).map_err(|_| "record missing: records root".to_owned())?;
    let mut output = String::new();
    for flow in flows {
        let flow = flow.0.as_str();
        if !flow_id(flow) {
            return Err(format!("record missing: {flow}"));
        }
        let flow_root = root.join(flow);
        if std::fs::symlink_metadata(&flow_root)
            .map(|metadata| !metadata.is_dir() || metadata.file_type().is_symlink())
            .unwrap_or(true)
        {
            return Err(format!("record missing: {flow}"));
        }
        let flow_root =
            std::fs::canonicalize(&flow_root).map_err(|_| format!("record missing: {flow}"))?;
        if !flow_root.starts_with(&root) {
            return Err(format!("record missing: {flow}"));
        }
        let mut paths = Vec::new();
        for topic in ["words", "notion"] {
            let directory = flow_root.join(topic);
            match std::fs::symlink_metadata(&directory) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(format!("record missing: {flow}")),
                Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
                    return Err(format!("record missing: {flow}"));
                }
                Ok(_) => {}
            }
            let mut topic_paths = std::fs::read_dir(&directory)
                .map_err(|_| format!("record missing: {flow}"))?
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| format!("record missing: {flow}"))?;
            topic_paths.retain(|path| {
                path.extension().is_some_and(|extension| extension == "md")
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| !name.starts_with("archive-"))
            });
            topic_paths.sort();
            paths.extend(topic_paths);
        }
        for path in paths {
            let metadata =
                std::fs::symlink_metadata(&path).map_err(|_| format!("record missing: {flow}"))?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(format!("record missing: {flow}"));
            }
            let bytes = std::fs::read(&path).map_err(|_| format!("record missing: {flow}"))?;
            if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
                return Err(format!("record missing: {flow}"));
            }
            let text = String::from_utf8(bytes).map_err(|_| format!("record missing: {flow}"))?;
            if !output.is_empty() && !output.ends_with('\n') {
                output.push('\n');
            }
            output.push_str(&text);
            if !output.ends_with('\n') {
                output.push('\n');
            }
        }
    }
    Ok(output)
}

/// Where a module of this kind is placed in a startup; a Rationale is placed nowhere.
pub(crate) fn module_placement(kind: &ModuleKind) -> Option<StartupPlacement> {
    match kind {
        ModuleKind::Spirit | ModuleKind::Intent => Some(StartupPlacement::System),
        ModuleKind::Rationale => None,
        _ => Some(StartupPlacement::User),
    }
}
fn flow_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
