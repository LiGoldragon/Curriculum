//! What the registry holds of three repositories, what it leaves out, and
//! what it says of it.
mod support;
use curriculum::kinds::Selector as _;
use signal_curriculum_nexus::*;
use std::fs;
use support::{Place, answer, reference};

/// The names of the modules that are listed.
fn listed(place: &Place) -> Vec<String> {
    let modules = place.registry().modules().into_iter();
    modules
        .map(|module| module.module_identity.selector().0)
        .collect()
}

/// The names of the modules a reference gives, in their order.
fn given(place: &Place, selector: &str) -> Result<Vec<String>, Refusal> {
    let modules = answer(
        place
            .curriculum()
            .resolve_skills(&vec![reference(selector)]),
    )?;
    Ok(modules
        .into_iter()
        .map(|identity| identity.selector().0)
        .collect())
}

/// What is wrong with the module a reference selects, and the file named.
fn fault(place: &Place, selector: &str) -> (String, SourceFault) {
    match given(place, selector) {
        Err(Refusal::IntegrityFailure(IntegrityFailure::SourceFailure(
            SourceFailure::InvalidSource(failure),
        ))) => {
            let root = place.path("").display().to_string();
            let file = failure.source_path.0.strip_prefix(&root).unwrap();
            (file.to_owned(), failure.source_fault)
        }
        other => panic!("expected a source at fault, found {other:?}"),
    }
}

fn front_matter_fault(place: &Place, selector: &str) -> FrontmatterFault {
    match fault(place, selector).1 {
        SourceFault::ModuleFault(ModuleFault::FrontmatterFault(fault)) => fault,
        other => panic!("expected front matter at fault, found {other:?}"),
    }
}

#[test]
fn a_reference_gives_the_newest_module_that_has_its_numbers() {
    let place = Place::holding(&[
        ("psyche/vision/loom/0.9.0.md", "---\n---\nNine.\n"),
        ("mind/vision/loom/0.10.0.md", "---\n---\nTen.\n"),
        ("mind/vision/loom/0.10.2.md", "---\n---\nTen, mended.\n"),
        ("psyche/vision/loom/1.0.0.md", "---\n---\nOne.\n"),
        ("psyche/intent/loom/0.11.0.md", "---\n---\nAnother kind.\n"),
    ]);
    for (selector, name) in [
        ("vision:loom:0", "vision:loom:0.10.2"),
        ("vision:loom:0.9", "vision:loom:0.9.0"),
        ("vision:loom:0.10.0", "vision:loom:0.10.0"),
        ("vision:loom:1", "vision:loom:1.0.0"),
    ] {
        assert_eq!(given(&place, selector), Ok(vec![name.into()]), "{selector}");
    }
    for selector in ["vision:loom:2", "vision:loom:0.10.1", "vision:absent:0"] {
        assert_eq!(
            given(&place, selector),
            Err(Refusal::UnknownModule(reference(selector)))
        );
    }
}

#[test]
fn each_module_is_listed_with_its_file_and_its_description() {
    assert_eq!(listed(&Place::holding(&[])), Vec::<String>::new());
    let place = Place::holding(&[
        (
            "psyche/vision/loom/0.1.0.md",
            "---\ndescription: \"How it is \\\"woven\\\".\"\n---\n\nWeave.\n",
        ),
        ("field/state/hosts/0.1.0.md", "---\n---\nHosts.\n"),
    ]);
    let modules = place.registry().modules_verbose();
    assert_eq!(
        modules
            .iter()
            .map(|entry| (
                entry.module.module_file.0.as_str(),
                entry.description_text.0.as_str()
            ))
            .collect::<Vec<_>>(),
        [
            (
                place.path("field/state/hosts/0.1.0.md").to_str().unwrap(),
                ""
            ),
            (
                place.path("psyche/vision/loom/0.1.0.md").to_str().unwrap(),
                "How it is \"woven\"."
            ),
        ]
    );
    let source = &place
        .curriculum()
        .resolve_sources(&vec![reference("vision:loom:0")])
        .unwrap()[0];
    assert_eq!(source.string, "\nWeave.\n");
    assert_eq!(source.repository_name.0, "psyche");
    assert_eq!(source.source_revision.0, "a".repeat(40));
    assert_eq!(source.source_relative_path.0, "vision/loom/0.1.0.md");
    assert_eq!(source.body_sha256.0, support::digest("\nWeave.\n"));
}

#[test]
fn a_module_comes_after_all_it_depends_on() {
    let place = Place::holding(&[
        (
            "psyche/vision/top/0.1.0.md",
            "---\ndependencies: [ \"{ Vision middle 0 }\", \"{ Intent base 0.1 }\" ]\n---\nTop.\n",
        ),
        (
            "mind/vision/middle/0.1.0.md",
            "---\ndependencies: [intent:base:0, intent:other:0.1.0 intent:base:0]\n---\nMiddle.\n",
        ),
        ("psyche/intent/base/0.1.0.md", "---\n---\nBase.\n"),
        (
            "psyche/intent/other/0.1.0.md",
            "---\ndescription: Nothing\n  is under it.\ndependencies:\n  []\n---\nOther.\n",
        ),
    ]);
    assert_eq!(
        given(&place, "vision:top:0").unwrap(),
        [
            "intent:base:0.1.0",
            "intent:other:0.1.0",
            "vision:middle:0.1.0",
            "vision:top:0.1.0"
        ]
    );
    let other = &place.registry().modules_verbose()[1];
    assert_eq!(other.description_text.0, "Nothing is under it.");
}

#[test]
fn a_module_whose_dependencies_cannot_be_given_is_left_out() {
    let place = Place::holding(&[
        (
            "psyche/vision/top/0.1.0.md",
            "---\ndependencies: [vision:absent:0]\n---\nTop.\n",
        ),
        (
            "psyche/vision/one/0.1.0.md",
            "---\ndependencies: [vision:two:0]\n---\nOne.\n",
        ),
        (
            "psyche/vision/two/0.1.0.md",
            "---\ndependencies: [vision:one:0]\n---\nTwo.\n",
        ),
        ("psyche/vision/well/0.1.0.md", "---\n---\nWell.\n"),
    ]);
    let identity = |name: &str| ModuleIdentity {
        module_kind: ModuleKind("Vision".into()),
        module_subject: ModuleSubject(name.into()),
        number: Number {
            version: Version(0),
            subversion: Subversion(1),
            revision: Revision(0),
        },
    };
    for (selector, failure) in [
        (
            "vision:top:0",
            SourceFailure::UnheldDependency(UnheldDependency_Data {
                module_identity: identity("top"),
                module_selector: ModuleSelector("vision:absent:0".into()),
            }),
        ),
        (
            "vision:one:0",
            SourceFailure::DependencyCycle(identity("one")),
        ),
    ] {
        assert_eq!(
            given(&place, selector),
            Err(Refusal::IntegrityFailure(IntegrityFailure::SourceFailure(
                failure
            )))
        );
    }
    assert_eq!(listed(&place), ["vision:well:0.1.0"]);
    assert_eq!(place.registry().left_out().len(), 3);
}

#[test]
fn a_file_at_fault_leaves_out_its_module_alone_and_no_older_one_is_given_for_it() {
    let place = Place::holding(&[
        ("psyche/vision/loom/0.1.0.md", "---\n---\nLoom.\n"),
        ("psyche/vision/loom/0.2.0.md", "---\n---\nLoom.\n"),
        ("mind/notion/well/0.1.0.md", "---\n---\nWell.\n"),
    ]);
    let left_out = |file: &str, expected: &str| {
        let (named, fault) = fault(&place, "vision:loom:0");
        assert_eq!(named, file);
        assert_eq!(listed(&place), ["notion:well:0.1.0", "vision:loom:0.1.0"]);
        let [said] = &place.registry().left_out()[..] else {
            panic!("one module is left out");
        };
        assert!(said.starts_with("vision:loom:0.2.0 is left out: InvalidSource."));
        assert!(said.contains(expected), "{said}");
        fault
    };
    let loom = "psyche/vision/loom/0.2.0.md";
    for headless in [
        "---\ndescription: open\n",
        "Loom.\n",
        "\n---\ndescription: late\n---\nLoom.\n",
        "\u{feff}---\ndescription: marked\n---\nLoom.\n",
        "--- \ndescription: spaced\n---\nLoom.\n",
    ] {
        place.write(loom, headless);
        assert_eq!(
            left_out(loom, "Unterminated"),
            SourceFault::ModuleFault(ModuleFault::FrontmatterFault(
                FrontmatterFault::Unterminated
            )),
            "{headless}"
        );
    }
    place.write(loom, "---\ndescription: \"open\n---\nLoom.\n");
    assert_eq!(
        left_out(loom, "UnterminatedQuote"),
        SourceFault::ModuleFault(ModuleFault::DescriptionFault(
            DescriptionFault::UnterminatedQuote
        ))
    );
    fs::write(place.path(loom), b"\xff\n").unwrap();
    left_out(loom, "Unreadable");
    fs::remove_file(place.path(loom)).unwrap();
    left_out(loom, "Unreadable");
    let declarations = "psyche/modules.datom";
    place.write(
        declarations,
        "[ { { Vision loom Number.{ 0 1 0 } } vision/loom/0.1.0.md } \
           { { Vision loom Number.{ 0 2 0 } } vision/loom/0.1.0.md } ]",
    );
    assert!(matches!(
        left_out(declarations, "MisnamedFile"),
        SourceFault::MisnamedFile(_)
    ));
}

#[test]
fn a_module_declared_twice_is_given_from_neither_place() {
    let place = Place::holding(&[
        ("psyche/vision/loom/0.1.0.md", "---\n---\nPsyche's.\n"),
        ("mind/vision/loom/0.1.0.md", "---\n---\nMind's.\n"),
        ("mind/vision/well/0.1.0.md", "---\n---\nWell.\n"),
    ]);
    assert!(matches!(
        given(&place, "vision:loom:0"),
        Err(Refusal::IntegrityFailure(IntegrityFailure::SourceFailure(
            SourceFailure::DuplicateModule(_)
        )))
    ));
    assert_eq!(listed(&place), ["vision:well:0.1.0"]);
}

#[test]
fn a_module_of_a_kind_that_is_not_in_the_table_is_refused_by_its_fault() {
    let place = Place::holding(&[("psyche/vision/loom/0.1.0.md", "---\n---\nLoom.\n")]);
    place.write(
        "mind/modules.datom",
        "[ { { Dream loom Number.{ 0 1 0 } } vision/loom/0.1.0.md } ]",
    );
    assert_eq!(listed(&place), ["vision:loom:0.1.0"]);
    let dream = ModuleReference {
        module_kind: ModuleKind("Dream".into()),
        ..reference("vision:loom:0")
    };
    assert_eq!(
        answer(place.curriculum().resolve_skills(&vec![dream])),
        Err(Refusal::IntegrityFailure(IntegrityFailure::SourceFailure(
            SourceFailure::InvalidSource(InvalidSource_Data {
                source_path: SourcePath(place.path("mind/modules.datom").display().to_string()),
                source_fault: SourceFault::DeclarationsUnsupported,
            })
        )))
    );
}

#[test]
fn front_matter_reads_keys_and_values() {
    let place = Place::holding(&[("psyche/vision/loom/0.1.0.md", "---\n---\nLoom.\n")]);
    let write = |header: &str| {
        place.write(
            "psyche/vision/loom/0.1.0.md",
            &format!("---\n{header}---\nLoom.\n"),
        );
    };
    for header in [
        "",
        "\n",
        "nobody: knows\n  what: this is\nedition: anything\n",
        "description: It's plain: \"so\" # and whole\n",
    ] {
        write(header);
        assert_eq!(
            given(&place, "vision:loom:0"),
            Ok(vec!["vision:loom:0.1.0".into()]),
            "{header}"
        );
    }
    for (header, expected) in [
        ("no value\n", FrontmatterFault::UnsupportedSyntax),
        ("domain: one\ndomain: two\n", FrontmatterFault::DuplicateKey),
        ("  one\n", FrontmatterFault::OrphanContinuation),
        (
            "dependencies: vision:other:0\n",
            FrontmatterFault::DependenciesNotList,
        ),
        (
            "dependencies: [vision:other]\n",
            FrontmatterFault::InvalidDependency,
        ),
        (
            "dependencies: [\"{ Vision other 0\"]\n",
            FrontmatterFault::InvalidDependency,
        ),
        (
            "dependencies: [vision:other:00]\n",
            FrontmatterFault::InvalidDependency,
        ),
    ] {
        write(header);
        assert_eq!(
            front_matter_fault(&place, "vision:loom:0"),
            expected,
            "{header}"
        );
    }
    place.write("psyche/vision/loom/0.1.0.md", "---\n---\n\n");
    assert_eq!(
        front_matter_fault(&place, "vision:loom:0"),
        FrontmatterFault::EmptyBody
    );
}

#[test]
fn the_registry_reads_a_domain_branch_a_universal_module_and_a_legacy_edition() {
    let place = Place::holding(&[
        (
            "psyche/vision/sandbox/0.1.0.md",
            "---\ndomain: Protos\ndomain-branch: Sandbox\n---\nSandbox body.\n",
        ),
        (
            "psyche/vision/other/0.1.0.md",
            "---\ndomain: Protos # on a proposal\ndomain-branch: AnotherName # a branch\n---\nOther body.\n",
        ),
        (
            "mind/vision/universal/0.1.0.md",
            "---\ndomain: Protos\n---\nUniversal body.\n",
        ),
        (
            "field/vision/legacy/0.1.0.md",
            "---\nedition: \"{ Protos Second Main }\"\n---\nLegacy body.\n",
        ),
    ]);
    let registry = place.registry();
    for (subject, branch, body) in [
        ("sandbox", Some("Sandbox"), "Sandbox body.\n"),
        ("other", Some("AnotherName"), "Other body.\n"),
        ("universal", None, "Universal body.\n"),
    ] {
        let entry = registry
            .resolve(&reference(&format!("vision:{subject}:0")))
            .unwrap();
        let domain = entry.domain.as_ref().unwrap();
        assert_eq!(domain.name, "Protos");
        assert_eq!(domain.branch.as_deref(), branch);
        assert_eq!(entry.legacy_edition, None);
        assert_eq!(entry.module.string, body);
    }
    let legacy = registry.resolve(&reference("vision:legacy:0")).unwrap();
    assert_eq!(legacy.domain, None);
    assert_eq!(
        legacy.legacy_edition.as_deref(),
        Some("\"{ Protos Second Main }\"")
    );
    assert_eq!(legacy.module.string, "Legacy body.\n");
}

#[test]
fn the_registry_reads_exceptions_to_all_roles() {
    let place = Place::holding(&[
        (
            "psyche/intent/with-exceptions/0.1.0.md",
            "---\nroles: All # every thread but these\nexcept: [\n  Composition, Exchange ] # excluded\n---\nBody.\n",
        ),
        (
            "psyche/intent/no-exceptions/0.1.0.md",
            "---\nroles: All\n---\nBody.\n",
        ),
        (
            "psyche/intent/named-roles/0.1.0.md",
            "---\nroles: [Design]\n---\nBody.\n",
        ),
    ]);
    let registry = place.registry();
    let entry = |name| registry.resolve(&reference(name)).unwrap();
    let excluded = entry("intent:with-exceptions:0");
    assert_eq!(
        excluded.all_roles.as_ref().unwrap().except,
        ["Composition", "Exchange"]
    );
    assert_eq!(excluded.module.string, "Body.\n");
    assert!(
        entry("intent:no-exceptions:0")
            .all_roles
            .as_ref()
            .unwrap()
            .except
            .is_empty()
    );
    assert_eq!(entry("intent:named-roles:0").all_roles, None);
}

#[test]
fn a_description_is_plain_or_quoted_on_one_line() {
    let place = Place::holding(&[("psyche/vision/loom/0.1.0.md", "---\n---\nLoom.\n")]);
    for (written, read) in [
        ("plain", Ok("plain")),
        ("'it''s'", Ok("it's")),
        ("\"a \\\\ b\"", Ok("a \\ b")),
        ("\"\"", Ok("")),
        ("\"a\\n\"", Err(DescriptionFault::UnsupportedEscape)),
        ("\"a\" b", Err(DescriptionFault::TrailingTokens)),
        ("'a' b", Err(DescriptionFault::TrailingTokens)),
        ("|-", Err(DescriptionFault::BlockOrCollection)),
        ("\"a\\", Err(DescriptionFault::UnterminatedEscape)),
    ] {
        place.write(
            "psyche/vision/loom/0.1.0.md",
            &format!("---\ndescription: {written}\n---\nLoom.\n"),
        );
        match read {
            Ok(text) => assert_eq!(
                place.registry().modules_verbose()[0].description_text.0,
                text
            ),
            Err(expected) => assert_eq!(
                fault(&place, "vision:loom:0").1,
                SourceFault::ModuleFault(ModuleFault::DescriptionFault(expected)),
                "{written}"
            ),
        }
    }
}

#[test]
fn a_file_may_be_in_a_directory_of_its_kind_or_named_with_it() {
    let place = Place::holding(&[]);
    for (file, named) in [
        ("vision/loom/0.1.0.md", true),
        ("vision/loom_0.1.0.md", true),
        ("vision:loom:0.1.0.md", false),
        ("vision/other/0.1.0.md", false),
        ("vision/loom/0.1.md", false),
    ] {
        place.write(&format!("psyche/{file}"), "---\n---\nLoom.\n");
        place.write(
            "psyche/modules.datom",
            &format!("[ {{ {{ Vision loom Number.{{ 0 1 0 }} }} {file} }} ]"),
        );
        if named {
            assert_eq!(
                given(&place, "vision:loom:0"),
                Ok(vec!["vision:loom:0.1.0".into()]),
                "{file}"
            );
        } else {
            assert!(matches!(
                fault(&place, "vision:loom:0").1,
                SourceFault::MisnamedFile(_)
            ));
        }
    }
}

#[test]
fn a_repository_that_cannot_be_read_is_refused_by_its_file() {
    let place = Place::holding(&[]);
    let refused = |file: &str| match place.sources().standing() {
        Err(SourceFailure::InvalidSource(failure)) => {
            assert!(
                failure.source_path.0.ends_with(file),
                "{}",
                failure.source_path.0
            );
            failure.source_fault
        }
        other => panic!("expected {file} to be refused, found {other:?}"),
    };
    place.write("mind/modules.datom", "{ not a vector }");
    assert!(matches!(
        refused("mind/modules.datom"),
        SourceFault::DeclarationsUnparsable(_)
    ));
    fs::remove_file(place.path("mind/modules.datom")).unwrap();
    assert!(matches!(
        refused("mind/modules.datom"),
        SourceFault::Unreadable(_)
    ));
    fs::remove_file(place.path("mind/.git/HEAD")).unwrap();
    assert!(matches!(
        refused("mind/.git/HEAD"),
        SourceFault::Unreadable(_)
    ));
    place.write("mind/.git/HEAD", "ref: refs/heads/main\n");
    place.write("mind/.git/packed-refs", "0123 refs/heads/mainly\n");
    assert_eq!(refused("mind"), SourceFault::UnbornBranch);
}

#[test]
fn a_module_says_the_commit_its_repository_stands_at() {
    let place = Place::holding(&[("mind/vision/loom/0.1.0.md", "---\n---\nLoom.\n")]);
    let revision = || {
        place
            .curriculum()
            .resolve_sources(&vec![reference("vision:loom:0")])
            .unwrap()[0]
            .source_revision
            .0
            .clone()
    };
    place.write("mind/.git/HEAD", "ref: refs/heads/main\n");
    place.write(
        "mind/.git/packed-refs",
        "# pack-refs with: peeled fully-peeled sorted\n0123 refs/heads/main\n^4567\n",
    );
    assert_eq!(revision(), "0123");
    place.write("mind/.git/refs/heads/main", "89ab\n");
    assert_eq!(revision(), "89ab");
}
