use curriculum::registry::IdentityText;
#[path = "support/registry.rs"]
mod support;
use curriculum::{generated::*, registry::SkillRegistry, roles};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::markdown::{ModuleBody, Nested};
use signal_curriculum_nexus::*;
use std::fs;
use support::reference;
fn fixture(base: &std::path::Path) -> (SkillRegistry, Roles, RoleSelection) {
    let roots = [base.join("psyche"), base.join("mind"), base.join("field")];
    for root in &roots {
        fs::create_dir_all(root).unwrap();
    }
    fs::create_dir(roots[2].join("role")).unwrap();
    fs::create_dir(roots[2].join("compensation")).unwrap();
    write_source(
        roots[2].join("role/illustrator-description/0.md"),
        "Draw a figure of the same idea.",
    )
    .unwrap();
    write_source(roots[2].join("role/illustrator-svg/0.md"), "SAFE_SVG").unwrap();
    write_source(roots[2].join("role/unselected/0.md"), "UNSELECTED_NOISE").unwrap();
    write_source(
        roots[2].join("compensation/illustration/0.md"),
        "---\ndependencies: [ role:unselected:0 ]\nplacement: system\n---\nAUTHORED_RULES\n",
    )
    .unwrap();
    let registry =
        support::registry(&roots, &["a".repeat(40), "b".repeat(40), "c".repeat(40)]).unwrap();
    let roles = support::roles(
        "Sonnet",
        vec![RoleDefinition {
            role_name: RoleName("illustrator".into()),
            surface: Surface::ClaudeAgent,
            packet_model: PacketModel::ModelName(ModelName("Sonnet".into())),
            effort: Effort::Medium,
            permission: Permission::Unrestricted,
            description_module: DescriptionModule(reference("role:illustrator-description:0")),
            context_modules: ContextModules(vec![
                reference("role:illustrator-svg:0"),
                reference("compensation:illustration:0"),
            ]),
            role_tools: RoleTools::Explicit(vec![]),
            role_callers: RoleCallers::Only(vec![CallerFaculty {
                faculty_role: FacultyRole("Operation".into()),
                faculty_domain: FacultyDomain("Book".into()),
            }]),
        }],
    );
    (
        registry,
        roles,
        RoleSelection {
            role_name: RoleName("illustrator".into()),
            surface: Surface::ClaudeAgent,
        },
    )
}
#[test]
fn role_uses_only_selected_authored_ids_and_preserves_policy_through_wire() {
    let tmp = tempfile::tempdir().unwrap();
    let (registry, data, selection) = fixture(tmp.path());
    let result = roles::compose(
        &registry,
        &data,
        &support::models(&data, "Sonnet", "sonnet"),
        &selection,
    )
    .unwrap();
    assert_eq!(result.model_id.0, "sonnet");
    assert!(matches!(result.effort, Effort::Medium));
    assert!(matches!(&result.role_tools,RoleTools::Explicit(v) if v.is_empty()));
    assert_eq!(
        result.role_callers,
        RoleCallers::Only(vec![CallerFaculty {
            faculty_role: FacultyRole("Operation".into()),
            faculty_domain: FacultyDomain("Book".into()),
        }])
    );
    assert_eq!(result.context_text.0.matches("AUTHORED_RULES").count(), 1);
    assert!(!result.context_text.0.contains("UNSELECTED_NOISE"));
    assert_eq!(result.context_provenance_vector.len(), 3);
    assert_eq!(
        result.context_provenance_vector[2].source_relative_path.0,
        "compensation/illustration/0.md"
    );
    let outcome = Output::RoleComposed(result);
    let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&outcome).unwrap();
    assert_eq!(
        rkyv::from_bytes::<Output, rkyv::rancor::Error>(&bytes).unwrap(),
        outcome
    );
    assert!(!tmp.path().join(".claude").exists());
}

#[test]
fn role_modules_share_description_heads_and_exact_hashes_on_claude_and_codex() {
    let tmp = tempfile::tempdir().unwrap();
    let (_, mut data, mut selection) = fixture(tmp.path());
    let root = tmp.path().join("field");
    let description_body = "Draw a figure of the same idea.";
    let context_body = "AUTHORED_RULES\n";
    let target_body = "{% if claude %}\nCLAUDE\n{% else %}\nCODEX\n{% endif %}\n```json\n{\"nested\":{\"value\":1}}\n```\n";
    for (path, description, body) in [
        (
            "role/illustrator-description/0.md",
            "Role selection.",
            description_body,
        ),
        ("role/illustrator-svg/0.md", "Rendering.", target_body),
        (
            "compensation/illustration/0.md",
            "Illustration rules.",
            context_body,
        ),
    ] {
        fs::write(
            root.join(path),
            format!("---\ndescription: {description}\n---\n{body}"),
        )
        .unwrap();
    }
    let roots = [tmp.path().join("psyche"), tmp.path().join("mind"), root];
    let registry =
        support::registry(&roots, &["a".repeat(40), "b".repeat(40), "c".repeat(40)]).unwrap();
    let digest = |text: &str| format!("{:x}", Sha256::digest(text.as_bytes()));
    for (surface, selected) in [
        (Surface::ClaudeAgent, "CLAUDE"),
        (Surface::CodexAgent, "CODEX"),
    ] {
        data.role_definition_vector[0].surface = surface.clone();
        selection.surface = surface;
        let result = roles::compose(
            &registry,
            &data,
            &support::models(&data, "Sonnet", "sonnet"),
            &selection,
        )
        .unwrap();
        let selected_body = format!("{selected}\n```json\n{{\"nested\":{{\"value\":1}}}}\n```\n");
        let expected = [
            (
                "role:illustrator-description:0",
                "Role selection.",
                description_body,
                description_body,
            ),
            (
                "role:illustrator-svg:0",
                "Rendering.",
                target_body,
                selected_body.as_str(),
            ),
            (
                "compensation:illustration:0",
                "Illustration rules.",
                context_body,
                context_body,
            ),
        ];
        assert_eq!(result.context_provenance_vector.len(), expected.len());
        for (row, (id, description, authored_body, rendered_body)) in
            result.context_provenance_vector.iter().zip(expected)
        {
            assert_eq!(
                row.module_identity.identity_text().unwrap(),
                format!("{id}.0.0")
            );
            let interior = format!("{description}\n\n{rendered_body}");
            if id == "role:illustrator-description:0" {
                assert_eq!(result.description_text.0, interior);
                assert!(matches!(
                    row.context_rendering,
                    signal_curriculum_nexus::ContextRendering::SeparateDescription
                ));
            } else {
                let header = match id {
                    "role:illustrator-svg:0" => "# { Role illustrator-svg 0.0.0 }",
                    "compensation:illustration:0" => "# { Compensation illustration 0.0.0 }",
                    _ => unreachable!(),
                };
                let segment = format!(
                    "{header}\n\n## {description}\n\n{}",
                    ModuleBody(rendered_body).nested()
                );
                assert_eq!(result.context_text.0.matches(&segment).count(), 1, "{id}");
                let signal_curriculum_nexus::ContextRendering::MarkdownSegment(evidence) =
                    &row.context_rendering
                else {
                    panic!("missing Markdown evidence: {id}");
                };
                assert_eq!(evidence.segment_byte_length.0, segment.len() as i64);
                assert_eq!(evidence.segment_sha256.0, digest(&segment));
            }
            assert_eq!(row.rendered_sha256.0, digest(&interior), "{id}");
            assert_eq!(row.body_sha256.0, digest(authored_body), "{id}");
        }
        assert_eq!(
            result.description_payload_sha256.0,
            digest(&result.description_text.0)
        );
        assert_eq!(
            result.context_payload_sha256.0,
            digest(&result.context_text.0)
        );
    }
}
#[test]
fn inline_paths_missing_ambiguous_roles_and_invalid_caller_tool_data_refuse() {
    let tmp = tempfile::tempdir().unwrap();
    let (registry, data, selection) = fixture(tmp.path());
    for value in [
        "Inline prose is forbidden",
        "/tmp/source.md",
        "role:missing:0",
    ] {
        let mut d = data.clone();
        d.role_definition_vector[0].context_modules = ContextModules(vec![reference(value)]);
        assert!(
            roles::compose(
                &registry,
                &d,
                &support::models(&d, "Sonnet", "sonnet"),
                &selection
            )
            .is_err()
        );
    }
    let mut d = data.clone();
    d.role_definition_vector
        .push(d.role_definition_vector[0].clone());
    assert!(roles::validate(&d).is_err());
    let mut d = data.clone();
    d.role_definition_vector[0].role_tools = RoleTools::Explicit(vec!["InventedTool".into()]);
    assert!(roles::validate(&d).is_err());
    let mut d = data.clone();
    d.role_definition_vector[0].role_callers = RoleCallers::Only(vec![]);
    assert!(roles::validate(&d).is_err());
    let mut d = data.clone();
    let duplicate = d.role_definition_vector[0].context_modules.0[0].clone();
    d.role_definition_vector[0]
        .context_modules
        .0
        .push(duplicate);
    assert!(roles::validate(&d).is_err());
}
#[test]
fn a_role_naming_a_module_the_belief_repositories_lack_is_refused_naming_the_module() {
    let tmp = tempfile::tempdir().unwrap();
    let (registry, data, selection) = fixture(tmp.path());
    let mut d = data.clone();
    d.role_definition_vector[0]
        .context_modules
        .0
        .push(reference("knowledge:book-making:0"));
    assert_eq!(
        roles::compose(
            &registry,
            &d,
            &support::models(&d, "Sonnet", "sonnet"),
            &selection
        )
        .unwrap_err(),
        Refusal::UnknownModule(reference("knowledge:book-making:0"))
    );
    let mut d = data;
    d.role_definition_vector[0].description_module =
        DescriptionModule(reference("role:absent-description:0"));
    assert_eq!(
        roles::compose(
            &registry,
            &d,
            &support::models(&d, "Sonnet", "sonnet"),
            &selection
        )
        .unwrap_err(),
        Refusal::UnknownModule(reference("role:absent-description:0"))
    );
}

fn write_source(
    path: impl AsRef<std::path::Path>,
    contents: impl AsRef<[u8]>,
) -> std::io::Result<()> {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, contents)
}

#[test]
fn role_prefixes_select_one_point_and_keep_the_authored_markers() {
    let tmp = tempfile::tempdir().unwrap();
    let roots = [
        tmp.path().join("psyche"),
        tmp.path().join("mind"),
        tmp.path().join("field"),
    ];
    for root in &roots {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("modules.datom"), "[]\n").unwrap();
    }
    write_source(roots[2].join("descriptions/0.md"), "Description.").unwrap();
    write_source(roots[2].join("descriptions/0.2.0.md"), "Second.").unwrap();
    write_source(roots[2].join("context/1.md"), "Single.").unwrap();
    write_source(roots[2].join("context/1.2.0.md"), "Newer.").unwrap();
    fs::write(
        roots[2].join("modules.datom"),
        "[ { { Role description Single.0 } descriptions/0.md }
  { { Role description Number.{ 0 2 0 } } descriptions/0.2.0.md }
  { { Role context Single.1 } context/1.md }
  { { Role context Number.{ 1 2 0 } } context/1.2.0.md } ]\n",
    )
    .unwrap();
    let registry = SkillRegistry::from_context_repositories(
        &roots,
        &["a".repeat(40), "b".repeat(40), "c".repeat(40)],
        &support::kind_configuration(),
    )
    .unwrap();
    let roles = support::roles(
        "Luna",
        vec![RoleDefinition {
            role_name: RoleName("witness".into()),
            surface: Surface::CodexAgent,
            packet_model: PacketModel::ModelName(ModelName("Luna".into())),
            effort: Effort::Medium,
            permission: Permission::Unrestricted,
            description_module: DescriptionModule(reference("role:description:0")),
            context_modules: ContextModules(vec![reference("role:context:1")]),
            role_tools: RoleTools::Explicit(vec![]),
            role_callers: RoleCallers::Only(vec![CallerFaculty {
                faculty_role: FacultyRole("Code".into()),
                faculty_domain: FacultyDomain("ContextModules".into()),
            }]),
        }],
    );
    let result = roles::compose(
        &registry,
        &roles,
        &support::models(&roles, "Luna", "luna"),
        &RoleSelection {
            role_name: RoleName("witness".into()),
            surface: Surface::CodexAgent,
        },
    )
    .unwrap();
    assert_eq!(
        result
            .context_provenance_vector
            .iter()
            .map(|module| module.module_identity.identity_text().unwrap())
            .collect::<Vec<_>>(),
        ["role:description:0.2.0", "role:context:1.2.0"]
    );
    assert_eq!(result.description_text.0, "Second.");
    assert!(
        result
            .context_text
            .0
            .contains("Module IDs: role:context:1.2.0")
    );
    assert_eq!(result.context_text.0.matches("Newer.").count(), 1);
}

#[test]
fn inventory_is_independent_while_role_refuses_duplicate_execution_metadata() {
    let tmp = tempfile::tempdir().unwrap();
    let (_, data, selection) = fixture(tmp.path());
    let roots = [
        tmp.path().join("psyche"),
        tmp.path().join("mind"),
        tmp.path().join("field"),
    ];
    fs::write(
        roots[2].join("role/illustrator-description/0.md"),
        "---\ndescription: first\ndescription: second\n---\nBody.\n",
    )
    .unwrap();
    let registry =
        support::registry(&roots, &["a".repeat(40), "b".repeat(40), "c".repeat(40)]).unwrap();
    assert_eq!(registry.listed_modules().unwrap().len(), 4);
    let description = support::identity("role:illustrator-description:0");
    assert_eq!(
        registry.listed_modules_verbose().unwrap_err(),
        IntegrityFailure::HeldModule(HeldModule_Data {
            module_identity: description.clone(),
            module_fault: ModuleFault::FrontmatterFault(FrontmatterFault::DuplicateDescription),
        })
    );
    let error = roles::compose(
        &registry,
        &data,
        &support::models(&data, "Sonnet", "sonnet"),
        &selection,
    )
    .unwrap_err();
    assert_eq!(
        error,
        Refusal::IntegrityFailure(IntegrityFailure::HeldModule(HeldModule_Data {
            module_identity: description,
            module_fault: ModuleFault::FrontmatterFault(FrontmatterFault::DuplicateKey),
        }))
    );
}

#[test]
fn role_allowlist_names_distinct_faculties_not_models() {
    let temp = tempfile::tempdir().unwrap();
    let (_, mut roles, _) = fixture(temp.path());
    let faculty = |role: &str, domain: &str| CallerFaculty {
        faculty_role: FacultyRole(role.into()),
        faculty_domain: FacultyDomain(domain.into()),
    };
    let design = faculty("Design", "System");
    roles.role_definition_vector[0].role_callers = RoleCallers::Only(vec![
        design.clone(),
        faculty("Direction", "System"),
        faculty("Design", "EthosOne"),
    ]);
    assert!(roles::validate(&roles).is_ok());
    for callers in [
        vec![design.clone(), design.clone()],
        vec![faculty("Design", "ethosOne")],
        vec![faculty("design", "System")],
    ] {
        roles.role_definition_vector[0].role_callers = RoleCallers::Only(callers);
        assert_eq!(
            roles::validate(&roles).unwrap_err(),
            RoleFault::InvalidCaller
        );
    }
}

#[test]
fn role_file_rejects_retired_selectors_at_the_datom_boundary() {
    use curriculum::generated::Roles;
    use datom_codec::{Actualizing, Budget, Potential};
    use protos::ReaderBudget;

    let budget = || Budget {
        remaining: 8192,
        reader: ReaderBudget::try_from(8192).unwrap(),
        depth: 0,
        maximum_depth: 64,
    };
    let roles_text = |description: &str, context: &str| {
        format!(
            "{{ {{ Vision model-roles Single.0 }} {{ models.datom [ Configure Models ] }} [ {{ CodexAgent [ Sol ] }} ] [ {{ worker CodexAgent ModelName.Sol High Restricted {description} [ {context} ] Inherit Any }} ] }}"
        )
    };
    assert!(
        Potential::<Roles>::from(roles_text(
            "{ Role description Single.0 }",
            "{ Role context Single.0 }"
        ))
        .actualize(&mut budget())
        .is_ok(),
        "the same file with current selectors is read"
    );
    for selector in ["Span.{ 0 1 }", "All", "all"] {
        let description = format!("{{ Role description {selector} }}");
        let context = "{ Role context Single.0 }";
        for (description, context) in [
            (description.as_str(), context),
            (context, description.as_str()),
        ] {
            assert!(
                Potential::<Roles>::from(roles_text(description, context))
                    .actualize(&mut budget())
                    .is_err(),
                "{selector}"
            );
        }
    }
}
