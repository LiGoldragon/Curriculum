//! In-memory startup composition from the server's three authored repositories.
//! Callers supply module IDs and a metaflow address, never paths or text.
use crate::{
    registry::{ExpandsSkills, IdentityText, ModuleIdentityConversion, SkillRegistry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextProvenance, FlowId, ModuleKind, RecordsPayloadSha256, RecordsText, RenderedSha256,
    StartupComposition, StartupPlacement, StartupSelection, SystemPayloadSha256, SystemText,
    UserPayloadSha256, UserText,
};
use std::{collections::BTreeSet, path::Path};

pub fn compose(
    registry: &SkillRegistry,
    records_root: &Path,
    selection: &StartupSelection,
) -> Result<StartupComposition, String> {
    let caller = &selection.caller_metaflow;
    if !word(&caller.first_string)
        || !word(&caller.second_string)
        || !matches!(
            caller.third_string.as_str(),
            "Primary"
                | "Secondary"
                | "Tertiary"
                | "Quaternary"
                | "Fable"
                | "Opus"
                | "Sonnet"
                | "Haiku"
                | "Astra"
                | "Sol"
                | "Luna"
                | "Terra"
        )
    {
        return Err("invalid metaflow address".into());
    }
    let mut explicit = BTreeSet::new();
    for (identities, placement) in [
        (&selection.system_modules.0, StartupPlacement::System),
        (&selection.user_modules.0, StartupPlacement::User),
    ] {
        for identity in identities {
            let name = identity.identity_text()?;
            if !crate::registry::valid_id(&name) || !explicit.insert(name.clone()) {
                return Err("invalid, duplicate or cross-placement module ID".into());
            }
            if identity.module_kind.startup_placement().as_ref() != Some(&placement) {
                return Err(format!("module has the wrong startup placement: {name}"));
            }
        }
    }
    if explicit.is_empty() {
        return Err("startup requires at least one authored module".into());
    }
    let roots: Vec<String> = selection
        .system_modules
        .0
        .iter()
        .chain(&selection.user_modules.0)
        .map(|id| id.identity_text())
        .collect::<Result<Vec<_>, _>>()?;
    let snapshot = registry.expand_skills(&roots).map_err(|e| e.to_string())?;
    let mut system = Vec::new();
    let mut user = Vec::new();
    let mut provenance = Vec::new();
    for source in snapshot {
        let kind = source.name.as_str().module_identity()?.module_kind;
        let Some(placement) = kind.startup_placement() else {
            continue;
        };
        let module = registry.describe(&source).map_err(|e| e.to_string())?;
        let output = match placement {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let ordinal = output.len() as i64;
        let rendered = crate::context_render::render_module(&selection.target, &source.body)?;
        let rendered_sha256 = RenderedSha256(sha256(rendered.as_bytes()));
        output.push((source.name, rendered));
        provenance.push(ContextProvenance {
            module_identity: module.module_identity,
            repository_name: module.repository_name,
            source_revision: module.source_revision,
            source_relative_path: module.source_relative_path,
            source_sha256: module.source_sha256,
            body_sha256: module.body_sha256,
            rendered_sha256,
            startup_placement: placement,
            integer: ordinal,
        });
    }
    if !system.iter().any(|(id, _)| id.starts_with("spirit:"))
        || !system.iter().any(|(id, _)| id.starts_with("intent:"))
    {
        return Err("startup requires explicit Spirit and seat-intent SYSTEM context".into());
    }
    let system_text = render(&system);
    let user_text = render(&user);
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

fn records(root: &Path, flows: &[FlowId]) -> Result<String, String> {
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

fn render(modules: &[(String, String)]) -> String {
    if modules.is_empty() {
        return String::new();
    }
    let mut text = format!(
        "These are your skills, given here; do not reload them.\n\nModule IDs: {}\n",
        modules
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (id, body) in modules {
        text.push_str(&format!(
            "\n<!-- module: {id} -->\n{body}\n<!-- end-module: {id} -->\n"
        ));
    }
    text
}
trait PlacesStartupModule {
    fn startup_placement(&self) -> Option<StartupPlacement>;
}

impl PlacesStartupModule for ModuleKind {
    fn startup_placement(&self) -> Option<StartupPlacement> {
        match self {
            Self::Spirit | Self::Intent => Some(StartupPlacement::System),
            Self::Rationale => None,
            _ => Some(StartupPlacement::User),
        }
    }
}
fn flow_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
fn word(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
