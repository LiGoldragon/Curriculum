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
    MatchedStartupSelection, NativePart, NativePartSha256, NativePartText, PlacementOrdinal,
    RecordsPayloadSha256, RecordsText, Refusal, RequestFault, SelectorMapping, SelectorOrdinal,
    StartupPlacement, SystemParts, SystemPayloadSha256, UserParts, UserPayloadSha256,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

fn ordinal(index: usize) -> Result<i64, Refusal> {
    i64::try_from(index).map_err(|_| Refusal::SourceIntegrity(IntegrityFailure::TooManyModules))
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
) -> Result<MatchedStartupComposition, Refusal> {
    if !selection.caller_faculty.is_valid_name() {
        return Err(Refusal::InvalidRequest(RequestFault::InvalidCallerFaculty));
    }
    if selection.declared_selector_vector.is_empty() {
        return Err(Refusal::InvalidRequest(RequestFault::NothingSelected));
    }
    let scope = registry.startup_scope(selection.edition_option.as_ref())?;

    let mut seen = HashSet::new();
    let explicit = selection
        .declared_selector_vector
        .iter()
        .map(|declared| {
            let selector = &declared.module_selector;
            let parsed = selector
                .0
                .as_str()
                .module_reference(&registry.kinds)
                .map_err(Refusal::InvalidRequest)?;
            if !seen.insert(&selector.0) {
                return Err(Refusal::InvalidRequest(RequestFault::Duplicate(
                    selector.clone(),
                )));
            }
            let source = registry.resolve_held_in(scope, &parsed)?;
            if source.placement != declared.startup_placement {
                return Err(Refusal::InvalidRequest(RequestFault::WrongPlacement(
                    selector.clone(),
                )));
            }
            Ok(source)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let sources = registry
        .expand_in(scope, explicit.iter().copied())
        .map_err(Refusal::SourceIntegrity)?;
    let mut system = Placement::default();
    let mut user = Placement::default();
    let mut actual = HashMap::new();
    for (index, source) in sources.into_iter().enumerate() {
        let place = source.placement.clone();
        let name = source.name.clone();
        let module = registry
            .describe(&source)
            .map_err(Refusal::SourceIntegrity)?;
        let rendered = RenderedModule::from_entry(&selection.target, &source, &module)
            .map_err(Refusal::SourceIntegrity)?;
        let output = match place {
            StartupPlacement::System => &mut system,
            StartupPlacement::User => &mut user,
        };
        let part_ordinal = output.context.len();
        let rendering = output
            .context
            .push(&name, &module, &rendered)
            .map_err(Refusal::SourceIntegrity)?;
        output.evidence.push((
            CompositionOrdinal(ordinal(index)?),
            rendered.provenance(module, place.clone(), part_ordinal, rendering),
        ));
        actual.insert(source.identity, (place, PlacementOrdinal(part_ordinal)));
    }
    startup::require_system_module(system.evidence.iter().map(|(_, module)| module))?;
    let selector_mapping_vector = explicit
        .iter()
        .zip(&selection.declared_selector_vector)
        .enumerate()
        .map(|(index, (source, declared))| {
            let (startup_placement, placement_ordinal) =
                actual.get(&source.identity).ok_or_else(|| {
                    Refusal::SourceIntegrity(IntegrityFailure::SelectorOmitted(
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
        .map_err(Refusal::RecordMissing)?;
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

#[cfg(all(test, feature = "datom"))]
mod tests {
    use super::*;
    use signal_curriculum_nexus::{
        CallerFaculty, DeclaredSelector, FacultyDomain, FacultyRole, FlowId, ModuleSelector,
        StartupSelection, SystemModules, Target, UserModules,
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
            &crate::registry::test_kind_configuration(),
        )
        .unwrap()
        .with_front_matter(
            ["description", "dependencies"]
                .into_iter()
                .map(|key| meta_signal_curriculum_nexus::FrontMatterRule {
                    front_matter_key: meta_signal_curriculum_nexus::FrontMatterKey(key.into()),
                    front_matter_lines: meta_signal_curriculum_nexus::FrontMatterLines::Continued,
                    front_matter_value: meta_signal_curriculum_nexus::FrontMatterValue::AnyValue,
                })
                .collect(),
        );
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
            edition_option: None,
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
                        .map(|(text, _)| {
                            text.module_reference(&crate::registry::test_kinds())
                                .unwrap()
                        })
                        .collect(),
                ),
                user_modules: UserModules(
                    SELECTORS[2..]
                        .iter()
                        .map(|(text, _)| {
                            text.module_reference(&crate::registry::test_kinds())
                                .unwrap()
                        })
                        .collect(),
                ),
                flow_id_vector: selection.flow_id_vector.clone(),
                edition_option: None,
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
            Err(Refusal::InvalidRequest(RequestFault::WrongPlacement(
                ModuleSelector("vision:notes:2.3".into())
            )))
        );
        let mut selection = request();
        selection.declared_selector_vector[3] = selection.declared_selector_vector[2].clone();
        assert_eq!(
            compose(&registry, tmp.path(), selection),
            Err(Refusal::InvalidRequest(RequestFault::Duplicate(
                ModuleSelector("vision:notes:2.3".into())
            )))
        );
    }

    #[test]
    fn records_follow_the_exact_scope_and_a_flow_with_no_folder_has_none() {
        let (tmp, registry) = fixture();
        let mut selection = request();
        selection.flow_id_vector.clear();
        let no_records = compose(&registry, tmp.path(), selection.clone()).unwrap();
        assert!(no_records.records_text.0.is_empty());
        assert_eq!(no_records.records_payload_sha256.0, sha256(b""));
        selection.flow_id_vector.push(FlowId("absent".into()));
        let absent = compose(&registry, tmp.path(), selection).unwrap();
        assert!(absent.records_text.0.is_empty());
        assert_eq!(absent.records_payload_sha256.0, sha256(b""));
    }

    #[test]
    fn a_selection_that_cannot_be_composed_is_refused_by_its_fault() {
        let (tmp, registry) = fixture();
        let refused = |selection| compose(&registry, tmp.path(), selection);
        let mut selection = request();
        selection.caller_faculty.faculty_role = FacultyRole("design".into());
        assert_eq!(
            refused(selection),
            Err(Refusal::InvalidRequest(RequestFault::InvalidCallerFaculty))
        );
        let mut selection = request();
        selection.declared_selector_vector.clear();
        assert_eq!(
            refused(selection),
            Err(Refusal::InvalidRequest(RequestFault::NothingSelected))
        );
        let mut selection = request();
        selection.declared_selector_vector[2].module_selector =
            ModuleSelector("vision:notes:2-3".into());
        assert_eq!(
            refused(selection),
            Err(Refusal::InvalidRequest(RequestFault::InvalidSelector(
                ModuleSelector("vision:notes:2-3".into())
            )))
        );
        let mut selection = request();
        selection.declared_selector_vector[2].module_selector =
            ModuleSelector("vision:absent:2".into());
        assert_eq!(
            refused(selection),
            Err(Refusal::UnknownModule(
                "vision:absent:2"
                    .module_reference(&crate::registry::test_kinds())
                    .unwrap()
            ))
        );
        let mut selection = request();
        selection.declared_selector_vector = selection.declared_selector_vector.split_off(2);
        assert_eq!(
            refused(selection),
            Err(Refusal::InvalidRequest(RequestFault::NoSystemModule))
        );
    }
}
