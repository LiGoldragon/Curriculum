//! The registry layout, read from declarations: the source API, dependency
//! forms, projection and explicit versions.
use curriculum::registry::IdentityText;
#[path = "support/registry.rs"]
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
        "[ { { Intent context-kinds Number.{ 1 2 0 } } intent/context-kinds/1.2.0.md }
           { { Intent context-kinds Number.{ 1 3 0 } } intent/context-kinds/1.3.0.md } ]",
    )
    .unwrap();
    fs::write(
        r[1].join("modules.datom"),
        "[ { { Vision loom Number.{ 2 3 4 } } vision/loom/2.3.4.md } ]",
    )
    .unwrap();
    support::declare(&r[2]);
    let registry = SkillRegistry::from_context_repositories(&r, &revisions(), &support::kinds())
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
            SourceFault::ModuleFault(ModuleFault::FrontmatterFault(
                FrontmatterFault::InvalidDependency
            )),
            "{value}"
        );
    }
}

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
