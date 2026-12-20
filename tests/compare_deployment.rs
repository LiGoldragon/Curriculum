//! The switch preflight compares the real compiler's output to a Meta read.

use std::{
    fs,
    io::Write as _,
    process::{Command, Output, Stdio},
};

const HELD: &str = "Observed.{ 81 [
    PsycheRepository./srv/psyche
    MindContext.«/srv/mind data»
    FieldContext./srv/field
    RefreshProgram./nix/store/old-refresh
    RecordsDirectory./srv/records
    RolesFile.Some./nix/store/old-roles/roles.datom
    FrontMatter.[ { topic SingleLine AnyValue } ]
    Kinds.[ { Intent System Never } ]
    LegacyHarnessVisibility.{ visibility legacy-harness }
] Ready }";

const SEED: &str = "[
    EditionMainBranch.Main
    Kinds.[ { Intent System Never } ]
    FieldContext.«/srv/field»
    MindContext.«/srv/mind data»
    RecordsDirectory.«/srv/records»
    FrontMatter.[ { topic SingleLine AnyValue } ]
    PsycheRepository.«/srv/psyche»
    LegacyHarnessVisibility.{ visibility legacy-harness }
    RefreshProgram.«/nix/store/old-refresh»
    RolesFile.Some.«/nix/store/old-roles/roles.datom»
]";

fn compare(held: &str, seed: &str) -> Output {
    compare_with_reference(
        held,
        seed,
        include_str!("../reference/edition-main-branch.datom"),
    )
}

fn compare_with_reference(held: &str, seed: &str, reference: &str) -> Output {
    let scratch = tempfile::tempdir().unwrap();
    let held_path = scratch.path().join("observe.datom");
    let deployment = scratch.path().join("curriculum.deployment");
    let branch = scratch.path().join("edition-main-branch.datom");
    fs::write(&held_path, held).unwrap();
    fs::write(&branch, reference).unwrap();
    let mut compiler = Command::new(env!("CARGO_BIN_EXE_curriculum-compile-deployment"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    compiler
        .stdin
        .take()
        .unwrap()
        .write_all(seed.as_bytes())
        .unwrap();
    let compiled = compiler.wait_with_output().unwrap();
    assert!(compiled.status.success(), "{compiled:?}");
    fs::write(&deployment, compiled.stdout).unwrap();
    Command::new(env!("CARGO_BIN_EXE_curriculum-compare-deployment"))
        .arg(held_path)
        .arg(deployment)
        .arg(branch)
        .output()
        .unwrap()
}

#[test]
fn equivalent_settings_ignore_order_quoting_and_the_observe_wrapper() {
    let result = compare(HELD, SEED);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stdout.is_empty());
    assert!(result.stderr.is_empty());
}

#[test]
fn an_unheld_edition_branch_comes_from_the_reference() {
    let seed = SEED.replace("EditionMainBranch.Main", "EditionMainBranch.Trunk");
    let result = compare_with_reference(HELD, &seed, "EditionMainBranch.Trunk");
    assert!(result.status.success(), "{result:?}");
    assert!(result.stdout.is_empty());
    assert!(result.stderr.is_empty());
}

#[test]
fn a_held_edition_branch_wins_over_the_reference() {
    let held = HELD.replace("] Ready }", "    EditionMainBranch.Trunk\n] Ready }");
    let result = compare(&held, SEED);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(result.stdout, b"Authored.EditionMainBranch\n");
    assert!(result.stderr.is_empty());
}

#[test]
fn changes_to_both_derived_store_paths_are_reported_without_blocking() {
    let seed = SEED
        .replace("old-refresh", "new-refresh")
        .replace("old-roles", "new-roles");
    let result = compare(HELD, &seed);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        result.stdout,
        b"Derived.RefreshProgram\nDerived.RolesFile\n"
    );
    assert!(result.stderr.is_empty());
}

#[test]
fn all_authored_differences_are_named_and_block_even_beside_a_derived_change() {
    let held = HELD.replace("    Kinds.[ { Intent System Never } ]\n", "");
    let seed = SEED
        .replace("    FieldContext.«/srv/field»\n", "")
        .replace("topic SingleLine", "topic Continued")
        .replace("EditionMainBranch.Main", "EditionMainBranch.Trunk")
        .replace("old-refresh", "new-refresh");
    let result = compare(&held, &seed);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(
        result.stdout,
        b"Authored.EditionMainBranch\nAuthored.FieldContext\nAuthored.FrontMatter\nAuthored.Kinds\nDerived.RefreshProgram\n"
    );
    assert!(result.stderr.is_empty());
}

#[test]
fn duplicate_settings_cannot_prove_order_independent_equality() {
    let seed = SEED.replace(
        "    PsycheRepository.«/srv/psyche»",
        "    PsycheRepository.«/somewhere-else»\n    PsycheRepository.«/srv/psyche»",
    );
    let result = compare(HELD, &seed);
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty());
    assert_eq!(
        result.stderr,
        b"Home seed: duplicate setting PsycheRepository\n"
    );
}
