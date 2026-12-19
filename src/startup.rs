//! In-memory startup composition from the server's three authored repositories.
//! Callers supply module IDs and a faculty name, never paths or text.
use crate::{
    context_render::{ModuleContext, RenderedModule},
    faculty::NamesFaculty,
    registry::{ReferenceText, SkillRegistry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextProvenance, Flow_Data, FlowId, ModuleSelector, RecordFailure, RecordFault,
    RecordsPayloadSha256, RecordsText, Refusal, RequestFault, StartupComposition, StartupPlacement,
    StartupSelection, SystemPayloadSha256, SystemText, UserPayloadSha256, UserText,
};
use std::{collections::BTreeSet, path::Path};

pub fn compose(
    registry: &SkillRegistry,
    records_root: &Path,
    selection: &StartupSelection,
) -> Result<StartupComposition, Refusal> {
    let invalid_request = Refusal::InvalidRequest;
    if !selection.caller_faculty.is_valid_name() {
        return Err(invalid_request(RequestFault::InvalidCallerFaculty));
    }
    let scope = registry.startup_scope(selection.edition_option.as_ref())?;
    let mut explicit = BTreeSet::new();
    let mut roots = Vec::new();
    for (references, placement) in [
        (&selection.system_modules.0, StartupPlacement::System),
        (&selection.user_modules.0, StartupPlacement::User),
    ] {
        for reference in references {
            let spelling = reference.reference_text().map_err(invalid_request)?;
            if !explicit.insert(spelling.clone()) {
                return Err(invalid_request(RequestFault::Duplicate(ModuleSelector(
                    spelling,
                ))));
            }
            let source = registry.resolve_held_in(scope, reference)?;
            if source.placement != placement {
                return Err(invalid_request(RequestFault::WrongPlacement(
                    ModuleSelector(spelling),
                )));
            }
            roots.push(source);
        }
    }
    if roots.is_empty() {
        return Err(invalid_request(RequestFault::NothingSelected));
    }
    let snapshot = registry
        .expand_in(scope, roots)
        .map_err(Refusal::SourceIntegrity)?;
    let mut system = ModuleContext::default();
    let mut user = ModuleContext::default();
    let mut provenance = Vec::new();
    for source in snapshot {
        let placement = source.placement.clone();
        let module = registry
            .describe(&source)
            .map_err(Refusal::SourceIntegrity)?;
        let output = match placement {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let rendered = RenderedModule::from_entry(&selection.target, &source, &module)
            .map_err(Refusal::SourceIntegrity)?;
        let ordinal = output.len();
        let rendering = output
            .push(&source.name, &module, &rendered)
            .map_err(Refusal::SourceIntegrity)?;
        provenance.push(rendered.provenance(module, placement, ordinal, rendering));
    }
    require_system_module(&provenance)?;
    let system_text = system.startup_text();
    let user_text = user.startup_text();
    let records_text =
        records(records_root, &selection.flow_id_vector).map_err(Refusal::RecordMissing)?;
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

pub(crate) fn require_system_module<'a>(
    provenance: impl IntoIterator<Item = &'a ContextProvenance>,
) -> Result<(), Refusal> {
    if provenance
        .into_iter()
        .any(|module| module.startup_placement == StartupPlacement::System)
    {
        Ok(())
    } else {
        Err(Refusal::InvalidRequest(RequestFault::NoSystemModule))
    }
}

pub(crate) fn records(root: &Path, flows: &[FlowId]) -> Result<String, RecordFailure> {
    let root = std::fs::canonicalize(root).map_err(|_| RecordFailure::RootUnavailable)?;
    let mut output = String::new();
    for remembered in flows {
        let fault = |record_fault| {
            RecordFailure::Flow(Flow_Data {
                flow_id: remembered.clone(),
                record_fault,
            })
        };
        let flow = remembered.0.as_str();
        if !flow_id(flow) {
            return Err(fault(RecordFault::InvalidFlowId));
        }
        let flow_root = root.join(flow);
        // A flow that never wrote has no folder: it has no records, as a
        // missing words/ or notion/ folder has none.
        match std::fs::symlink_metadata(&flow_root) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            _ => return Err(fault(RecordFault::NoFlowDirectory)),
        }
        let flow_root =
            std::fs::canonicalize(&flow_root).map_err(|_| fault(RecordFault::NoFlowDirectory))?;
        if !flow_root.starts_with(&root) {
            return Err(fault(RecordFault::OutsideRoot));
        }
        let mut paths = Vec::new();
        for topic in ["words", "notion"] {
            let directory = flow_root.join(topic);
            match std::fs::symlink_metadata(&directory) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(fault(RecordFault::TopicUnreadable)),
                Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
                    return Err(fault(RecordFault::TopicNotDirectory));
                }
                Ok(_) => {}
            }
            let mut topic_paths = std::fs::read_dir(&directory)
                .map_err(|_| fault(RecordFault::TopicUnreadable))?
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| fault(RecordFault::TopicUnreadable))?;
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
                std::fs::symlink_metadata(&path).map_err(|_| fault(RecordFault::FileUnreadable))?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(fault(RecordFault::FileNotRegular));
            }
            let bytes = std::fs::read(&path).map_err(|_| fault(RecordFault::FileUnreadable))?;
            if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
                return Err(fault(RecordFault::FileChanged));
            }
            let text = String::from_utf8(bytes).map_err(|_| fault(RecordFault::FileNotText))?;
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

fn flow_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
