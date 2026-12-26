//! Startups composed from modules and records as they stand on disk.
mod support;
use signal_curriculum_nexus::*;
use std::fs;
use support::{Place, answer, digest, reference};

fn place() -> Place {
    Place::holding(&[
        (
            "psyche/spirit/core/0.1.0.md",
            "---\ndescription: What it is.\n---\n\nSpirit.\n",
        ),
        (
            "psyche/intent/seat/0.1.0.md",
            "---\ndependencies: [vision:loom:0]\n---\n# Seat\n\n{% if claude %}\n{{ name }}\n",
        ),
        (
            "mind/vision/loom/0.1.0.md",
            "---\ndescription: |\n---\nLoom.\n",
        ),
        (
            "mind/vision/loom/0.2.0.md",
            "---\n---\nLoom, without an end of line",
        ),
        ("mind/vision/notes/0.1.0.md", "---\n---\nNotes.\n"),
    ])
}

fn caller() -> CallerFaculty {
    CallerFaculty {
        faculty_role: FacultyRole("Code".into()),
        faculty_domain: FacultyDomain("test".into()),
    }
}

fn startup(place: &Place, system: &[&str], user: &[&str]) -> Result<StartupComposition, Refusal> {
    let references = |selectors: &[&str]| selectors.iter().map(|text| reference(text)).collect();
    answer(place.curriculum().compose_startup(&StartupSelection {
        caller_faculty: caller(),
        target: Target::Claude,
        system_modules: SystemModules(references(system)),
        user_modules: UserModules(references(user)),
        flow_id_vector: vec![],
    }))
}

fn matched(
    place: &Place,
    selectors: &[(&str, StartupPlacement)],
) -> Result<MatchedStartupComposition, Refusal> {
    answer(
        place
            .curriculum()
            .compose_matched_startup(&MatchedStartupSelection {
                caller_faculty: caller(),
                target: Target::Claude,
                declared_selector_vector: selectors
                    .iter()
                    .map(|(selector, placement)| DeclaredSelector {
                        module_selector: ModuleSelector((*selector).into()),
                        startup_placement: placement.clone(),
                    })
                    .collect(),
                flow_id_vector: vec![],
            }),
    )
}

const SYSTEM: &str = "\
These are your skills, given here; do not reload them.

Module IDs: intent:seat:0.1.0, spirit:core:0.1.0

# { Intent seat 0.1.0 }

### Seat

{% if claude %}
{{ name }}


# { Spirit core 0.1.0 }

## What it is.


Spirit.
";
const USER: &str = "\
These are your skills, given here; do not reload them.

Module IDs: vision:loom:0.2.0, vision:notes:0.1.0

# { Vision loom 0.2.0 }

Loom, without an end of line

# { Vision notes 0.1.0 }

Notes.
";

#[test]
fn a_startup_is_the_text_of_its_modules_and_of_all_they_depend_on() {
    let startup = startup(
        &place(),
        &["intent:seat:0", "spirit:core:0.1"],
        &["vision:notes:0", "vision:loom:0.2.0"],
    )
    .unwrap();
    assert_eq!(startup.system_text.0, SYSTEM);
    assert_eq!(startup.user_text.0, USER);
    assert_eq!(startup.records_text.0, "");
    assert_eq!(startup.system_payload_sha256.0, digest(SYSTEM));
    assert_eq!(startup.user_payload_sha256.0, digest(USER));
    assert_eq!(startup.records_payload_sha256.0, digest(""));
    let provenance = startup.context_provenance_vector;
    assert_eq!(
        provenance
            .iter()
            .map(|module| (
                module.module_identity.module_subject.0.as_str(),
                module.startup_placement.clone(),
                module.integer,
            ))
            .collect::<Vec<_>>(),
        [
            ("loom", StartupPlacement::User, 0),
            ("seat", StartupPlacement::System, 0),
            ("core", StartupPlacement::System, 1),
            ("notes", StartupPlacement::User, 1),
        ]
    );
    let ContextRendering::MarkdownSegment(core) = &provenance[2].context_rendering else {
        panic!("a module of a startup is a segment");
    };
    let segment = &SYSTEM[SYSTEM.find("# { Spirit").unwrap()..];
    assert_eq!(core.segment_sha256.0, digest(segment));
    assert_eq!(core.segment_byte_length.0, segment.len() as i64);
    assert_eq!(
        core.rendered_description_option,
        Some(RenderedDescription("What it is.".into()))
    );
    assert_eq!(
        provenance[2].rendered_sha256.0,
        digest("What it is.\n\n\nSpirit.\n")
    );
}

#[test]
fn a_module_s_own_headings_stand_from_level_three_down_and_nothing_else_moves() {
    let startup = |text: &str| {
        let place = Place::holding(&[("psyche/spirit/core/0.1.0.md", text)]);
        let startup = startup(&place, &["spirit:core:0"], &[]).unwrap();
        let (_, segment) = startup
            .system_text
            .0
            .split_once("# { Spirit core 0.1.0 }\n\n")
            .unwrap();
        segment.to_owned()
    };
    for (written, placed) in [
        (
            "# First\n\n- ```sh\n  # a comment\n  ```\n\n  ## Indented\n\n~~~\n# code\n~~~\n\n###### Deepest\n",
            "### First\n\n- ```sh\n  # a comment\n  ```\n\n  #### Indented\n\n~~~\n# code\n~~~\n\n###### Deepest\n",
        ),
        (
            "<!--\n# no heading\n-->\n\n## Second\n\n#hash\n",
            "<!--\n# no heading\n-->\n\n### Second\n\n#hash\n",
        ),
        ("### Third\n\n#### Fourth\n", "### Third\n\n#### Fourth\n"),
    ] {
        assert_eq!(startup(&format!("---\n---\n{written}")), placed);
    }
}

#[test]
fn a_matched_startup_is_the_same_in_parts_and_says_which_part_each_selector_gave() {
    use StartupPlacement::{System, User};
    let startup = matched(
        &place(),
        &[
            ("intent:seat:0", System),
            ("spirit:core:0", System),
            ("vision:notes:0", User),
            ("vision:loom:0", User),
            ("vision:loom:0.2.0", User),
        ],
    )
    .unwrap();
    let whole = |parts: &[NativePart]| -> String {
        parts
            .iter()
            .map(|part| part.native_part_text.0.as_str())
            .collect()
    };
    assert_eq!(whole(&startup.system_parts.0), SYSTEM);
    assert_eq!(whole(&startup.user_parts.0), USER);
    assert_eq!(startup.system_payload_sha256.0, digest(SYSTEM));
    assert_eq!(startup.user_payload_sha256.0, digest(USER));
    let part = &startup.system_parts.0[1];
    assert_eq!(part.native_part_sha256.0, digest(&part.native_part_text.0));
    assert_eq!(part.composition_ordinal.0, 2);
    assert_eq!(
        startup
            .selector_mapping_vector
            .iter()
            .map(|mapping| (
                mapping.selector_ordinal.0,
                mapping.startup_placement.clone(),
                mapping.placement_ordinal.0,
            ))
            .collect::<Vec<_>>(),
        [
            (0, System, 0),
            (1, System, 1),
            (2, User, 1),
            (3, User, 0),
            (4, User, 0)
        ]
    );
}

#[test]
fn a_selection_that_makes_no_startup_is_refused() {
    use StartupPlacement::{System, User};
    let place = place();
    let selector = |text: &str| ModuleSelector(text.into());
    for (refused, expected) in [
        (
            startup(&place, &["vision:notes:0"], &[]),
            RequestFault::WrongPlacement(selector("vision:notes:0")),
        ),
        (
            startup(&place, &[], &["vision:notes:0"]),
            RequestFault::NoSystemModule,
        ),
        (startup(&place, &[], &[]), RequestFault::NoSystemModule),
    ] {
        assert_eq!(refused, Err(Refusal::RequestFault(expected)));
    }
    for (selectors, expected) in [
        (
            [("spirit:core:0", User)],
            RequestFault::WrongPlacement(selector("spirit:core:0")),
        ),
        (
            [("spirit:core", System)],
            RequestFault::InvalidSelector(selector("spirit:core")),
        ),
        ([("vision:notes:0", User)], RequestFault::NoSystemModule),
    ] {
        assert_eq!(
            matched(&place, &selectors),
            Err(Refusal::RequestFault(expected))
        );
    }
    assert_eq!(
        startup(&place, &["spirit:absent:0"], &[]),
        Err(Refusal::UnknownModule(reference("spirit:absent:0")))
    );
}

fn records(place: &Place, flows: &[&str]) -> Result<String, Refusal> {
    let selection = StartupSelection {
        caller_faculty: caller(),
        target: Target::Codex,
        system_modules: SystemModules(vec![reference("spirit:core:0")]),
        user_modules: UserModules(vec![]),
        flow_id_vector: flows.iter().map(|flow| FlowId((*flow).into())).collect(),
    };
    let startup = answer(place.curriculum().compose_startup(&selection))?;
    assert_eq!(startup.user_text.0, "");
    assert_eq!(
        startup.records_payload_sha256.0,
        digest(&startup.records_text.0)
    );
    Ok(startup.records_text.0)
}

#[test]
fn records_are_those_of_each_flow_in_the_order_asked() {
    let place = place();
    for (file, text) in [
        ("alpha/words/b.md", "alpha b"),
        ("alpha/words/a.md", "alpha a\n"),
        ("alpha/words/archive-old.md", "archived\n"),
        ("alpha/words/note.txt", "no Markdown\n"),
        ("alpha/notion/a.md", "alpha notion\n"),
        ("alpha/vision/a.md", "alpha vision\n"),
        ("beta/words/a.md", "beta\n"),
    ] {
        place.write(&format!("flows/{file}"), text);
    }
    assert_eq!(
        records(&place, &["beta", "never-wrote", "alpha"]).unwrap(),
        "beta\nalpha a\nalpha b\nalpha notion\n"
    );
}

#[test]
fn a_record_that_cannot_be_read_is_refused_at_its_flow() {
    let place = place();
    let fault = |flow: &str| match records(&place, &[flow]) {
        Err(Refusal::RecordFailure(RecordFailure::Flow(failure))) => {
            assert_eq!(failure.flow_id.0, flow);
            failure.record_fault
        }
        other => panic!("expected a record at fault, found {other:?}"),
    };
    assert_eq!(fault("../alpha"), RecordFault::InvalidFlowId);
    place.write("flows/alpha/words", "not a directory");
    assert_eq!(fault("alpha"), RecordFault::TopicUnreadable);
    place.write("flows/beta/words/a.md", "");
    fs::write(place.path("flows/beta/words/a.md"), b"\xff").unwrap();
    assert_eq!(fault("beta"), RecordFault::FileUnreadable);
    fs::remove_dir_all(place.path("flows")).unwrap();
    assert_eq!(
        records(&place, &["alpha"]),
        Err(Refusal::RecordFailure(RecordFailure::RootUnavailable))
    );
    assert_eq!(records(&place, &[]).unwrap(), "");
}
