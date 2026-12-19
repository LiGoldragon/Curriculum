//! The fixtures read the reference tables as plain text, so that no feature
//! is needed to name a module. These hold that reading to the crate's own
//! readers, so the two cannot drift apart.
mod support;

use curriculum::registry::offline::{
    read_edition_main_branch, read_kinds, read_legacy_harness_visibility,
};
use signal_curriculum_nexus::BranchName;

#[test]
fn the_fixture_kind_table_is_the_reference_table_as_the_crate_reads_it() {
    let read = read_kinds(include_str!("../reference/kinds.datom")).unwrap();
    assert_eq!(support::kinds(), read);
}

#[test]
fn the_fixture_visibility_is_the_reference_visibility_as_the_crate_reads_it() {
    let read = read_legacy_harness_visibility(include_str!(
        "../reference/legacy-harness-visibility.datom"
    ))
    .unwrap();
    assert_eq!(support::legacy_harness_visibility(), read);
}

#[test]
fn the_reference_main_branch_is_a_configured_branch_name() {
    let read =
        read_edition_main_branch(include_str!("../reference/edition-main-branch.datom")).unwrap();
    assert_eq!(read, BranchName("Main".into()));
}
