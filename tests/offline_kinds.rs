use curriculum::generated::{OfflineContextReply, SkillProjection};
use datom_codec::{Actualizing, Budget, Potential};
use std::{fs, path::Path, process::Command};

#[test]
fn the_offline_main_branch_reader_refuses_names_the_datom_writer_would_quote() {
    use curriculum::registry::offline::read_edition_main_branch;
    use signal_curriculum_nexus::BranchName;

    assert_eq!(
        read_edition_main_branch("EditionMainBranch.Trunk"),
        Ok(BranchName("Trunk".into()))
    );
    assert_eq!(
        read_edition_main_branch("EditionMainBranch.«a:b»"),
        Ok(BranchName("a:b".into()))
    );
    for branch in ["a;b", "Project default", " Main", "Main "] {
        assert_eq!(
            read_edition_main_branch(&format!("EditionMainBranch.«{branch}»")),
            Err(format!("invalid EditionMainBranch: {branch:?}")),
        );
    }
}

#[test]
fn offline_requests_use_the_supplied_kind_projection_and_main_branch() {
    let temp = tempfile::tempdir().unwrap();
    let kinds = temp.path().join("kinds.datom");
    let visibility = temp.path().join("legacy-harness-visibility.datom");
    let main_branch = temp.path().join("edition-main-branch.datom");
    fs::write(&main_branch, "EditionMainBranch.Trunk\n").unwrap();
    let snapshots = ["first", "second", "third"].map(|name| {
        let root = temp.path().join(name);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("modules.datom"), "[]").unwrap();
        format!("{{ {name} «{}» {} }}", root.display(), "a".repeat(40))
    });
    let snapshots = format!("{{ {} }}", snapshots.join(" "));
    let first = temp.path().join("first");
    fs::write(
        first.join("modules.datom"),
        "[ { { FieldNote focus Number.{ 1 2 3 } } «fieldnote:focus:1.2.3.md» } ]",
    )
    .unwrap();
    fs::write(
        first.join("fieldnote:focus:1.2.3.md"),
        "---\nedition: \"{ Nexus First Trunk }\"\nvisibility: legacy-harness\n---\nExample.\n",
    )
    .unwrap();
    let answer = |projection: &str, selection: &str, request: String| {
        fs::write(
            &kinds,
            format!("Kinds.[ {{ FieldNote Prompt {projection} }} ]"),
        )
        .unwrap();
        fs::write(
            &visibility,
            format!("LegacyHarnessVisibility.{{ {selection} }}"),
        )
        .unwrap();
        let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("reference");
        let output = Command::new(env!("CARGO_BIN_EXE_curriculum-context-export"))
            .arg(&kinds)
            .arg(&visibility)
            .arg(reference.join("front-matter.datom"))
            .arg(&main_branch)
            .arg(request)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Potential::<OfflineContextReply>::from(String::from_utf8(output.stdout).unwrap())
            .actualize(&mut Budget {
                remaining: 4096,
                reader: protos::ReaderBudget::try_from(4096).unwrap(),
                depth: 0,
                maximum_depth: 32,
            })
            .unwrap()
    };
    let OfflineContextReply::Inspected(modules) = answer(
        "Never",
        "visibility legacy-harness",
        format!("Inspect.{snapshots}"),
    ) else {
        panic!("expected an inventory");
    };
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].module_identity.module_kind.0, "FieldNote");
    assert_eq!(modules[0].skill_projection, SkillProjection::NotProjected);
    let resolved = |selection: &str| {
        let OfflineContextReply::Resolved(bindings) = answer(
            "LegacyHarness",
            selection,
            format!("Resolve.{{ {snapshots} [ «fieldnote:focus:1.2» ] }}"),
        ) else {
            panic!("expected a resolution");
        };
        assert_eq!(bindings.len(), 1);
        let module = &bindings[0].admitted_module;
        assert_eq!(
            module
                .module_identity
                .edition_option
                .as_ref()
                .map(|edition| edition.branch_name.0.as_str()),
            Some("Trunk")
        );
        module.skill_projection.clone()
    };
    assert_eq!(
        resolved("visibility legacy-harness"),
        SkillProjection::Projected
    );
    // The key and the word are the configured ones, not words of the code.
    assert_eq!(
        resolved("visibility harness"),
        SkillProjection::NotProjected
    );
    assert_eq!(
        resolved("exposure legacy-harness"),
        SkillProjection::NotProjected
    );
}

#[test]
fn an_unconfigured_kind_does_not_reserve_a_file_or_refuse_the_registry() {
    use curriculum::registry::{
        DeclarationFinding, SkillRegistry, offline::registry_configuration,
    };
    let temp = tempfile::tempdir().unwrap();
    let roots = ["one", "two", "three"].map(|name| temp.path().join(name));
    for root in &roots {
        fs::create_dir(root).unwrap();
        fs::write(root.join("modules.datom"), "[]").unwrap();
    }
    fs::write(
        roots[0].join("modules.datom"),
        "[ { { Retired old Single.0 } «0.md» } { { FieldNote kept Single.0 } «0.md» } ]",
    )
    .unwrap();
    fs::write(roots[0].join("0.md"), "Still here.\n").unwrap();
    let revisions = ["a", "b", "c"].map(|letter| letter.repeat(40));
    let configuration = registry_configuration(
        "Kinds.[ { FieldNote System Never } ]",
        "LegacyHarnessVisibility.{ visibility legacy-harness }",
        include_str!("../reference/front-matter.datom"),
        include_str!("../reference/edition-main-branch.datom"),
    )
    .unwrap();
    let registry =
        SkillRegistry::from_context_repositories(&roots, &revisions, &configuration).unwrap();
    let reports = registry.reports();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].name, "retired:old:0");
    assert_eq!(reports[0].finding, DeclarationFinding::UnknownKind);
    assert_eq!(registry.listed_modules().unwrap().len(), 1);
    assert!(registry.resolve_exact(&["fieldnote:kept:0".into()]).is_ok());
}
