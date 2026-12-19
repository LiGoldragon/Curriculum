// The tests that read declarations need the `datom` feature; what only they use is idle without it.
#![cfg_attr(not(feature = "datom"), allow(unused_imports, dead_code))]
mod support;
use curriculum::{
    generated::*,
    registry::{IdentityText, ModuleReferenceConversion, SkillRegistry},
    roles, startup,
};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::*;
use std::{fs, path::Path};

fn reference(text: &str) -> ModuleReference {
    text.module_reference(&support::kinds()).unwrap()
}
fn write(root: &Path, file: &str, body: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

#[cfg(feature = "datom")]
#[test]
fn notions_resolve_and_compose_as_knowledge_with_concrete_provenance() {
    let temp = tempfile::tempdir().unwrap();
    let roots = [
        temp.path().join("psyche"),
        temp.path().join("mind"),
        temp.path().join("field"),
    ];
    for root in &roots {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("modules.datom"), "[]").unwrap();
    }
    let sources = [
        ("Spirit", "core", "Single.0", "spirit/core/0.md", "SPIRIT"),
        (
            "Intent",
            "main-flow",
            "Single.0",
            "intent/main-flow/0.md",
            "INTENT",
        ),
        (
            "Vision",
            "flow-nexus",
            "Single.0",
            "vision/flow-nexus/0.md",
            "SINGLETON",
        ),
        (
            "Vision",
            "flow-nexus",
            "Number.{ 0 1 0 }",
            "vision/flow-nexus/0.1.0.md",
            "DOTTED",
        ),
        (
            "Notion",
            "source-nexus",
            "Single.0",
            "notion/source-nexus/0.md",
            "SOURCE_NOTION",
        ),
        (
            "Notion",
            "harness-nexus",
            "Single.0",
            "notion/harness-nexus/0.md",
            "---\ndependencies: [ notion:source-nexus:0 ]\n---\nHARNESS_NOTION",
        ),
    ];
    let mut declarations = String::from("[");
    for (kind, topic, versions, path, body) in sources {
        write(&roots[1], path, body);
        declarations.push_str(&format!(" {{ {{ {kind} {topic} {versions} }} «{path}» }}"));
    }
    declarations.push_str(" ]");
    fs::write(roots[1].join("modules.datom"), declarations).unwrap();
    let registry = SkillRegistry::from_context_repositories(
        &roots,
        &["a".repeat(40), "b".repeat(40), "c".repeat(40)],
        &support::kind_configuration(),
    )
    .unwrap()
    .with_front_matter(support::front_matter());
    let numeric = registry
        .resolved_sources(&["vision:flow-nexus:0".into()])
        .unwrap();
    assert_eq!(numeric.len(), 1);
    assert_eq!(
        numeric[0].module_identity.identity_text().unwrap(),
        "vision:flow-nexus:0.1.0"
    );
    let exact = registry
        .resolved_sources(&["vision:flow-nexus:0.0.0".into()])
        .unwrap();
    assert_eq!(exact.len(), 1);
    assert_eq!(
        exact[0].module_identity.identity_text().unwrap(),
        "vision:flow-nexus:0.0.0"
    );
    assert!(
        registry
            .resolved_sources(&["vision:flow-nexus:0-2".into()])
            .is_err()
    );
    let notion = registry
        .resolved_sources(&["notion:harness-nexus:0".into()])
        .unwrap();
    assert_eq!(notion.len(), 2);
    assert_eq!(
        notion[0].module_identity.module_kind,
        ModuleKind("Notion".into())
    );
    assert_eq!(notion[0].source_relative_path.0, "notion/source-nexus/0.md");
    assert_eq!(
        notion[1].source_relative_path.0,
        "notion/harness-nexus/0.md"
    );
    fs::create_dir(temp.path().join("flows")).unwrap();
    let selection = StartupSelection {
        target: Target::Codex,
        caller_faculty: CallerFaculty {
            faculty_role: FacultyRole("Code".into()),
            faculty_domain: FacultyDomain("FlowNexus".into()),
        },
        system_modules: SystemModules(vec![
            reference("spirit:core:0"),
            reference("intent:main-flow:0"),
        ]),
        user_modules: UserModules(vec![
            reference("vision:flow-nexus:0"),
            reference("vision:flow-nexus:0.0.0"),
            reference("notion:harness-nexus:0"),
        ]),
        flow_id_vector: vec![],
    };
    let composed = startup::compose(&registry, &temp.path().join("flows"), &selection).unwrap();
    assert!(!composed.system_text.0.contains("NOTION"));
    for body in ["SINGLETON", "DOTTED", "SOURCE_NOTION", "HARNESS_NOTION"] {
        assert_eq!(composed.user_text.0.matches(body).count(), 1);
    }
    for row in composed
        .context_provenance_vector
        .iter()
        .filter(|row| row.module_identity.module_kind == ModuleKind("Notion".into()))
    {
        assert_eq!(row.startup_placement, StartupPlacement::User);
        assert_eq!(row.repository_name.0, "mind-belief");
        assert_eq!(row.source_revision.0, "b".repeat(40));
        assert_eq!(
            row.source_sha256.0,
            format!(
                "{:x}",
                Sha256::digest(fs::read(roots[1].join(&row.source_relative_path.0)).unwrap())
            )
        );
    }
    let data = Roles {
        model_roles_module: ModelRolesModule(reference("vision:model-roles:0")),
        models_source: ModelsSource {
            models_file: ModelsFile("models.datom".into()),
            models_variant_vector: vec![],
        },
        surface_models_vector: vec![SurfaceModels {
            surface: Surface::CodexAgent,
            model_name_vector: vec![ModelName("Test".into())],
        }],
        role_definition_vector: vec![RoleDefinition {
            role_name: RoleName("witness".into()),
            surface: Surface::CodexAgent,
            packet_model: PacketModel::Model(ModelName("Test".into())),
            effort: Effort::Medium,
            permission: Permission::Unrestricted,
            description_module: DescriptionModule(reference("vision:flow-nexus:0.0.0")),
            context_modules: ContextModules(vec![
                reference("notion:harness-nexus:0"),
                reference("notion:source-nexus:0"),
            ]),
            role_tools: RoleTools::Explicit(vec![]),
            role_callers: RoleCallers::Any,
        }],
    };
    let models = curriculum::model_table::ModelTable::assembled(
        Ok(ModelRolesTable(vec![])),
        Ok(ConfiguredModels(vec![ConfigureModel {
            model_name: ModelName("Test".into()),
            model_id: ModelId("test".into()),
        }])),
        &data,
    );
    let role = roles::compose(
        &registry,
        &data,
        &models,
        &RoleSelection {
            role_name: RoleName("witness".into()),
            surface: Surface::CodexAgent,
        },
    )
    .unwrap();
    assert_eq!(role.context_text.0.matches("HARNESS_NOTION").count(), 1);
    assert!(role.context_text.0.contains("SOURCE_NOTION"));
}

#[test]
fn frozen_span_catalogue_refuses_without_changing_the_original_sources() {
    let base =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notions-404d40");
    let roots = ["psyche-belief", "mind-belief", "field-belief"].map(|name| base.join(name));
    let oracle = include_str!("fixtures/notions-404d40/source-oracle.tsv");
    for line in oracle.lines() {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(fs::read(base.join(columns[0]).join(columns[3])).unwrap())
            ),
            columns[4]
        );
    }
    let error = SkillRegistry::from_context_repositories(
        &roots,
        &[
            "e9fcd7253eb4a26edaa6cccd621f769c8817787d".into(),
            "2fed6dfee98b88f0e00b463917f6c15f5e669560".into(),
            "c".repeat(40),
        ],
        &support::kind_configuration(),
    )
    .unwrap_err();
    let signal_curriculum_nexus::SourceFailure::InvalidSource(failure) = error else {
        panic!("expected a catalogue refusal");
    };
    assert_eq!(
        failure.source_path.0,
        roots[0]
            .join("modules.datom")
            .canonicalize()
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn authored_harness_notion_json_renders_without_changing_its_bytes() {
    let source = include_str!("fixtures/notions-404d40/mind-belief/notion/harness-nexus/0.md");
    let body = source;
    assert!(body.contains(r#""cache_creation_input_tokens":305}}}"#));
    for target in [Target::Claude, Target::Codex, Target::Pi, Target::OpenCode] {
        assert_eq!(
            curriculum::context_render::render(&target, body).unwrap(),
            body
        );
    }
}
