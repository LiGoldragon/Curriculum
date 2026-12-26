//! Notions resolved and composed as knowledge, from declared sources.
#[path = "support/datom.rs"]
mod support;
use curriculum::{
    registry::{IdentityText, ModuleReferenceConversion, SkillRegistry},
    startup,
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
            "---\nedition: \"{ Nexus First Main }\"\ndependencies: [ notion:source-nexus:0 ]\n---\nHARNESS_NOTION",
        ),
    ];
    let mut declarations = String::from("[");
    for (kind, topic, versions, path, body) in sources {
        write(&roots[1], path, body);
        declarations.push_str(&format!(" {{ {{ {kind} {topic} {versions} }} {path} }}"));
    }
    declarations.push_str(" ]");
    fs::write(roots[1].join("modules.datom"), declarations).unwrap();
    let registry = SkillRegistry::from_context_repositories(
        &roots,
        &["a".repeat(40), "b".repeat(40), "c".repeat(40)],
        &support::kinds(),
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
    assert!(!composed.user_text.0.contains("{ Nexus First Main }"));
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
}
