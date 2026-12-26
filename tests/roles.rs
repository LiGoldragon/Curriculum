//! Roles composed from a roles file, a model-role table and a models list as
//! they stand on disk.
mod support;
use curriculum::{datom, generated::Roles};
use signal_curriculum_nexus::*;
use std::{fs, path::Path};
use support::{Place, answer, digest, reference};

const MODELS: &str = "Configure.Models.[ { Opus claude-opus } { Sonnet claude-sonnet } { Luna gpt-luna } { Sol «» } ]\n";
const TABLE: &str = "\
---
description: Which model holds each work role.
---

```ethos sketch
[ ModelRoles.{ Model ⟦ Role ⟧ } ]
```

````markdown
```datom
[ { Sol [ Tester ] } ]
```
````

```datom
[ { Opus [ Lander ] }
  { Sonnet [ Tester ] }
  { Luna [] } ]
```

Luna holds none.
";
/// A packet on Claude's surface that runs `MODEL`.
const PACKET: &str = "{ illustrator ClaudeAgent MODEL Medium Unrestricted { Role drawing-description Single.0 } [ { Role drawing Single.0 } { Compensation illustration Single.0 } ] Explicit.[ Read AnyTool ] Only.[ { Operation Book } ] }";

/// The repositories, with the models list and the roles file beside them.
fn furnished() -> Place {
    let place = Place::holding(&[
        ("models.datom", MODELS),
        ("psyche/vision/model-roles/0.0.0.md", TABLE),
        (
            "field/role/drawing-description/0.0.0.md",
            "---\ndescription: Role selection description.\n---\n\nDraw a figure.\n",
        ),
        ("field/role/drawing/0.0.0.md", "---\n---\nDRAWING\n"),
        ("field/role/unnamed/0.0.0.md", "---\n---\nUNNAMED\n"),
        (
            "mind/compensation/illustration/0.0.0.md",
            "---\ndescription: Illustration.\ndependencies: [ role:unnamed:0 ]\n---\n\n## Rules\n",
        ),
    ]);
    packets(&place, &[PACKET.replace("MODEL", "WorkRole.Tester")]);
    place
}

fn packets(place: &Place, packets: &[String]) {
    place.write(
        "roles.datom",
        &format!(
            "{{ {{ Vision model-roles Single.0 }} {{ {} [ Configure Models ] }}\n  [ {{ ClaudeAgent [ Opus Sonnet Sol Absent ] }} {{ CodexAgent [ Luna ] }} ]\n  [ {} ] }}\n",
            place.path("models.datom").display(),
            packets.join("\n    ")
        ),
    );
}

fn composed(place: &Place) -> Result<RoleComposition, Refusal> {
    answer(place.curriculum().compose_role(&selection()))
}

/// The fault of the file a composition could not be made for.
fn fault(place: &Place, file: &str) -> SourceFault {
    match composed(place) {
        Err(Refusal::RegistryFailure(RegistryFailure::SourceFailure(
            SourceFailure::InvalidSource(failure),
        ))) => {
            assert!(
                failure.source_path.0.ends_with(file),
                "{}",
                failure.source_path.0
            );
            failure.source_fault
        }
        other => panic!("expected {file} to fail, found {other:?}"),
    }
}

fn selection() -> RoleSelection {
    RoleSelection {
        role_name: RoleName("illustrator".into()),
        surface: Surface::ClaudeAgent,
    }
}

#[test]
fn a_role_is_its_description_and_the_modules_it_names_with_its_policy_as_written() {
    let role = composed(&furnished()).unwrap();
    assert_eq!(role.description_text.0, "Draw a figure.");
    assert_eq!(
        role.context_text.0,
        "These are your skills, given here; do not reload them.\n\n\
         Module IDs: role:drawing:0.0.0, compensation:illustration:0.0.0\n\n\
         # { Role drawing 0.0.0 }\n\nDRAWING\n\n\n\
         # { Compensation illustration 0.0.0 }\n\n## Illustration.\n\n\n### Rules\n"
    );
    assert_eq!(role.description_payload_sha256.0, digest("Draw a figure."));
    assert_eq!(role.context_payload_sha256.0, digest(&role.context_text.0));
    assert_eq!(role.model_id.0, "claude-sonnet");
    assert_eq!(role.effort, Effort::Medium);
    assert_eq!(role.permission, Permission::Unrestricted);
    assert_eq!(
        role.role_tools,
        RoleTools::Explicit(vec!["Read".into(), "AnyTool".into()])
    );
    assert_eq!(
        role.role_callers,
        RoleCallers::Only(vec![CallerFaculty {
            faculty_role: FacultyRole("Operation".into()),
            faculty_domain: FacultyDomain("Book".into()),
        }])
    );
    assert_eq!(
        role.context_provenance_vector
            .iter()
            .map(|module| (
                module.integer,
                module.source_relative_path.0.as_str(),
                matches!(
                    module.context_rendering,
                    ContextRendering::SeparateDescription
                )
            ))
            .collect::<Vec<_>>(),
        [
            (0, "role/drawing-description/0.0.0.md", true),
            (1, "role/drawing/0.0.0.md", false),
            (2, "compensation/illustration/0.0.0.md", false)
        ]
    );
}

#[test]
fn the_roles_the_table_and_the_list_are_read_for_each_composition() {
    let place = furnished();
    assert_eq!(composed(&place).unwrap().model_id.0, "claude-sonnet");
    place.write(
        "psyche/vision/model-roles/0.0.0.md",
        &TABLE.replace("Sonnet [ Tester ]", "Opus [ Tester ]"),
    );
    assert_eq!(composed(&place).unwrap().model_id.0, "claude-opus");
    place.write("models.datom", &MODELS.replace("claude-opus", "newer"));
    assert_eq!(composed(&place).unwrap().model_id.0, "newer");
    packets(&place, &[PACKET.replace("MODEL", "ModelName.Sonnet")]);
    assert_eq!(composed(&place).unwrap().model_id.0, "claude-sonnet");
}

#[test]
fn a_work_role_no_one_model_holds_is_unheld() {
    let place = furnished();
    let unheld = |work_role: &str| {
        Err(Refusal::Unheld(Unheld_Data {
            role_selection: selection(),
            work_role: WorkRole(work_role.into()),
        }))
    };
    packets(&place, &[PACKET.replace("MODEL", "WorkRole.Gatherer")]);
    assert_eq!(composed(&place), unheld("Gatherer"));
    packets(&place, &[PACKET.replace("MODEL", "WorkRole.Tester")]);
    place.write(
        "psyche/vision/model-roles/0.0.0.md",
        &TABLE.replace("Luna []", "Luna [ Tester ]"),
    );
    assert_eq!(composed(&place), unheld("Tester"));
}

#[test]
fn a_model_its_surface_does_not_run_or_that_has_no_one_id_is_unrunnable() {
    let place = furnished();
    let unrunnable = |model: &str| {
        Err(Refusal::Unrunnable(Unrunnable_Data {
            role_selection: selection(),
            model_name: ModelName(model.into()),
        }))
    };
    for model in ["Luna", "Absent", "Sol"] {
        packets(
            &place,
            &[PACKET.replace("MODEL", &format!("ModelName.{model}"))],
        );
        assert_eq!(composed(&place), unrunnable(model));
    }
    packets(&place, &[PACKET.replace("MODEL", "ModelName.Opus")]);
    place.write("models.datom", &MODELS.replace("Sonnet", "Opus"));
    assert_eq!(composed(&place), unrunnable("Opus"));
}

#[test]
fn a_file_that_cannot_be_read_is_the_answer() {
    let unparsable = |fault| matches!(fault, SourceFault::DeclarationsUnparsable(_));
    let place = furnished();
    for table in [
        "---\n---\nNo fence.\n",
        "---\n---\n```datom\n[]\n```\n\n```datom\n[]\n```\n",
        "---\n---\n```datom\n[ { Sonnet Tester } ]\n```\n",
    ] {
        place.write("psyche/vision/model-roles/0.0.0.md", table);
        assert!(
            unparsable(fault(&place, "vision/model-roles/0.0.0.md")),
            "{table}"
        );
    }
    let place = furnished();
    place.write("models.datom", "Configure.Thresholds.[]\n");
    assert!(unparsable(fault(&place, "models.datom")));
    fs::remove_file(place.path("models.datom")).unwrap();
    assert!(matches!(
        fault(&place, "models.datom"),
        SourceFault::Unreadable(_)
    ));
    let place = furnished();
    place.write("roles.datom", "{ }\n");
    assert!(unparsable(fault(&place, "roles.datom")));
    let mut curriculum = place.curriculum();
    curriculum.roles_file = None;
    assert_eq!(
        answer(curriculum.compose_role(&selection())),
        Err(Refusal::RegistryFailure(RegistryFailure::RolesUndeclared))
    );
}

#[test]
fn a_role_not_defined_or_defined_twice_or_naming_an_absent_module_is_refused() {
    let place = furnished();
    let packet = PACKET.replace("MODEL", "ModelName.Sonnet");
    packets(&place, &[packet.replace("ClaudeAgent", "PiAgent")]);
    assert_eq!(composed(&place), Err(Refusal::UnknownRole(selection())));
    packets(&place, &[packet.clone(), packet.clone()]);
    assert_eq!(
        composed(&place),
        Err(Refusal::RegistryFailure(RegistryFailure::RoleFault(
            RoleFault::InvalidMetadata
        )))
    );
    for named in ["Role drawing-description", "Role drawing"] {
        packets(
            &place,
            &[packet.replace(&format!("{named} "), "Role absent ")],
        );
        assert_eq!(
            composed(&place),
            Err(Refusal::UnknownModule(reference("role:absent:0")))
        );
    }
}

#[test]
fn the_committed_roles_file_is_read() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("roles.datom");
    let roles: Roles = datom::read_file(&file).unwrap();
    assert!(!roles.role_definition_vector.is_empty());
}
