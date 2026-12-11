//! In-memory startup composition from the server's three authored repositories.
//! Callers supply module IDs and a faculty name, never paths or text.
use crate::{
    context_render::{ModuleContext, RenderedModule},
    faculty::NamesFaculty,
    registry::{ReferenceText, SkillRegistry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    Flow_Data, FlowId, ModuleKind, ModuleSelector, RecordFailure, RecordFault,
    RecordsPayloadSha256, RecordsText, Refusal, RegistryFailure, RequestFault, Setting,
    StartupComposition, StartupPlacement, StartupSelection, SystemPayloadSha256, SystemText,
    UserPayloadSha256, UserText,
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// The directory the records of remembered flows are read from, as the environment names it.
pub(crate) fn records_directory() -> Result<PathBuf, RegistryFailure> {
    std::env::var_os("CURRICULUM_RECORDS_DIR")
        .map(PathBuf::from)
        .ok_or(RegistryFailure::Unset(Setting::RecordsDirectory))
}

pub fn compose(
    registry: &SkillRegistry,
    records_root: &Path,
    selection: &StartupSelection,
) -> Result<StartupComposition, Refusal> {
    let invalid_request = Refusal::InvalidRequest;
    if !selection.caller_faculty.is_valid_name() {
        return Err(invalid_request(RequestFault::InvalidCallerFaculty));
    }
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
            if module_placement(&reference.module_kind).as_ref() != Some(&placement) {
                return Err(invalid_request(RequestFault::WrongPlacement(
                    ModuleSelector(spelling),
                )));
            }
            roots.push(reference);
        }
    }
    if roots.is_empty() {
        return Err(invalid_request(RequestFault::NothingSelected));
    }
    let held = roots
        .iter()
        .map(|reference| registry.resolve_held(reference))
        .collect::<Result<Vec<_>, _>>()?;
    let snapshot = registry
        .expand_bindings(held)
        .map_err(Refusal::SourceIntegrity)?;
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
            .map_err(Refusal::SourceIntegrity)?;
        spirit |= module.module_identity.module_kind == ModuleKind::Spirit;
        intent |= module.module_identity.module_kind == ModuleKind::Intent;
        let output = match placement {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let rendered = RenderedModule::from_entry(&selection.target, &source)
            .map_err(Refusal::SourceIntegrity)?;
        let ordinal = output.len();
        let rendering = output
            .push(&source.name, &module, &rendered)
            .map_err(Refusal::SourceIntegrity)?;
        provenance.push(rendered.provenance(module, placement, ordinal, rendering));
    }
    if !spirit || !intent {
        return Err(invalid_request(RequestFault::NoSpiritOrIntent));
    }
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
        if std::fs::symlink_metadata(&flow_root)
            .map(|metadata| !metadata.is_dir() || metadata.file_type().is_symlink())
            .unwrap_or(true)
        {
            return Err(fault(RecordFault::NoFlowDirectory));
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

#[cfg(test)]
mod tests {
    use super::records_directory;
    use signal_curriculum_nexus::{RegistryFailure, Setting};
    use std::process::{Command, Stdio};

    const SET: &str = "CURRICULUM_RECORDS_DIR";
    const CASE: &str = "CURRICULUM_RECORDS_CASE";

    /// The environment of one process cannot be changed by safe code, so each case
    /// runs this test binary again on the probe alone, in the environment it names.
    #[test]
    fn the_records_directory_is_the_environments_or_unset() {
        for (case, directory) in [("unset", None), ("set", Some("/records"))] {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args([
                    "--exact",
                    "startup::tests::records_directory_probe",
                    "--nocapture",
                ])
                .stdout(Stdio::null())
                .env_clear()
                .env(CASE, case);
            if let Some(directory) = directory {
                command.env(SET, directory);
            }
            assert!(command.status().unwrap().success(), "{case}");
        }
    }

    /// The child of the test above; alone it checks nothing.
    #[test]
    fn records_directory_probe() {
        match std::env::var(CASE).as_deref() {
            Ok("unset") => assert_eq!(
                records_directory(),
                Err(RegistryFailure::Unset(Setting::RecordsDirectory))
            ),
            Ok("set") => assert_eq!(records_directory(), Ok("/records".into())),
            _ => {}
        }
    }
}
