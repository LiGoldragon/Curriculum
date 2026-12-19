// The tests that read declarations need the `datom` feature; what only they use is idle without it.
#![cfg_attr(not(feature = "datom"), allow(unused_imports, dead_code))]
use curriculum::registry::IdentityText;
mod support;
use curriculum::registry::ExpandsSkills;
use std::{fs, path::PathBuf};

fn roots(base: &std::path::Path) -> [PathBuf; 3] {
    let roots = [base.join("psyche"), base.join("mind"), base.join("field")];
    for root in &roots {
        fs::create_dir_all(root).unwrap();
    }
    roots
}
fn revisions() -> [String; 3] {
    ["a".repeat(40), "b".repeat(40), "c".repeat(40)]
}
fn source(root: &std::path::Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

#[cfg(feature = "datom")]
#[test]
fn source_api_exposes_registry_address_and_declared_placement() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "vision/book/0.md", "Book vision.\n");
    source(
        &r[2],
        "compensation/illustration/0.md",
        "---\ndependencies: [ vision:book:0 ]\nplacement: system\n---\nExact approved text.\n",
    );
    let registry = support::registry(&r, &revisions()).unwrap();
    let ids = vec!["compensation:illustration:0".into()];
    let resolved = registry.resolved_sources(&ids).unwrap();
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[1].repository_name.0, "field-belief");
    assert_eq!(
        resolved[1].source_relative_path.0,
        "compensation/illustration/0.md"
    );
    assert_eq!(resolved[1].source_revision.0, "c".repeat(40));
    assert_eq!(resolved[1].declared_placement.0, "system");
    assert_eq!(resolved[1].string, "Exact approved text.\n");
    assert_eq!(registry.resolve_exact(&ids).unwrap().len(), 1);
}

#[cfg(feature = "datom")]
#[test]
fn dependencies_require_explicit_three_field_ids_and_reject_duplicates() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "vision/book-making/0.md", "Book making.\n");
    source(&r[0], "spirit/core/0.md", "Core.\n");
    source(
        &r[2],
        "compensation/illustration/0.md",
        "---\ndependencies: [vision:book-making:0, spirit:core:0]\n---\nIllustrate.\n",
    );
    let registry = support::registry(&r, &revisions()).unwrap();
    let resolved = registry
        .resolved_sources(&["compensation:illustration:0".into()])
        .unwrap();
    let ids: Vec<String> = resolved
        .iter()
        .map(|module| module.module_identity.identity_text().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "vision:book-making:0.0.0",
            "spirit:core:0.0.0",
            "compensation:illustration:0.0.0"
        ]
    );

    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "spirit/core/0.md", "Core.\n");
    source(
        &r[2],
        "compensation/twice/0.md",
        "---\ndependencies: [ spirit:core:0 spirit:core:0 ]\n---\nTwice.\n",
    );
    support::refused(support::registry(&r, &revisions()));
}

#[cfg(feature = "datom")]
#[test]
fn a_missing_dependency_refuses_its_module() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(
        &r[1],
        "knowledge/missing/0.md",
        "---\ndependencies: [ knowledge:absent:0 ]\n---\nMissing.\n",
    );
    support::refused(support::registry(&r, &revisions()));
}

#[cfg(feature = "datom")]
#[test]
fn quoted_datoms_and_legacy_lists_share_selector_resolution() {
    use curriculum::registry::SkillRegistry;

    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "intent/context-kinds/1.2.0.md", "Version 1.2.0.\n");
    source(&r[0], "intent/context-kinds/1.3.0.md", "Version 1.3.0.\n");
    source(
        &r[1],
        "vision/loom/2.3.4.md",
        "---\ndependencies: [intent:context-kinds:1.2]\n---\nLegacy.\n",
    );
    source(
        &r[2],
        "knowledge/consumer/0.md",
        "---\ndependencies: [ \"{ Intent context-kinds 1 }\", \"{ Vision loom 2.3.4 }\" ]\nplacement: user\n---\nConsumer.\n",
    );
    fs::write(
        r[0].join("modules.datom"),
        "[ { { Intent context-kinds Number.{ 1 2 0 } } «intent/context-kinds/1.2.0.md» }
           { { Intent context-kinds Number.{ 1 3 0 } } «intent/context-kinds/1.3.0.md» } ]",
    )
    .unwrap();
    fs::write(
        r[1].join("modules.datom"),
        "[ { { Vision loom Number.{ 2 3 4 } } «vision/loom/2.3.4.md» } ]",
    )
    .unwrap();
    support::declare(&r[2]);
    let registry =
        SkillRegistry::from_context_repositories(&r, &revisions(), &support::kind_configuration())
            .unwrap()
            .with_front_matter(support::front_matter());
    let selected = registry
        .resolved_sources(&["knowledge:consumer:0".into()])
        .unwrap();
    let ids: Vec<_> = selected
        .iter()
        .map(|module| module.module_identity.identity_text().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "intent:context-kinds:1.3.0",
            "intent:context-kinds:1.2.0",
            "vision:loom:2.3.4",
            "knowledge:consumer:0.0.0",
        ]
    );
    assert_eq!(selected[2].string_vector, ["intent:context-kinds:1.2"]);
    assert_eq!(
        selected[3].string_vector,
        ["intent:context-kinds:1", "vision:loom:2.3.4"]
    );
    assert_eq!(selected[3].declared_placement.0, "user");
    assert_eq!(selected[3].string, "Consumer.\n");
}

#[cfg(feature = "datom")]
#[test]
fn malformed_quoted_dependencies_are_typed_source_faults() {
    use signal_curriculum_nexus::{FrontmatterFault, ModuleFault, SourceFailure, SourceFault};

    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "vision/loom/0.md", "Loom.\n");
    for value in [
        r#""{ Vision loom }""#,
        r#""{ Vision loom 0 extra }""#,
        r#""{ Unconfigured loom 0 }""#,
        r#""{ Vision loom 00 }""#,
        r#""Vision loom 0""#,
        r#""{ Vision loom 0 }"#,
        r#""{ Vision loom 0 }" "{ Vision loom 0 }""#,
        r#""{ Vision loom 0 }", '{ Vision loom 0 }'"#,
        r#""{ Vision loom 0 }", vision:loom:0"#,
        r#"vision:loom:0, "{ Vision loom 0 }""#,
        r#"{ type: vision, name: loom, version: 0 }"#,
    ] {
        source(
            &r[1],
            "knowledge/consumer/0.md",
            &format!("---\ndependencies: [{value}]\n---\nConsumer.\n"),
        );
        let fault = support::refused(support::registry(&r, &revisions()));
        let SourceFailure::InvalidSource(fault) = fault else {
            panic!("expected an authored source fault for {value}");
        };
        assert_eq!(
            fault.source_fault,
            SourceFault::Authored(ModuleFault::Frontmatter(
                FrontmatterFault::InvalidDependency
            )),
            "{value}"
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn same_subject_different_types_are_distinct() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[1], "knowledge/topic/0.md", "Knowledge.");
    source(&r[1], "inquiry/topic/0.md", "Inquiry.");
    let registry = support::registry(&r, &revisions()).unwrap();
    assert_eq!(
        registry.skill_names().unwrap(),
        vec!["inquiry:topic:0", "knowledge:topic:0"]
    );
    assert!(registry.resolve_exact(&["topic".into()]).is_err());
}

#[cfg(feature = "datom")]
#[test]
fn registry_workspace_projection_updates_plain_target_directories() {
    use curriculum::registry::workspace::WorkspaceProjector;

    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    let source_path = r[1].join("knowledge/topic/0.md");
    source(
        &r[1],
        "knowledge/topic/0.md",
        "---\ndescription: topic\nvisibility: legacy-harness\nuser-only: true\n---\nBase.\n{% if claude %}\nClaude-only.\n{% else %}\nOther.\n{% endif %}\n{% if pi %}\nPi-only.\n{% endif %}\n{% raw %}\n{% if claude %}\n{% endraw %}\n",
    );
    let workspace = temp.path().join("workspace");
    let projector = WorkspaceProjector::new(&workspace);

    let first = support::registry(&r, &revisions()).unwrap();
    let published = projector.project(&first).unwrap();
    assert_eq!(
        published.deployment_destination.0,
        fs::canonicalize(&workspace).unwrap().to_string_lossy()
    );
    assert_eq!(published.repository_revision_vector.len(), 3);
    assert_eq!(
        published.repository_revision_vector[0].repository_name.0,
        "psyche-context"
    );
    assert_eq!(
        published.repository_revision_vector[0].source_revision.0,
        revisions()[0]
    );
    assert_eq!(
        published.renderer_version.0,
        "curriculum-workspace-projector-v2"
    );
    assert_eq!(published.published_inventory_digest.0.len(), 64);
    assert_eq!(published.published_content_digest.0.len(), 64);

    assert!(
        fs::read_to_string(workspace.join(".agents/skills/knowledge:topic:0/SKILL.md"))
            .unwrap()
            .contains("Other.\n")
    );
    assert!(
        fs::read_to_string(workspace.join(".claude/skills/knowledge:topic:0/SKILL.md"))
            .unwrap()
            .contains("disable-model-invocation: true\n")
    );
    assert_eq!(
        fs::read_to_string(workspace.join(".agents/skills/knowledge:topic:0/agents/openai.yaml"))
            .unwrap(),
        "policy:\n  allow_implicit_invocation: false\n"
    );
    assert!(!workspace.join(".codex/skills").exists());
    assert!(
        fs::read_to_string(workspace.join(".opencode/skills/knowledge:topic:0/SKILL.md"))
            .unwrap()
            .starts_with("---\nname: knowledge:topic:0\n")
    );
    {
        assert!(
            workspace
                .join(".pi/skills")
                .join("knowledge:topic:0/SKILL.md")
                .is_file()
        );
    }
    assert!(
        fs::read_to_string(workspace.join(".pi/skills/knowledge:topic:0/SKILL.md"))
            .unwrap()
            .contains("Pi-only.\n")
    );
    assert!(
        fs::read_to_string(workspace.join(".pi/skills/knowledge:topic:0/SKILL.md"))
            .unwrap()
            .contains("{% if claude %}\n")
    );
    assert_eq!(
        fs::read_to_string(workspace.join("modules")).unwrap(),
        format!(
            "knowledge:topic:0 {} knowledge/topic/0.md\n",
            revisions()[1]
        )
    );

    let stale = workspace.join(".agents/skills/retired/SKILL.md");
    fs::create_dir_all(stale.parent().unwrap()).unwrap();
    fs::write(&stale, "stale").unwrap();
    let unrelated = workspace.join(".agents/skills/local/notes.txt");
    fs::create_dir_all(unrelated.parent().unwrap()).unwrap();
    fs::write(&unrelated, "preserve").unwrap();

    let duplicate = workspace.join(".codex/skills/knowledge:topic:0/SKILL.md");
    fs::create_dir_all(duplicate.parent().unwrap()).unwrap();
    fs::write(&duplicate, "prior projector copy").unwrap();
    let agents = workspace.join(".codex/agents/local.toml");
    fs::create_dir_all(agents.parent().unwrap()).unwrap();
    fs::write(&agents, "local").unwrap();
    let latest_source = "---\nvisibility: legacy-harness\n---\nLatest module text.\n";
    fs::write(&source_path, latest_source).unwrap();
    let latest = support::registry(&r, &revisions()).unwrap();
    let refreshed = projector.project(&latest).unwrap();
    assert_eq!(
        refreshed.published_inventory_digest,
        published.published_inventory_digest
    );
    assert_ne!(
        refreshed.published_content_digest,
        published.published_content_digest
    );
    assert_eq!(
        fs::read_to_string(workspace.join(".agents/skills/knowledge:topic:0/SKILL.md")).unwrap(),
        latest_source
    );
    assert!(
        fs::read_dir(workspace.join(".agents/skills/knowledge:topic:0"))
            .unwrap()
            .all(|entry| !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
    );

    assert!(!workspace.join(".codex/skills").exists());
    assert_eq!(fs::read_to_string(agents).unwrap(), "local");
    fs::write(
        &source_path,
        "---\nvisibility: start\n---\nLatest module text.\n",
    )
    .unwrap();
    let start_only = support::registry(&r, &revisions()).unwrap();
    projector.project(&start_only).unwrap();
    assert!(!workspace.join(".agents/skills/knowledge:topic:0").exists());
    assert_eq!(
        start_only
            .resolve_exact(&["knowledge:topic:0".into()])
            .unwrap()
            .len(),
        1
    );
    // A directory not named in the previous generated inventory is user-owned.
    assert_eq!(fs::read_to_string(&stale).unwrap(), "stale");
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "preserve");
    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    let linked_workspace = temp.path().join("linked-workspace");
    fs::create_dir_all(&linked_workspace).unwrap();
    std::os::unix::fs::symlink(&outside, linked_workspace.join(".agents")).unwrap();
    assert!(
        WorkspaceProjector::new(&linked_workspace)
            .write(&latest)
            .is_err()
    );
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

#[cfg(feature = "datom")]
#[test]
fn registry_projection_covers_all_module_kinds_and_harness_surfaces() {
    use curriculum::registry::workspace::WorkspaceProjector;
    use meta_signal_curriculum_nexus::Projection;
    let kinds = support::kinds();
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    for (index, kind) in kinds.iter().enumerate() {
        source(
            &r[index % 3],
            &format!(
                "{}/item-{index}/0.md",
                kind.module_kind.0.to_ascii_lowercase()
            ),
            "---\ndescription: fixture\nvisibility: legacy-harness\nuser-only: true\n---\n{% if claude %}\nclaude\n{% endif %}\n{% if codex %}\ncodex\n{% endif %}\n{% if pi %}\npi\n{% endif %}\n{% if opencode %}\nopencode\n{% endif %}\n",
        );
    }
    let registry = support::registry(&r, &revisions()).unwrap();
    let admitted_ids = registry.skill_names().unwrap();
    let expected_ids = kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| format!("{}:item-{index}:0", kind.module_kind.0.to_ascii_lowercase()))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(admitted_ids.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(
        admitted_ids
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        expected_ids
    );
    let projected = kinds
        .iter()
        .enumerate()
        .filter(|(_, row)| row.projection == Projection::LegacyHarness)
        .map(|(index, row)| format!("{}:item-{index}:0", row.module_kind.0.to_ascii_lowercase()))
        .collect::<std::collections::BTreeSet<_>>();
    let workspace = temp.path().join("workspace");
    WorkspaceProjector::new(&workspace)
        .write(&registry)
        .unwrap();
    let inventory = fs::read_to_string(workspace.join("modules")).unwrap();
    let lines = inventory.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), projected.len());
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(lines, sorted);
    for id in admitted_ids {
        if !projected.contains(&id) {
            assert!(!workspace.join(".agents/skills").join(&id).exists());
            continue;
        }
        for (surface, marker) in [
            (".claude/skills", "claude"),
            (".agents/skills", "codex"),
            (".pi/skills", "pi"),
            (".opencode/skills", "opencode"),
        ] {
            let rendered =
                fs::read_to_string(workspace.join(surface).join(&id).join("SKILL.md")).unwrap();
            assert!(rendered.contains(marker), "{surface}/{id}");
            assert!(
                !rendered.contains("{% if "),
                "unrendered directive in {surface}/{id}"
            );
        }
        {
            let surface = ".agents/skills";
            assert!(
                workspace
                    .join(surface)
                    .join(&id)
                    .join("agents/openai.yaml")
                    .is_file()
            );
        }
        assert!(
            fs::read_to_string(workspace.join(".claude/skills").join(&id).join("SKILL.md"))
                .unwrap()
                .contains("disable-model-invocation: true")
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn explicit_versions_are_distinct_and_dependencies_select_exactly_one() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    source(&r[0], "vision/topic/0.md", "Version zero.\n");
    source(&r[0], "vision/topic/12.md", "Version twelve.\n");
    source(
        &r[1],
        "knowledge/consumer/0.md",
        "---\ndependencies: [ vision:topic:0 ]\n---\nConsumer.\n",
    );
    let registry = support::registry(&r, &revisions()).unwrap();
    let selected = registry
        .resolved_sources(&["knowledge:consumer:0".into()])
        .unwrap();
    assert_eq!(
        selected
            .iter()
            .map(|m| m.module_identity.identity_text().unwrap())
            .collect::<Vec<_>>(),
        ["vision:topic:0.0.0", "knowledge:consumer:0.0.0"]
    );
    assert_eq!(selected[0].source_relative_path.0, "vision/topic/0.md");
    assert_eq!(selected[0].module_identity.module_subject.0, "topic");
    assert_eq!(
        registry.resolve_exact(&["vision:topic:12".into()]).unwrap()[0].body,
        "Version twelve.\n"
    );
    for id in [
        "vision:topic",
        "vision-topic",
        "vision:topic:1",
        "vision:topic:latest",
    ] {
        assert!(registry.resolve_exact(&[id.into()]).is_err(), "{id}");
    }
}

#[test]
fn versioned_identity_validation_has_no_implicit_or_alias_form() {
    use curriculum::registry::valid_id;
    for id in [
        "vision:topic:0",
        "knowledge:a-b:42",
        "spirit:core:1",
        "vision:topic:0.1.2",
    ] {
        assert!(valid_id(id, &support::kinds()), "{id}");
    }
    for id in [
        "vision:topic",
        "vision-topic-0",
        "vision-topic:0",
        "vision:topic:",
        "vision:topic:00",
        "vision:topic:01",
        "vision:topic:0-0",
        "vision:topic:0-1",
        "vision:topic:all",
        "vision:topic:0.1",
        "vision:topic:2-1",
        "vision:topic:00-1",
        "vision:topic:0-01",
        "vision:topic:0-1-2",
        "vision:topic:-1",
        "vision:topic:+1",
        "vision:topic:latest",
        "vision:topic:0:1",
        "vision:Topic:0",
        "vision::0",
        "unknown:topic:0",
        "vision:../topic:0",
        "vision:topic:١",
    ] {
        assert!(!valid_id(id, &support::kinds()), "{id}");
    }
}

#[cfg(feature = "datom")]
#[test]
fn dependencies_refuse_old_aliases_and_missing_versions() {
    for dependency in [
        "vision:topic:0-1",
        "vision:topic:all",
        "vision:topic",
        "vision-topic",
        "vision-topic-0",
        "vision:topic:1",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        source(&r[0], "vision/topic/0.md", "Topic.\n");
        source(
            &r[1],
            "knowledge/consumer/0.md",
            &format!("---\ndependencies: [ {dependency} ]\n---\nConsumer.\n"),
        );
        support::refused(support::registry(&r, &revisions()));
    }
}
