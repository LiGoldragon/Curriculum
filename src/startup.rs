//! A startup: the modules asked for and all they depend on, each in the place
//! of its kind, and the records of the flows to be remembered. Nobody is asked
//! who he is: the caller's name goes back as he gave it.

use crate::{
    kinds::Selector,
    registry::{Entry, Registry, refused, sha256},
};
use signal_curriculum_nexus::{
    CompositionOrdinal, Flow_Data, FlowId, IntegrityFailure, MatchedStartupComposition,
    MatchedStartupSelection, ModuleReference, NativePart, NativePartSha256, NativePartText,
    PlacementOrdinal, RecordFailure, RecordFault, RecordsPayloadSha256, RecordsText, Refusal,
    RequestFault, SelectorMapping, SelectorOrdinal, StartupComposition, StartupPlacement,
    StartupSelection, SystemParts, SystemPayloadSha256, SystemText, UserParts, UserPayloadSha256,
    UserText,
    markdown::{SEGMENT_SEPARATOR, prelude},
};
use std::{fs, io, path::Path};

/// The startup of a selection, each place as one text.
pub fn compose(
    registry: &Registry,
    records_root: &Path,
    selection: &StartupSelection,
) -> Result<StartupComposition, Refusal> {
    let selected = [
        (&selection.system_modules.0, StartupPlacement::System),
        (&selection.user_modules.0, StartupPlacement::User),
    ]
    .into_iter()
    .flat_map(|(references, placement)| {
        references
            .iter()
            .map(move |reference| registry.placed(reference, &placement))
    })
    .collect::<Result<Vec<_>, _>>()?;
    let Places { system, user } = registry.places(&selected)?;
    let records = records(records_root, &selection.flow_id_vector)?;
    let (system_text, user_text) = (whole(&system), whole(&user));
    let mut parts = [system, user].concat();
    parts.sort_by_key(|part| part.composition_ordinal.0);
    Ok(StartupComposition {
        system_payload_sha256: SystemPayloadSha256(sha256(&system_text)),
        user_payload_sha256: UserPayloadSha256(sha256(&user_text)),
        records_payload_sha256: RecordsPayloadSha256(sha256(&records)),
        system_text: SystemText(system_text),
        user_text: UserText(user_text),
        records_text: RecordsText(records),
        context_provenance_vector: parts
            .into_iter()
            .map(|part| part.context_provenance)
            .collect(),
    })
}

/// The startup of a selection, each module a part of its own, and which part
/// each selector gave.
pub fn compose_matched(
    registry: &Registry,
    records_root: &Path,
    selection: &MatchedStartupSelection,
) -> Result<MatchedStartupComposition, Refusal> {
    let selected = selection
        .declared_selector_vector
        .iter()
        .map(|declared| {
            let selector = &declared.module_selector;
            let reference = registry.kinds.reference(&selector.0).ok_or_else(|| {
                Refusal::RequestFault(RequestFault::InvalidSelector(selector.clone()))
            })?;
            registry.placed(&reference, &declared.startup_placement)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Places { system, user } = registry.places(&selected)?;
    let selector_mapping_vector = selected
        .iter()
        .zip(&selection.declared_selector_vector)
        .enumerate()
        .map(|(ordinal, (entry, declared))| {
            let parts = match entry.placement {
                StartupPlacement::System => &system,
                StartupPlacement::User => &user,
            };
            let place = parts
                .iter()
                .position(|part| {
                    part.context_provenance.module_identity == entry.module.module_identity
                })
                .ok_or_else(|| {
                    Refusal::IntegrityFailure(IntegrityFailure::SelectorOmitted(
                        declared.module_selector.clone(),
                    ))
                })?;
            Ok(SelectorMapping {
                selector_ordinal: SelectorOrdinal(ordinal as i64),
                startup_placement: entry.placement.clone(),
                placement_ordinal: PlacementOrdinal(place as i64),
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    let records = records(records_root, &selection.flow_id_vector)?;
    Ok(MatchedStartupComposition {
        matched_startup_selection: selection.clone(),
        selector_mapping_vector,
        records_payload_sha256: RecordsPayloadSha256(sha256(&records)),
        records_text: RecordsText(records),
        system_payload_sha256: SystemPayloadSha256(sha256(&whole(&system))),
        user_payload_sha256: UserPayloadSha256(sha256(&whole(&user))),
        system_parts: SystemParts(system),
        user_parts: UserParts(user),
    })
}

/// The modules of a startup, in its two places.
struct Places {
    system: Vec<NativePart>,
    user: Vec<NativePart>,
}

impl Registry {
    /// The module a reference selects, when its kind goes where it is asked for.
    fn placed(
        &self,
        reference: &ModuleReference,
        placement: &StartupPlacement,
    ) -> Result<&Entry, Refusal> {
        let entry = self.resolve(reference)?;
        if entry.placement != *placement {
            return Err(Refusal::RequestFault(RequestFault::WrongPlacement(
                reference.selector(),
            )));
        }
        Ok(entry)
    }

    /// The selected modules and all they depend on.
    fn places(&self, selected: &[&Entry]) -> Result<Places, Refusal> {
        let entries = self.expanded(selected.iter().copied()).map_err(refused)?;
        let place = |placement: StartupPlacement| {
            let (ordinals, entries): (Vec<_>, Vec<_>) = entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.placement == placement)
                .unzip();
            texts(&entries)
                .into_iter()
                .zip(entries)
                .zip(ordinals)
                .enumerate()
                .map(|(place, ((text, entry), ordinal))| NativePart {
                    native_part_sha256: NativePartSha256(sha256(&text)),
                    native_part_text: NativePartText(text),
                    composition_ordinal: CompositionOrdinal(ordinal as i64),
                    context_provenance: entry.placed(placement.clone(), place),
                })
                .collect::<Vec<_>>()
        };
        let places = Places {
            system: place(StartupPlacement::System),
            user: place(StartupPlacement::User),
        };
        if places.system.is_empty() {
            return Err(Refusal::RequestFault(RequestFault::NoSystemModule));
        }
        Ok(places)
    }
}

/// The text of each of these modules in a prompt. Put together they are the
/// prompt; the first begins with the prelude, which names them all.
pub(crate) fn texts(entries: &[&Entry]) -> Vec<String> {
    let names: Vec<_> = entries.iter().map(|entry| entry.name()).collect();
    let mut opening = prelude(&names);
    entries
        .iter()
        .map(|entry| std::mem::take(&mut opening) + SEGMENT_SEPARATOR + &entry.segment)
        .collect()
}

fn whole(parts: &[NativePart]) -> String {
    parts
        .iter()
        .map(|part| part.native_part_text.0.as_str())
        .collect()
}

/// The records of these flows, in this order: of each, the Markdown files of
/// its `words` and then of its `notion`, by name, without the archived ones. A
/// flow without them has none.
fn records(root: &Path, flows: &[FlowId]) -> Result<String, Refusal> {
    if !flows.is_empty() && !root.is_dir() {
        return Err(Refusal::RecordFailure(RecordFailure::RootUnavailable));
    }
    let mut records = String::new();
    for flow in flows {
        let fault = |record_fault| {
            Refusal::RecordFailure(RecordFailure::Flow(Flow_Data {
                flow_id: flow.clone(),
                record_fault,
            }))
        };
        let named = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if flow.0.is_empty() || !flow.0.bytes().all(named) {
            return Err(fault(RecordFault::InvalidFlowId));
        }
        for topic in ["words", "notion"] {
            let files = match fs::read_dir(root.join(&flow.0).join(topic)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                files => files.and_then(Iterator::collect::<Result<Vec<_>, _>>),
            };
            let mut files: Vec<_> = files
                .map_err(|_| fault(RecordFault::TopicUnreadable))?
                .into_iter()
                .map(|file| file.path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
                .filter(|path| {
                    path.file_name()
                        .is_some_and(|name| !name.to_string_lossy().starts_with("archive-"))
                })
                .collect();
            files.sort();
            for file in files {
                records +=
                    &fs::read_to_string(&file).map_err(|_| fault(RecordFault::FileUnreadable))?;
                if !records.ends_with('\n') {
                    records.push('\n');
                }
            }
        }
    }
    Ok(records)
}
