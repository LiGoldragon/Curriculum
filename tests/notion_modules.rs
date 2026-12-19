mod support;
use curriculum::registry::SkillRegistry;
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::*;
use std::fs;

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
        &support::registry_configuration(),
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
