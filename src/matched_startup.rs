//! Resolve the caller's original selectors, then publish each whole native part
//! and the evidence of the exact walk that rendered it.

use crate::{
    context_render::{ModuleContext, RenderedModule},
    faculty::NamesFaculty,
    registry::{ModuleReferenceConversion, SkillRegistry},
    startup,
    startup_metadata::sha256,
};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    CompositionOrdinal, ContextProvenance, IntegrityFailure, MatchedStartupComposition,
    MatchedStartupSelection, ModuleIdentity, ModuleKind, ModuleSelector, NativePart,
    NativePartSha256, NativePartText, PlacementOrdinal, RecordsPayloadSha256, RecordsText,
    RequestFault, SelectorMapping, SelectorOrdinal, SelectorRefusal, SelectorResolution,
    SelectorStanding, StartupPlacement, StartupRefusal, SystemParts, SystemPayloadSha256,
    UserParts, UserPayloadSha256,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

fn ordinal(index: usize) -> Result<i64, StartupRefusal> {
    i64::try_from(index)
        .map_err(|_| StartupRefusal::SourceIntegrity(IntegrityFailure::TooManyModules))
}

#[derive(Default)]
struct Placement {
    context: ModuleContext,
    evidence: Vec<(CompositionOrdinal, ContextProvenance)>,
}

impl Placement {
    fn parts(self) -> (Vec<NativePart>, String) {
        let mut whole = Sha256::new();
        let parts = self
            .context
            .startup_parts()
            .into_iter()
            .zip(self.evidence)
            .map(|(text, (composition_ordinal, context_provenance))| {
                whole.update(text.as_bytes());
                NativePart {
                    native_part_sha256: NativePartSha256(sha256(text.as_bytes())),
                    native_part_text: NativePartText(text),
                    composition_ordinal,
                    context_provenance,
                }
            })
            .collect();
        (parts, format!("{:x}", whole.finalize()))
    }
}

pub fn compose(
    registry: &SkillRegistry,
    records_root: &Path,
    selection: MatchedStartupSelection,
) -> Result<MatchedStartupComposition, StartupRefusal> {
    if !selection.caller_faculty.is_valid_name() {
        return Err(StartupRefusal::InvalidSelection(
            RequestFault::InvalidCallerFaculty,
        ));
    }
    if selection.declared_selector_vector.is_empty() {
        return Err(StartupRefusal::InvalidSelection(
            RequestFault::NothingSelected,
        ));
    }

    let mut seen = HashSet::new();
    let explicit = selection
        .declared_selector_vector
        .iter()
        .map(|declared| {
            let selector = &declared.module_selector;
            let parsed = selector
                .0
                .as_str()
                .module_reference()
                .map_err(StartupRefusal::InvalidSelection)?;
            if !seen.insert(&selector.0) {
                return Err(StartupRefusal::InvalidSelection(RequestFault::Duplicate(
                    selector.clone(),
                )));
            }
            if startup::module_placement(&parsed.module_kind).as_ref()
                != Some(&declared.startup_placement)
            {
                return Err(StartupRefusal::InvalidSelection(
                    RequestFault::WrongPlacement(selector.clone()),
                ));
            }
            registry
                .resolve_reference(&parsed)
                .ok_or_else(|| StartupRefusal::Unheld(selector.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let sources = registry
        .expand_bindings(explicit.iter().copied())
        .map_err(StartupRefusal::SourceIntegrity)?;
    let mut system = Placement::default();
    let mut user = Placement::default();
    let mut actual = HashMap::new();
    let mut has_spirit = false;
    let mut has_intent = false;
    let mut composed = 0;
    for source in sources {
        let Some(place) = startup::module_placement(&source.identity.module_kind) else {
            continue;
        };
        let index = composed;
        composed += 1;
        let rendered = RenderedModule::from_entry(&selection.target, &source)
            .map_err(StartupRefusal::SourceIntegrity)?;
        let name = source.name.clone();
        let module = registry
            .describe(&source)
            .map_err(StartupRefusal::SourceIntegrity)?;
        let kind = &module.module_identity.module_kind;
        has_spirit |= *kind == ModuleKind::Spirit;
        has_intent |= *kind == ModuleKind::Intent;
        let output = match place {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let part_ordinal = output.context.len();
        let rendering = output
            .context
            .push(&name, &module, &rendered)
            .map_err(StartupRefusal::SourceIntegrity)?;
        output.evidence.push((
            CompositionOrdinal(ordinal(index)?),
            rendered.provenance(module, place.clone(), part_ordinal, rendering),
        ));
        actual.insert(name, (place, PlacementOrdinal(part_ordinal)));
    }
    if !has_spirit || !has_intent {
        return Err(StartupRefusal::InvalidSelection(
            RequestFault::NoSpiritOrIntent,
        ));
    }
    let selector_mapping_vector = explicit
        .iter()
        .zip(&selection.declared_selector_vector)
        .enumerate()
        .map(|(index, (source, declared))| {
            let (startup_placement, placement_ordinal) =
                actual.get(&source.name).ok_or_else(|| {
                    StartupRefusal::SourceIntegrity(IntegrityFailure::SelectorOmitted(
                        declared.module_selector.clone(),
                    ))
                })?;
            Ok(SelectorMapping {
                selector_ordinal: SelectorOrdinal(ordinal(index)?),
                startup_placement: startup_placement.clone(),
                placement_ordinal: *placement_ordinal,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let records_text = startup::records(records_root, &selection.flow_id_vector)
        .map_err(StartupRefusal::RecordMissing)?;
    let (system, system_sha) = system.parts();
    let (user, user_sha) = user.parts();
    Ok(MatchedStartupComposition {
        matched_startup_selection: selection,
        system_parts: SystemParts(system),
        user_parts: UserParts(user),
        selector_mapping_vector,
        records_payload_sha256: RecordsPayloadSha256(sha256(records_text.as_bytes())),
        records_text: RecordsText(records_text),
        system_payload_sha256: SystemPayloadSha256(system_sha),
        user_payload_sha256: UserPayloadSha256(user_sha),
    })
}

pub(crate) fn selector(
    registry: &SkillRegistry,
    module_selector: ModuleSelector,
) -> SelectorResolution {
    let selector_standing = match module_selector.0.as_str().module_reference() {
        Err(_) => SelectorStanding::InvalidSelector,
        Ok(reference) => match registry.resolve_reference(&reference) {
            None => SelectorStanding::Unheld,
            Some(root) => match check_closure(registry, root) {
                Ok(identity) => SelectorStanding::Held(identity),
                Err(failure) => {
                    SelectorStanding::Refused(SelectorRefusal::SourceIntegrity(failure))
                }
            },
        },
    };
    SelectorResolution {
        module_selector,
        selector_standing,
    }
}

fn check_closure(
    registry: &SkillRegistry,
    root: &crate::registry::SkillEntry,
) -> Result<ModuleIdentity, IntegrityFailure> {
    let root_identity = registry.describe(root)?.module_identity;
    for dependency in registry.expand_bindings([root])? {
        if dependency.name != root.name {
            registry.describe(&dependency)?;
        }
    }
    Ok(root_identity)
}

#[cfg(all(test, feature = "datom"))]
mod tests {
    use super::*;
    use crate::registry::ModuleIdentityConversion;
    use signal_curriculum_nexus::{
        CallerFaculty, DeclaredSelector, FacultyDomain, FacultyRole, Flow_Data, FlowId,
        HeldModule_Data, ModuleFault, RecordFailure, RecordFault, StartupSelection, SystemModules,
        Target, UserModules,
    };
    use std::fs;

    const SELECTORS: [(&str, StartupPlacement); 4] = [
        ("spirit:core:0", StartupPlacement::System),
        ("intent:seat:0", StartupPlacement::System),
        ("vision:notes:2.3", StartupPlacement::User),
        ("vision:notes:2.3.4", StartupPlacement::User),
    ];

    fn fixture() -> (tempfile::TempDir, SkillRegistry) {
        let tmp = tempfile::tempdir().unwrap();
        let roots = ["psyche", "mind", "field"].map(|name| tmp.path().join(name));
        for root in &roots {
            fs::create_dir(root).unwrap();
            fs::write(root.join("modules.datom"), "[]").unwrap();
        }
        fs::write(
            roots[0].join("modules.datom"),
            "[ { { Spirit core Single.0 } spirit/core/0.md } \
               { { Intent seat Single.0 } intent/seat/0.md } \
               { { Vision notes Number.{ 2 3 4 } } vision/notes/2.3.4.md } ]",
        )
        .unwrap();
        for (path, content) in [
            (
                "spirit/core/0.md",
                "---\ndependencies: [vision:notes:2.3]\n---\n## Not a description\né",
            ),
            ("intent/seat/0.md", "Do the work.\n"),
            (
                "vision/notes/2.3.4.md",
                "---\ndescription: |-\n  two\n  lines\n---\n# A body heading\n\x60\x60\x60\n# { Vision example 0 }\n\x60\x60\x60",
            ),
            ("../alpha/words/memory.md", "first"),
            ("../alpha/vision/legacy.md", "excluded vision\n"),
            ("../alpha/words/archive-old.md", "excluded archive\n"),
            ("../alpha/notion/memory.md", "first notion\n"),
            ("../beta/notion/memory.md", "second\n"),
        ] {
            let path = roots[0].join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let registry = SkillRegistry::from_context_repositories(
            &roots,
            &["a".repeat(40), "b".repeat(40), "c".repeat(40)],
        )
        .unwrap();
        (tmp, registry)
    }

    fn request() -> MatchedStartupSelection {
        MatchedStartupSelection {
            caller_faculty: CallerFaculty {
                faculty_role: FacultyRole("Code".into()),
                faculty_domain: FacultyDomain("Testing".into()),
            },
            target: Target::Codex,
            declared_selector_vector: SELECTORS
                .into_iter()
                .map(|(selector, startup_placement)| DeclaredSelector {
                    module_selector: ModuleSelector(selector.into()),
                    startup_placement,
                })
                .collect(),
            flow_id_vector: vec![FlowId("beta".into()), FlowId("alpha".into())],
        }
    }

    #[test]
    fn parts_recover_legacy_bytes_and_global_provenance_without_splitting_headings() {
        let (tmp, registry) = fixture();
        let selection = request();
        let legacy = startup::compose(
            &registry,
            tmp.path(),
            &StartupSelection {
                caller_faculty: selection.caller_faculty.clone(),
                target: selection.target.clone(),
                system_modules: SystemModules(
                    SELECTORS[..2]
                        .iter()
                        .map(|(text, _)| text.module_reference().unwrap())
                        .collect(),
                ),
                user_modules: UserModules(
                    SELECTORS[2..]
                        .iter()
                        .map(|(text, _)| text.module_reference().unwrap())
                        .collect(),
                ),
                flow_id_vector: selection.flow_id_vector.clone(),
            },
        )
        .unwrap();
        let matched = compose(&registry, tmp.path(), selection.clone()).unwrap();
        assert_eq!(matched.matched_startup_selection, selection);
        let system = &matched.system_parts.0;
        let user = &matched.user_parts.0;
        assert_eq!((system.len(), user.len()), (2, 1));
        assert!(
            system[0]
                .native_part_text
                .0
                .ends_with("# { Spirit core 0.0.0 }\n\n### Not a description\né")
        );
        assert_eq!(
            system[1].native_part_text.0,
            "\n\n# { Intent seat 0.0.0 }\n\nDo the work.\n"
        );
        assert!(
            user[0]
                .native_part_text
                .0
                .contains("# { Vision notes 2.3.4 }\n\n## two lines\n\n### A body heading\n```\n# { Vision example 0 }\n```")
        );
        assert!(user[0].native_part_text.0.ends_with('`'));
        let render = |parts: &[NativePart]| {
            parts
                .iter()
                .map(|part| part.native_part_text.0.as_str())
                .collect::<String>()
        };
        assert_eq!(render(system), legacy.system_text.0);
        assert_eq!(render(user), legacy.user_text.0);
        assert_eq!(matched.system_payload_sha256, legacy.system_payload_sha256);
        assert_eq!(matched.user_payload_sha256, legacy.user_payload_sha256);
        assert_eq!(
            matched.records_payload_sha256,
            legacy.records_payload_sha256
        );
        assert_eq!(matched.records_text, legacy.records_text);
        assert_eq!(matched.records_text.0, "second\nfirst\nfirst notion\n");
        let mut parts = system.iter().chain(user).collect::<Vec<_>>();
        parts.sort_by_key(|part| part.composition_ordinal);
        assert_eq!(
            parts[0].context_provenance.startup_placement,
            StartupPlacement::User
        );
        for (index, (part, old)) in parts
            .iter()
            .zip(&legacy.context_provenance_vector)
            .enumerate()
        {
            assert_eq!(part.composition_ordinal, CompositionOrdinal(index as i64));
            assert_eq!(&part.context_provenance, old);
            assert_eq!(
                part.native_part_sha256.0,
                sha256(part.native_part_text.0.as_bytes())
            );
        }
        assert_eq!(
            matched.selector_mapping_vector,
            SELECTORS
                .into_iter()
                .enumerate()
                .map(|(index, (_, place))| SelectorMapping {
                    selector_ordinal: SelectorOrdinal(index as i64),
                    startup_placement: place,
                    placement_ordinal: PlacementOrdinal(if index == 1 { 1 } else { 0 }),
                })
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn wrong_placement_and_exact_duplicates_refuse_but_aliases_can_share_a_row() {
        let (tmp, registry) = fixture();
        let mut selection = request();
        selection.declared_selector_vector[2].startup_placement = StartupPlacement::System;
        assert_eq!(
            compose(&registry, tmp.path(), selection),
            Err(StartupRefusal::InvalidSelection(
                RequestFault::WrongPlacement(ModuleSelector("vision:notes:2.3".into()))
            ))
        );
        let mut selection = request();
        selection.declared_selector_vector[3] = selection.declared_selector_vector[2].clone();
        assert_eq!(
            compose(&registry, tmp.path(), selection),
            Err(StartupRefusal::InvalidSelection(RequestFault::Duplicate(
                ModuleSelector("vision:notes:2.3".into())
            )))
        );
    }

    #[test]
    fn records_follow_the_exact_scope_and_missing_records_are_typed() {
        let (tmp, registry) = fixture();
        let mut selection = request();
        selection.flow_id_vector.clear();
        let no_records = compose(&registry, tmp.path(), selection.clone()).unwrap();
        assert!(no_records.records_text.0.is_empty());
        assert_eq!(no_records.records_payload_sha256.0, sha256(b""));
        selection.flow_id_vector.push(FlowId("absent".into()));
        assert_eq!(
            compose(&registry, tmp.path(), selection),
            Err(StartupRefusal::RecordMissing(RecordFailure::Flow(
                Flow_Data {
                    flow_id: FlowId("absent".into()),
                    record_fault: RecordFault::NoFlowDirectory,
                }
            )))
        );
    }

    #[test]
    fn a_selection_that_cannot_be_composed_is_refused_by_its_fault() {
        let (tmp, registry) = fixture();
        let refused = |selection| compose(&registry, tmp.path(), selection);
        let mut selection = request();
        selection.caller_faculty.faculty_role = FacultyRole("design".into());
        assert_eq!(
            refused(selection),
            Err(StartupRefusal::InvalidSelection(
                RequestFault::InvalidCallerFaculty
            ))
        );
        let mut selection = request();
        selection.declared_selector_vector.clear();
        assert_eq!(
            refused(selection),
            Err(StartupRefusal::InvalidSelection(
                RequestFault::NothingSelected
            ))
        );
        let mut selection = request();
        selection.declared_selector_vector[2].module_selector =
            ModuleSelector("vision:notes:2-3".into());
        assert_eq!(
            refused(selection),
            Err(StartupRefusal::InvalidSelection(
                RequestFault::InvalidSelector(ModuleSelector("vision:notes:2-3".into()))
            ))
        );
        let mut selection = request();
        selection.declared_selector_vector[2].module_selector =
            ModuleSelector("vision:absent:2".into());
        assert_eq!(
            refused(selection),
            Err(StartupRefusal::Unheld(ModuleSelector(
                "vision:absent:2".into()
            )))
        );
        let mut selection = request();
        selection.declared_selector_vector = selection.declared_selector_vector.split_off(2);
        assert_eq!(
            refused(selection),
            Err(StartupRefusal::InvalidSelection(
                RequestFault::NoSpiritOrIntent
            ))
        );
    }

    #[test]
    fn selector_echo_distinguishes_absence_syntax_and_closure_integrity() {
        let (tmp, registry) = fixture();
        for (text, standing) in [
            ("vision:notes:2-3", SelectorStanding::InvalidSelector),
            ("vision:missing:2", SelectorStanding::Unheld),
        ] {
            let opaque = ModuleSelector(text.into());
            assert_eq!(
                selector(&registry, opaque.clone()),
                SelectorResolution {
                    module_selector: opaque,
                    selector_standing: standing
                }
            );
        }
        let opaque = ModuleSelector("spirit:core:0".into());
        let held = selector(&registry, opaque.clone());
        assert_eq!(held.module_selector, opaque);
        assert!(matches!(held.selector_standing, SelectorStanding::Held(_)));
        fs::write(
            tmp.path().join("psyche/vision/notes/2.3.4.md"),
            "changed since admission",
        )
        .unwrap();
        let refused = selector(&registry, opaque.clone());
        assert_eq!(refused.module_selector, opaque);
        assert_eq!(
            refused.selector_standing,
            SelectorStanding::Refused(SelectorRefusal::SourceIntegrity(
                IntegrityFailure::HeldModule(HeldModule_Data {
                    module_identity: "vision:notes:2.3.4".module_identity().unwrap(),
                    module_fault: ModuleFault::SourceChanged,
                })
            ))
        );
    }
}
