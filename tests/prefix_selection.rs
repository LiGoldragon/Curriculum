#![cfg(feature = "datom")]

mod support;

use curriculum::registry::{
    ExpandsSkills, IdentityText, ModuleIdentityConversion, ModuleReferenceConversion,
    ReferenceText, SkillRegistry,
};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    ModuleSelector, Refusal, RequestFault, SourceFailure, UnheldDependency_Data,
};
use std::{fs, path::PathBuf};

struct Corpus {
    _directory: tempfile::TempDir,
    roots: [PathBuf; 3],
}

impl Corpus {
    fn with(rows: &[(&str, &str, &str)]) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let roots = ["psyche", "mind", "field"].map(|x| directory.path().join(x));
        for root in &roots {
            fs::create_dir(root).unwrap();
            fs::write(root.join("modules.datom"), "[]").unwrap();
        }
        let mut declarations = String::from("[");
        for (fields, path, body) in rows {
            let source = roots[0].join(path);
            fs::create_dir_all(source.parent().unwrap()).unwrap();
            fs::write(source, body).unwrap();
            declarations.push_str(&format!(" {{ {{ {fields} }} «{path}» }}"));
        }
        declarations.push(']');
        fs::write(roots[0].join("modules.datom"), declarations).unwrap();
        Self {
            _directory: directory,
            roots,
        }
    }

    fn read(&self, revision: &str) -> Result<SkillRegistry, SourceFailure> {
        SkillRegistry::from_context_repositories(
            &self.roots,
            &[revision.repeat(40), "b".repeat(40), "c".repeat(40)],
            &support::kind_configuration(),
        )
    }
}

fn names(registry: &SkillRegistry, binding: &str) -> Vec<String> {
    registry
        .expand_skills(&[binding.into()])
        .unwrap()
        .into_iter()
        .map(|row| row.name)
        .collect()
}

fn unspellable(registry: &SkillRegistry, binding: &str) {
    assert_eq!(
        registry.expand_skills(&[binding.into()]).unwrap_err(),
        Refusal::InvalidRequest(RequestFault::InvalidSelector(ModuleSelector(
            binding.into()
        )))
    );
}

fn missing(registry: &SkillRegistry, binding: &str) {
    assert_eq!(
        registry.expand_skills(&[binding.into()]).unwrap_err(),
        Refusal::UnknownModule(binding.module_reference(&support::kinds()).unwrap())
    );
}

#[test]
fn approved_prefixes_select_only_the_newest_point() {
    let corpus = Corpus::with(&[
        ("Vision topic Number.{ 0 3 2 }", "a/0.3.2.md", "0.3.2\n"),
        ("Vision topic Number.{ 0 4 0 }", "b/0.4.0.md", "0.4.0\n"),
        ("Vision topic Number.{ 0 3 1 }", "c/0.3.1.md", "0.3.1\n"),
        (
            "Vision topic Number.{ 1 9 9 }",
            "f/1.9.9.md",
            "Other version\n",
        ),
        (
            "Knowledge topic Number.{ 0 9 9 }",
            "g/0.9.9.md",
            "Other kind\n",
        ),
        (
            "Vision other Number.{ 0 9 9 }",
            "h/0.9.9.md",
            "Other topic\n",
        ),
    ]);
    let registry = corpus.read("a").unwrap();
    assert_eq!(names(&registry, "vision:topic:0"), ["vision:topic:0.4.0"]);
    assert_eq!(names(&registry, "vision:topic:0.3"), ["vision:topic:0.3.2"]);
    assert_eq!(
        names(&registry, "vision:topic:0.3.1"),
        ["vision:topic:0.3.1"]
    );
    for id in ["vision:topic:0.3.0", "vision:topic:0.5"] {
        missing(&registry, id);
    }
    for id in ["vision:topic:0-1", "vision:topic:0-2", "vision:topic:all"] {
        unspellable(&registry, id);
    }
}

#[test]
fn newest_compares_numbers_not_their_spelling() {
    let corpus = Corpus::with(&[
        ("Vision topic Number.{ 0 9 99 }", "m/0.9.99.md", "Older\n"),
        ("Vision topic Number.{ 0 10 9 }", "n/0.10.9.md", "Older\n"),
        (
            "Vision topic Number.{ 0 10 10 }",
            "o/0.10.10.md",
            "Newest\n",
        ),
    ]);
    let registry = corpus.read("a").unwrap();
    for reference in ["vision:topic:0", "vision:topic:0.10"] {
        assert_eq!(names(&registry, reference), ["vision:topic:0.10.10"]);
    }
}

#[test]
fn exact_replay_keeps_the_point_while_a_short_reference_refreshes() {
    let legacy = ("Vision topic Single.0", "old/0.md", "Legacy\n");
    let original = ("Vision topic Number.{ 0 3 1 }", "a/0.3.1.md", "Original\n");
    let later = ("Vision topic Number.{ 0 3 2 }", "b/0.3.2.md", "Later\n");
    let first = Corpus::with(&[legacy, original]);
    let second = Corpus::with(&[legacy, original, later]);
    let first = first.read("a").unwrap();
    let second = second.read("d").unwrap();
    let resolve = |registry: &SkillRegistry, id: &str| {
        let mut result = registry.resolved_sources(&[id.into()]).unwrap();
        assert_eq!(result.len(), 1);
        result.pop().unwrap()
    };
    let before = resolve(&first, "vision:topic:0.3");
    let exact = before.module_identity.identity_text().unwrap();
    assert_eq!(exact, "vision:topic:0.3.1");
    let after = resolve(&second, "vision:topic:0.3");
    assert_eq!(
        after.module_identity.identity_text().unwrap(),
        "vision:topic:0.3.2"
    );
    assert_eq!(before.source_revision.0, "a".repeat(40));
    assert_eq!(after.source_revision.0, "d".repeat(40));
    assert_ne!(before.source_sha256, after.source_sha256);
    let replay = resolve(&second, &exact);
    assert_eq!(replay.module_identity, before.module_identity);
    assert_eq!(replay.source_sha256, before.source_sha256);
    let legacy = resolve(&second, "vision:topic:0.0.0");
    assert_eq!(
        legacy.module_identity.identity_text().unwrap(),
        "vision:topic:0.0.0"
    );
    assert_eq!(legacy.source_relative_path.0, "old/0.md");
    assert_eq!(
        legacy.source_sha256.0,
        format!("{:x}", Sha256::digest("Legacy\n"))
    );
}

#[test]
fn every_actual_entry_is_checked_even_when_the_prefix_selects_a_newer_sibling() {
    let newer = ("Vision topic Number.{ 0 3 1 }", "a/0.3.1.md", "Newer\n");
    for (binding, expected) in [
        (
            "vision:absent:0.3",
            SourceFailure::UnheldDependency(UnheldDependency_Data {
                module_identity: "vision:topic:0".module_identity(&support::kinds()).unwrap(),
                module_selector: ModuleSelector("vision:absent:0.3".into()),
            }),
        ),
        (
            "vision:topic:0.0.0",
            SourceFailure::DependencyCycle(
                "vision:topic:0".module_identity(&support::kinds()).unwrap(),
            ),
        ),
    ] {
        let body = format!("---\ndependencies: [{binding}]\n---\nOlder\n");
        let corpus = Corpus::with(&[("Vision topic Single.0", "b/0.md", &body), newer]);
        assert_eq!(support::refused(corpus.read("a")), expected);
    }
}

#[test]
fn only_a_reference_can_have_two_components() {
    let pair = "vision:topic:0.3";
    assert_eq!(
        pair.module_reference(&support::kinds())
            .unwrap()
            .reference_text()
            .unwrap(),
        pair
    );
    assert!(pair.module_identity(&support::kinds()).is_none());
    for malformed in [
        "00.3",
        "0.03",
        "0.",
        "0.-3",
        "0.3-1.4",
        "0.9223372036854775808",
    ] {
        assert!(
            format!("vision:topic:{malformed}")
                .module_reference(&support::kinds())
                .is_err()
        );
    }
}

#[test]
fn legacy_and_explicit_zero_suffix_cannot_both_be_admitted_in_either_order() {
    let legacy = ("Vision topic Single.0", "a/0.md", "Legacy.\n");
    let explicit = ("Vision topic Number.{ 0 0 0 }", "b/0.0.0.md", "Explicit.\n");
    for (rows, duplicate) in [
        ([legacy, explicit], "vision:topic:0.0.0"),
        ([explicit, legacy], "vision:topic:0"),
    ] {
        assert_eq!(
            Corpus::with(&rows).read("a").unwrap_err(),
            SourceFailure::DuplicateModule(duplicate.module_identity(&support::kinds()).unwrap())
        );
    }
}
