//! Roles composed from a roles file, a model-role table and a models list as
//! they stand on disk.
#[path = "support/registry.rs"]
mod support;
use curriculum::{datom, generated::Roles, service::Curriculum};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::*;
use std::{fs, path::Path};
use support::reference;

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

/// The three repositories, the models list and the roles file beside them.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        for (file, text) in [
            ("models.datom", MODELS),
            ("psyche/vision/model-roles/0.md", TABLE),
            (
                "field/role/drawing-description/0.md",
                "---\ndescription: Role selection description.\n---\n\nDraw a figure.\n",
            ),
            ("field/role/drawing/0.md", "DRAWING\n"),
            ("field/role/unnamed/0.md", "UNNAMED\n"),
            (
                "mind/compensation/illustration/0.md",
                "---\ndescription: Illustration.\ndependencies: [ role:unnamed:0 ]\n---\n\n## Rules\n",
            ),
        ] {
            place.write(file, text);
        }
        place.packets(&[PACKET.replace("MODEL", "WorkRole.Tester")]);
        place
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn packets(&self, packets: &[String]) {
        self.write(
            "roles.datom",
            &format!(
                "{{ {{ Vision model-roles Single.0 }} {{ {} [ Configure Models ] }}\n  [ {{ ClaudeAgent [ Opus Sonnet Sol Absent ] }} {{ CodexAgent [ Luna ] }} ]\n  [ {} ] }}\n",
                self.0.path().join("models.datom").display(),
                packets.join("\n    ")
            ),
        );
    }

    fn composed(&self) -> Result<RoleComposition, Refusal> {
        self.composed_from(Some(&self.0.path().join("roles.datom")))
    }

    fn composed_from(&self, roles_file: Option<&Path>) -> Result<RoleComposition, Refusal> {
        let answer = Curriculum {
            registry: support::registry(
                &["psyche", "mind", "field"].map(|root| self.0.path().join(root)),
                &["a", "b", "c"].map(|digit| digit.repeat(40)),
            )
            .unwrap(),
            roles_file: roles_file.map(Path::to_owned),
            records_root: self.0.path().to_owned(),
        }
        .compose_role(&selection());
        answer.map_err(|output| match output {
            Output::Rejected(refusal) => refusal,
            other => panic!("expected a refusal, found {other:?}"),
        })
    }

    /// The fault of the file a composition could not be made for.
    fn fault(&self, file: &str) -> SourceFault {
        match self.composed() {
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
}

fn selection() -> RoleSelection {
    RoleSelection {
        role_name: RoleName("illustrator".into()),
        surface: Surface::ClaudeAgent,
    }
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

#[test]
fn a_role_is_its_description_and_the_modules_it_names_with_its_policy_as_written() {
    let role = Place::new().composed().unwrap();
    assert_eq!(role.description_text.0, "Draw a figure.");
    assert_eq!(
        role.context_text.0,
        "These are your skills, given here; do not reload them.\n\n\
         Module IDs: role:drawing:0, compensation:illustration:0\n\n\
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
            (0, "role/drawing-description/0.md", true),
            (1, "role/drawing/0.md", false),
            (2, "compensation/illustration/0.md", false)
        ]
    );
}

#[test]
fn the_roles_the_table_and_the_list_are_read_for_each_composition() {
    let place = Place::new();
    assert_eq!(place.composed().unwrap().model_id.0, "claude-sonnet");
    place.write(
        "psyche/vision/model-roles/0.md",
        &TABLE.replace("Sonnet [ Tester ]", "Opus [ Tester ]"),
    );
    assert_eq!(place.composed().unwrap().model_id.0, "claude-opus");
    place.write("models.datom", &MODELS.replace("claude-opus", "newer"));
    assert_eq!(place.composed().unwrap().model_id.0, "newer");
    place.packets(&[PACKET.replace("MODEL", "ModelName.Sonnet")]);
    assert_eq!(place.composed().unwrap().model_id.0, "claude-sonnet");
}

#[test]
fn a_work_role_no_one_model_holds_is_unheld() {
    let place = Place::new();
    let unheld = |work_role: &str| {
        Err(Refusal::Unheld(Unheld_Data {
            role_selection: selection(),
            work_role: WorkRole(work_role.into()),
        }))
    };
    place.packets(&[PACKET.replace("MODEL", "WorkRole.Gatherer")]);
    assert_eq!(place.composed(), unheld("Gatherer"));
    place.packets(&[PACKET.replace("MODEL", "WorkRole.Tester")]);
    place.write(
        "psyche/vision/model-roles/0.md",
        &TABLE.replace("Luna []", "Luna [ Tester ]"),
    );
    assert_eq!(place.composed(), unheld("Tester"));
}

#[test]
fn a_model_its_surface_does_not_run_or_that_has_no_one_id_is_unrunnable() {
    let place = Place::new();
    let unrunnable = |model: &str| {
        Err(Refusal::Unrunnable(Unrunnable_Data {
            role_selection: selection(),
            model_name: ModelName(model.into()),
        }))
    };
    for model in ["Luna", "Absent", "Sol"] {
        place.packets(&[PACKET.replace("MODEL", &format!("ModelName.{model}"))]);
        assert_eq!(place.composed(), unrunnable(model));
    }
    place.packets(&[PACKET.replace("MODEL", "ModelName.Opus")]);
    place.write("models.datom", &MODELS.replace("Sonnet", "Opus"));
    assert_eq!(place.composed(), unrunnable("Opus"));
}

#[test]
fn a_file_that_cannot_be_read_is_the_answer() {
    let unparsable = |fault| matches!(fault, SourceFault::DeclarationsUnparsable(_));
    let place = Place::new();
    for table in [
        "No fence.\n",
        "```datom\n[]\n```\n\n```datom\n[]\n```\n",
        "```datom\n[ { Sonnet Tester } ]\n```\n",
    ] {
        place.write("psyche/vision/model-roles/0.md", table);
        assert!(
            unparsable(place.fault("vision/model-roles/0.md")),
            "{table}"
        );
    }
    let place = Place::new();
    place.write("models.datom", "Configure.Thresholds.[]\n");
    assert!(unparsable(place.fault("models.datom")));
    fs::remove_file(place.0.path().join("models.datom")).unwrap();
    assert!(matches!(
        place.fault("models.datom"),
        SourceFault::Unreadable(_)
    ));
    let place = Place::new();
    place.write("roles.datom", "{ }\n");
    assert!(unparsable(place.fault("roles.datom")));
    assert_eq!(
        place.composed_from(None),
        Err(Refusal::RegistryFailure(RegistryFailure::RolesUndeclared))
    );
}

#[test]
fn a_role_not_defined_or_defined_twice_or_naming_an_absent_module_is_refused() {
    let place = Place::new();
    let packet = PACKET.replace("MODEL", "ModelName.Sonnet");
    place.packets(&[packet.replace("ClaudeAgent", "PiAgent")]);
    assert_eq!(place.composed(), Err(Refusal::UnknownRole(selection())));
    place.packets(&[packet.clone(), packet.clone()]);
    assert_eq!(
        place.composed(),
        Err(Refusal::RegistryFailure(RegistryFailure::RoleFault(
            RoleFault::InvalidMetadata
        )))
    );
    for named in ["Role drawing-description", "Role drawing"] {
        place.packets(&[packet.replace(&format!("{named} "), "Role absent ")]);
        assert_eq!(
            place.composed(),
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
