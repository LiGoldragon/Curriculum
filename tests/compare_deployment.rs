//! The switch preflight compares the real compiler's output to a Meta read.

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const REFERENCE: &str = include_str!("../reference/edition-main-branch.datom");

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
    compare_with_reference(held, seed, REFERENCE)
}

fn compare_with_reference(held: &str, seed: &str, reference: &str) -> Output {
    let fixture = ComparisonFixture::new(held, reference);
    fixture.compile_seed(seed);
    fixture.compare()
}

struct ComparisonFixture {
    _scratch: tempfile::TempDir,
    held: PathBuf,
    seed: PathBuf,
    reference: PathBuf,
}

impl ComparisonFixture {
    fn new(held: &str, reference: &str) -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let fixture = Self {
            held: scratch.path().join("observe.datom"),
            seed: scratch.path().join("curriculum.deployment"),
            reference: scratch.path().join("edition-main-branch.datom"),
            _scratch: scratch,
        };
        fs::write(&fixture.held, held).unwrap();
        fs::write(&fixture.reference, reference).unwrap();
        fixture
    }

    fn compile_seed(&self, seed: &str) {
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
        fs::write(&self.seed, compiled.stdout).unwrap();
    }

    fn compare(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_curriculum-compare-deployment"))
            .arg(&self.held)
            .arg(&self.seed)
            .arg(&self.reference)
            .output()
            .unwrap()
    }
}

fn assert_input_refusal(result: Output, path: &Path) -> String {
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty(), "{result:?}");
    let fault = String::from_utf8(result.stderr).unwrap();
    assert!(fault.contains(path.to_str().unwrap()), "{fault}");
    fault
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
fn a_held_derived_setting_missing_from_the_seed_is_named_and_blocks() {
    for (line, report) in [
        (
            "    RefreshProgram.«/nix/store/old-refresh»\n",
            "MissingDerived.RefreshProgram\n",
        ),
        (
            "    RolesFile.Some.«/nix/store/old-roles/roles.datom»\n",
            "MissingDerived.RolesFile\n",
        ),
    ] {
        let result = compare(HELD, &SEED.replace(line, ""));
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(result.stdout, report.as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
fn derived_settings_only_in_the_seed_are_reported_without_blocking() {
    let held = HELD
        .replace("    RefreshProgram./nix/store/old-refresh\n", "")
        .replace("    RolesFile.Some./nix/store/old-roles/roles.datom\n", "");
    let result = compare(&held, SEED);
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
fn a_duplicate_seed_setting_refuses_the_comparison() {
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

#[test]
fn a_duplicate_held_setting_refuses_the_comparison() {
    let held = HELD.replace(
        "    RecordsDirectory./srv/records",
        "    RecordsDirectory./other/records\n    RecordsDirectory./srv/records",
    );
    let result = compare(&held, SEED);
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty());
    assert_eq!(
        result.stderr,
        b"held settings: duplicate setting RecordsDirectory\n"
    );
}

#[test]
fn an_undecodable_or_unwrapped_held_read_refuses_and_names_the_file() {
    for held in ["garbage ][", SEED] {
        let fixture = ComparisonFixture::new(held, REFERENCE);
        fixture.compile_seed(SEED);
        assert_input_refusal(fixture.compare(), &fixture.held);
    }
}

#[test]
fn a_configured_held_reply_refuses_and_names_the_file() {
    let fixture = ComparisonFixture::new("Configured.{ RolesFile.None 10 Ready }", REFERENCE);
    fixture.compile_seed(SEED);
    let fault = assert_input_refusal(fixture.compare(), &fixture.held);
    assert!(
        fault.ends_with(": expected a Meta Observed reply\n"),
        "{fault}"
    );
}

#[test]
fn a_missing_held_read_refuses_and_names_the_file() {
    let fixture = ComparisonFixture::new(HELD, REFERENCE);
    fixture.compile_seed(SEED);
    fs::remove_file(&fixture.held).unwrap();
    assert_input_refusal(fixture.compare(), &fixture.held);
}

#[test]
fn a_missing_or_wrong_reference_refuses_and_names_the_file() {
    let fixture = ComparisonFixture::new(HELD, REFERENCE);
    fixture.compile_seed(SEED);
    fs::remove_file(&fixture.reference).unwrap();
    assert_input_refusal(fixture.compare(), &fixture.reference);

    fs::write(&fixture.reference, "FrontMatter.[]").unwrap();
    let fault = assert_input_refusal(fixture.compare(), &fixture.reference);
    assert!(
        fault.ends_with(": expected the EditionMainBranch setting\n"),
        "{fault}"
    );
}

#[test]
fn an_absent_or_unreadable_seed_refuses_and_names_the_file() {
    let fixture = ComparisonFixture::new(HELD, REFERENCE);
    assert_input_refusal(fixture.compare(), &fixture.seed);
    // A directory cannot be read as the seed file, even by a privileged user.
    fs::create_dir(&fixture.seed).unwrap();
    assert_input_refusal(fixture.compare(), &fixture.seed);
}
