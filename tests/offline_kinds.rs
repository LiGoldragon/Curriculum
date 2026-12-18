#![cfg(feature = "datom")]

use curriculum::generated::{OfflineContextReply, SkillProjection};
use datom_codec::{Actualizing, Budget, Potential};
use std::{fs, process::Command};

#[test]
fn offline_requests_use_the_supplied_kind_name_and_projection() {
    let temp = tempfile::tempdir().unwrap();
    let kinds = temp.path().join("kinds.datom");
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
        "---\nvisibility: skill\n---\nExample.\n",
    )
    .unwrap();
    let answer = |projection: &str, request: String| {
        fs::write(
            &kinds,
            format!("Kinds.[ {{ FieldNote Prompt {projection} }} ]"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_curriculum-context-export"))
            .arg(&kinds)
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
    let OfflineContextReply::Inspected(modules) = answer("Never", format!("Inspect.{snapshots}"))
    else {
        panic!("expected an inventory");
    };
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].module_identity.module_kind.0, "FieldNote");
    assert_eq!(modules[0].skill_projection, SkillProjection::NotProjected);
    let OfflineContextReply::Resolved(bindings) = answer(
        "Skill",
        format!("Resolve.{{ {snapshots} [ «fieldnote:focus:1.2» ] }}"),
    ) else {
        panic!("expected a resolution");
    };
    assert_eq!(bindings.len(), 1);
    assert_eq!(
        bindings[0].admitted_module.skill_projection,
        SkillProjection::Projected
    );
}

#[test]
fn an_unconfigured_kind_does_not_reserve_a_file_or_refuse_the_registry() {
    use curriculum::registry::{DeclarationFinding, SkillRegistry, offline::read_kinds};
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
    let kinds = read_kinds("Kinds.[ { FieldNote System Never } ]").unwrap();
    let registry = SkillRegistry::from_context_repositories(&roots, &revisions, &kinds).unwrap();
    let reports = registry.reports();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].name, "retired:old:0");
    assert_eq!(reports[0].finding, DeclarationFinding::InvalidName);
    assert_eq!(registry.listed_modules().unwrap().len(), 1);
    assert!(registry.resolve_exact(&["fieldnote:kept:0".into()]).is_ok());
}
