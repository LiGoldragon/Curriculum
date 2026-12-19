//! A source's modules are what its modules.datom declares; a file's own name
//! and folder mean nothing.
// The tests that read declarations need the `datom` feature; what only they use is idle without it.
#![cfg_attr(not(feature = "datom"), allow(unused_imports, dead_code))]
mod support;
use curriculum::registry::{DeclarationFinding, ExpandsSkills, SkillRegistry};
use curriculum::registry::{IdentityText, ModuleIdentityConversion};
use signal_curriculum_nexus::{
    DescriptionFault, FrontmatterFault, HeldModule_Data, IntegrityFailure, MisnamedFile_Data,
    ModuleFault, ModuleFile, ModuleSelector, SharedSourceFile_Data, SourceFailure, SourceFault,
};
use std::{fs, path::Path, path::PathBuf};

fn roots(base: &Path) -> [PathBuf; 3] {
    let roots = [base.join("psyche"), base.join("mind"), base.join("field")];
    for root in &roots {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("modules.datom"), "[]\n").unwrap();
    }
    roots
}
fn revisions() -> [String; 3] {
    ["a".repeat(40), "b".repeat(40), "c".repeat(40)]
}
fn file(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
fn declare(root: &Path, declarations: &str) {
    fs::write(root.join("modules.datom"), declarations).unwrap();
}
/// The failure that names the module at `identity` and the fault found in it.
fn held(identity: &str, fault: ModuleFault) -> IntegrityFailure {
    IntegrityFailure::HeldModule(HeldModule_Data {
        module_identity: identity.module_identity(&support::kinds()).unwrap(),
        module_fault: fault,
    })
}
/// The fault of a source whose failure names one path, which ends as `path` does.
fn invalid_source(failure: SourceFailure, path: &str) -> SourceFault {
    let SourceFailure::InvalidSource(failure) = failure else {
        panic!("expected an invalid source, found {failure:?}");
    };
    assert!(
        Path::new(&failure.source_path.0).ends_with(path),
        "{}",
        failure.source_path.0
    );
    failure.source_fault
}
fn read(roots: &[PathBuf; 3]) -> SkillRegistry {
    SkillRegistry::from_context_repositories(roots, &revisions(), &support::kind_configuration())
        .unwrap()
}

#[cfg(feature = "datom")]
#[test]
fn empty_registry_has_empty_default_and_verbose_inventory() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    let registry = read(&r);
    assert!(registry.listed_modules().unwrap().is_empty());
    assert!(registry.listed_modules_verbose().unwrap().is_empty());
}

#[cfg(feature = "datom")]
#[test]
fn listing_is_unique_typed_and_verbose_is_opt_in() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "authored/0.md", "Plain body.\n");
    file(&r[0], "authored/0.2.0.md", "Dotted body.\n");
    declare(
        &r[0],
        "[ { { Vision topic Single.0 } «authored/0.md» } { { Vision topic Number.{ 0 2 0 } } «authored/0.2.0.md» } ]\n",
    );
    let registry = read(&r);
    let listed = registry.listed_modules().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(
        listed[0].module_identity.identity_text().unwrap(),
        "vision:topic:0.0.0"
    );
    assert!(listed[0].module_file.0.starts_with('/'));
    let verbose = registry.listed_modules_verbose().unwrap();
    assert_eq!(verbose[0].description_text.0, "");
}

#[cfg(feature = "datom")]
#[test]
fn verbose_listing_decodes_authored_description_scalars() {
    for (frontmatter, expected) in [
        ("description: plain text\n", "plain text"),
        ("description: plain # comment\n", "plain"),
        ("description: plain#literal\n", "plain#literal"),
        (
            "description: first\n  continued # comment\n  final\n",
            "first continued final",
        ),
        (
            "description: \"quoted: value # literal\"\n",
            "quoted: value # literal",
        ),
        (
            "description: 'author''s: value # literal'\n",
            "author's: value # literal",
        ),
        ("description: \"quoted\" # comment\n", "quoted"),
        ("description: ''\n", ""),
        ("description: \"\"\n", ""),
        (
            r#"description: "line\n\t\"quote\"\\slash\/\x41\u03bb\U0001f600"
"#,
            "line\n\t\"quote\"\\slash/Aλ😀",
        ),
        ("description: \"λ😀\"\n", "λ😀"),
        (
            r"description: 'literal\backslash'
",
            r"literal\backslash",
        ),
        ("description: ''''\n", "'"),
        ("description: 'a''''b'\n", "a''b"),
        (
            "description: first\n\n  # comment\n  final\n",
            "first final",
        ),
        ("description: plain: value\n", "plain: value"),
        (
            r#"description: "\0\a\b\v\f\r\e\ \N\_\L\P"
"#,
            "\0\u{7}\u{8}\u{b}\u{c}\r\u{1b} \u{85}\u{a0}\u{2028}\u{2029}",
        ),
        // Exact authored scalars from Psyche faf30d66c36f919242f1cbf9aaf4c5195271b5f7.
        (
            "description: \"The system context of every main flow: composed into its SYSTEM by the launcher, never loaded as a skill.\"\n",
            "The system context of every main flow: composed into its SYSTEM by the launcher, never loaded as a skill.",
        ),
        (
            "description: \"The cluster's own Git server is set up or changed.\"\n",
            "The cluster's own Git server is set up or changed.",
        ),
        (
            "description: \"Nix builds are made, kept or collected.\"\n",
            "Nix builds are made, kept or collected.",
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        file(
            &r[0],
            "vision/topic/0.md",
            &format!("---\n{frontmatter}---\nBody.\n"),
        );
        declare(
            &r[0],
            "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]\n",
        );
        let registry = read(&r);
        assert_eq!(registry.listed_modules().unwrap().len(), 1);
        assert_eq!(
            registry.listed_modules_verbose().unwrap()[0]
                .description_text
                .0,
            expected,
            "{frontmatter}"
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn verbose_listing_refuses_ambiguous_or_malformed_description_scalars() {
    let frontmatter = |fault| ModuleFault::Frontmatter(fault);
    let description = |fault| ModuleFault::Description(fault);
    for (frontmatter_text, fault) in [
        (
            "description: first\ndescription: second\n",
            frontmatter(FrontmatterFault::DuplicateDescription),
        ),
        (
            " description: indented\n",
            frontmatter(FrontmatterFault::OrphanContinuation),
        ),
        (
            "description: [collection]\n",
            description(DescriptionFault::BlockOrCollection),
        ),
        (
            "description: {mapping: value}\n",
            description(DescriptionFault::BlockOrCollection),
        ),
        (
            "description: \"unterminated\n",
            description(DescriptionFault::UnterminatedQuote),
        ),
        (
            "description: 'unterminated\n",
            description(DescriptionFault::UnterminatedQuote),
        ),
        (
            "description: \"quoted\" trailing\n",
            description(DescriptionFault::TrailingTokens),
        ),
        (
            "description: 'quoted' trailing\n",
            description(DescriptionFault::TrailingTokens),
        ),
        (
            "description: \"quoted\"#unseparated\n",
            description(DescriptionFault::TrailingTokens),
        ),
        (
            "description: \"quoted\"\n  continued\n",
            description(DescriptionFault::ContinuedQuote),
        ),
        (
            "description: 'quoted'\n  continued\n",
            description(DescriptionFault::ContinuedQuote),
        ),
        (
            "description: '''\n",
            description(DescriptionFault::UnterminatedQuote),
        ),
        (
            r#"description: "invalid\xGG"
"#,
            description(DescriptionFault::InvalidUnicodeEscape),
        ),
        (
            r#"description: "invalid\q"
"#,
            description(DescriptionFault::UnsupportedEscape),
        ),
        (
            r#"description: "invalid\x0"
"#,
            description(DescriptionFault::InvalidUnicodeEscape),
        ),
        (
            r#"description: "invalid\uD800"
"#,
            description(DescriptionFault::InvalidUnicodeScalar),
        ),
        (
            r#"description: "invalid\U00110000"
"#,
            description(DescriptionFault::InvalidUnicodeScalar),
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        file(
            &r[0],
            "vision/topic/0.md",
            &format!("---\n{frontmatter_text}---\nBody.\n"),
        );
        declare(
            &r[0],
            "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]\n",
        );
        let registry = read(&r);
        assert!(registry.listed_modules().is_ok());
        assert_eq!(
            registry.listed_modules_verbose().unwrap_err(),
            held("vision:topic:0", fault),
            "{frontmatter_text}"
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn verbose_decodes_empty_and_populated_block_scalar_indicators_and_modifiers() {
    for indicator in [
        ">", "|", ">-", ">+", "|-", "|+", ">2", "|2", ">2-", ">-2", "|2+", "|+2",
    ] {
        for continuation in ["", "  content\n"] {
            let temp = tempfile::tempdir().unwrap();
            let r = roots(temp.path());
            file(
                &r[0],
                "vision/topic/0.md",
                &format!("---\ndescription: {indicator}\n{continuation}---\nBody.\n"),
            );
            declare(
                &r[0],
                "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]\n",
            );
            let registry = read(&r);
            let listed = registry.listed_modules().unwrap();
            assert_eq!(listed.len(), 1);
            assert_eq!(
                listed[0].module_identity.identity_text().unwrap(),
                "vision:topic:0.0.0"
            );
            assert!(listed[0].module_file.0.ends_with("vision/topic/0.md"));
            let expected = if continuation.is_empty() {
                ""
            } else if indicator.contains('-') {
                "content"
            } else {
                "content\n"
            };
            assert_eq!(
                registry.listed_modules_verbose().unwrap()[0]
                    .description_text
                    .0,
                expected,
                "{indicator}"
            );
        }
    }
}

#[cfg(feature = "datom")]
#[test]
fn verbose_continuations_follow_the_owning_key_and_preserve_plain_description() {
    for (header, expected) in [
        ("# comment\ndescription:   plain text  \n\n", "plain text"),
        ("description:\n", ""),
        (
            "dependencies: []\n  unrelated continuation\ndescription: plain\n",
            "plain",
        ),
        (
            "description: plain\ndependencies: []\n  unrelated continuation\n",
            "plain",
        ),
        ("dependencies: []\n  description: >-\n", ""),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        file(
            &r[0],
            "vision/topic/0.md",
            &format!("---\n{header}---\nBody.\n"),
        );
        declare(
            &r[0],
            "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]\n",
        );
        let registry = read(&r);
        assert_eq!(registry.listed_modules().unwrap().len(), 1);
        assert_eq!(
            registry.listed_modules_verbose().unwrap()[0]
                .description_text
                .0,
            expected
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn listing_refuses_source_drift_and_read_failure() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "vision/topic/0.md", "Body.\n");
    declare(
        &r[0],
        "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]\n",
    );
    let registry = read(&r);
    file(&r[0], "vision/topic/0.md", "Changed.\n");
    assert_eq!(
        registry.listed_modules().unwrap_err(),
        held("vision:topic:0", ModuleFault::SourceChanged)
    );
    fs::remove_file(r[0].join("vision/topic/0.md")).unwrap();
    let IntegrityFailure::HeldModule(failure) = registry.listed_modules_verbose().unwrap_err()
    else {
        panic!("expected the fault of a held module");
    };
    assert_eq!(
        failure.module_identity,
        "vision:topic:0".module_identity(&support::kinds()).unwrap()
    );
    assert!(matches!(failure.module_fault, ModuleFault::Unreadable(_)));
}

#[test]
fn malformed_typed_identity_is_refused_in_shared_codecs() {
    let malformed = signal_curriculum_nexus::ModuleIdentity {
        module_kind: signal_curriculum_nexus::ModuleKind("Vision".into()),
        module_subject: signal_curriculum_nexus::ModuleSubject("Bad Topic".into()),
        number: signal_curriculum_nexus::Number {
            version: signal_curriculum_nexus::Version(-1),
            subversion: signal_curriculum_nexus::Subversion(0),
            revision: signal_curriculum_nexus::Revision(0),
        },
    };
    assert!(malformed.identity_text().is_none());
    assert!(
        "vision:topic:1-1"
            .module_identity(&support::kinds())
            .is_none()
    );
    assert!(
        "unknown:topic:0"
            .module_identity(&support::kinds())
            .is_none()
    );
}

#[cfg(feature = "datom")]
#[test]
fn the_declaration_names_the_module_from_kind_topic_and_version_file_name() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "anywhere/0.md", "Core.\n");
    file(&r[0], "spirit/core/0.md", "Never declared.\n");
    declare(&r[0], "[ { { Spirit core Single.0 } «anywhere/0.md» } ]\n");
    let registry = read(&r);
    assert_eq!(registry.skill_names().unwrap(), ["spirit:core:0"]);
    let resolved = registry
        .resolved_sources(&["spirit:core:0".into()])
        .unwrap();
    assert_eq!(resolved[0].string, "Core.\n");
    assert_eq!(resolved[0].source_relative_path.0, "anywhere/0.md");
    assert!(registry.reports().is_empty());
}

#[cfg(feature = "datom")]
#[test]
fn numeric_binding_selects_one_concrete_source_and_does_not_scan_range_files() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "singles/1.md", "One.\n");
    file(&r[0], "dotted/1.2.0.md", "Newer.\n");
    file(&r[0], "spans/0-1.md", "Not declared.\n");
    declare(
        &r[0],
        "[ { { Vision ethos Single.1 } «singles/1.md» }
             { { Vision ethos Number.{ 1 2 0 } } «dotted/1.2.0.md» } ]",
    );
    let registry = read(&r);
    let selected = registry
        .resolved_exact_sources(&["vision:ethos:1".into()])
        .unwrap();
    let [source] = selected.as_slice() else {
        panic!("expected one source")
    };
    assert_eq!(
        source.module_identity.identity_text().unwrap(),
        "vision:ethos:1.2.0"
    );
    assert_eq!(source.source_relative_path.0, "dotted/1.2.0.md");
    assert!(
        registry
            .resolved_exact_sources(&["vision:ethos:0-1".into()])
            .is_err()
    );
}

#[cfg(feature = "datom")]
#[test]
fn duplicate_identity_refuses_instead_of_keeping_one() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "first/0.1.0.md", "First.\n");
    file(&r[2], "second/0.1.0.md", "Second.\n");
    declare(
        &r[0],
        "[ { { Knowledge topic Number.{ 0 1 0 } } «first/0.1.0.md» } ]\n",
    );
    declare(
        &r[2],
        "[ { { Knowledge topic Number.{ 0 1 0 } } «second/0.1.0.md» } ]\n",
    );
    assert_eq!(
        SkillRegistry::from_context_repositories(&r, &revisions(), &support::kind_configuration())
            .unwrap_err(),
        SourceFailure::DuplicateModule(
            "knowledge:topic:0.1.0"
                .module_identity(&support::kinds())
                .unwrap()
        )
    );
}

#[cfg(feature = "datom")]
#[test]
fn declarations_that_cannot_be_placed_are_reported_and_leave_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[1], "kept/0.md", "Kept.\n");
    file(&r[1], "upper/0.md", "Upper.\n");
    fs::write(temp.path().join("0.md"), "Outside.\n").unwrap();
    fs::create_dir_all(r[1].join("linked")).unwrap();
    std::os::unix::fs::symlink(temp.path().join("0.md"), r[1].join("linked/0.md")).unwrap();
    declare(
        &r[1],
        "[ { { Knowledge kept Single.0 } «kept/0.md» }
  { { Knowledge absent Single.0 } «absent/0.md» }
  { { Knowledge linked Single.0 } «linked/0.md» }
  { { Knowledge escaping Single.0 } «../0.md» }
  { { Knowledge Upper Single.0 } «upper/0.md» } ]\n",
    );
    let registry = read(&r);
    assert_eq!(registry.skill_names().unwrap(), ["knowledge:kept:0"]);
    let reported: Vec<_> = registry
        .reports()
        .iter()
        .map(|report| (report.name.as_str(), report.finding.clone()))
        .collect();
    assert_eq!(
        reported,
        [
            (
                "knowledge:absent:0",
                DeclarationFinding::Absent("absent/0.md".into())
            ),
            (
                "knowledge:linked:0",
                DeclarationFinding::Unplaceable("linked/0.md".into())
            ),
            (
                "knowledge:escaping:0",
                DeclarationFinding::Unplaceable("../0.md".into())
            ),
            ("knowledge:Upper:0", DeclarationFinding::InvalidName),
        ]
    );
}

#[test]
fn removed_and_reference_only_declaration_forms_refuse_even_with_present_files() {
    for (version, file_name) in [
        ("Span.{ 0 1 }", "0-1.md"),
        ("All", "all.md"),
        ("all", "all.md"),
        ("Pair.{ 0 1 }", "0.1.md"),
        ("Exact.{ 0 1 0 }", "0.1.0.md"),
        ("Triple.{ 0 1 0 }", "0.1.0.md"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        file(&r[0], file_name, "Present.\n");
        declare(
            &r[0],
            &format!("[ {{ {{ Vision legacy {version} }} «{file_name}» }} ]"),
        );
        assert!(
            SkillRegistry::from_context_repositories(
                &r,
                &revisions(),
                &support::kind_configuration()
            )
            .is_err(),
            "{version}"
        );
    }
}

#[test]
fn a_source_without_readable_declarations_refuses() {
    for declarations in [
        None,
        Some("{ not a vector }\n"),
        Some("[ { Unknown topic Single.0 «x.md» } ]\n"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        match declarations {
            None => fs::remove_file(r[2].join("modules.datom")).unwrap(),
            Some(text) => declare(&r[2], text),
        }
        assert!(
            SkillRegistry::from_context_repositories(
                &r,
                &revisions(),
                &support::kind_configuration()
            )
            .is_err(),
            "{declarations:?}"
        );
    }
}

#[cfg(feature = "datom")]
#[test]
fn declaration_version_must_equal_its_file_name() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "range/0.2.0.md", "Range.\n");
    declare(
        &r[0],
        "[ { { Vision range Number.{ 0 1 0 } } «range/0.2.0.md» } ]\n",
    );
    let error = support::refused(SkillRegistry::from_context_repositories(
        &r,
        &revisions(),
        &support::kind_configuration(),
    ));
    assert_eq!(
        invalid_source(error, "psyche/modules.datom"),
        SourceFault::MisnamedFile(MisnamedFile_Data {
            module_selector: ModuleSelector("vision:range:0.1.0".into()),
            module_file: ModuleFile("range/0.2.0.md".into()),
        })
    );
}

#[cfg(feature = "datom")]
#[test]
fn declarations_cannot_share_one_source_file() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "shared/0.md", "Shared.\n");
    declare(
        &r[0],
        "[ { { Vision first Single.0 } «shared/0.md» }
  { { Vision second Single.0 } «shared/0.md» } ]\n",
    );
    let error =
        SkillRegistry::from_context_repositories(&r, &revisions(), &support::kind_configuration())
            .unwrap_err();
    assert_eq!(
        invalid_source(error, "psyche/modules.datom"),
        SourceFault::SharedSourceFile(SharedSourceFile_Data {
            first_module_selector: ModuleSelector("vision:first:0".into()),
            second_module_selector: ModuleSelector("vision:second:0".into()),
        })
    );
}

/// One bad row, of a kind in no row of the table, a misnamed file, or a
/// dependency that cannot close, leaves out its own module and those that
/// depend on it; every other module is still held.
#[cfg(feature = "datom")]
#[test]
fn a_bad_module_is_left_out_and_the_rest_is_held() {
    let temp = tempfile::tempdir().unwrap();
    let r = roots(temp.path());
    file(&r[0], "healthy/0.md", "Healthy.\n");
    file(&r[0], "misnamed/0.md", "Misnamed.\n");
    file(
        &r[0],
        "consumer/0.md",
        "---\ndependencies: [ \"{ Unconfigured topic 0 }\" ]\n---\nConsumer.\n",
    );
    file(
        &r[0],
        "chained/0.md",
        "---\ndependencies: [ vision:consumer:0 ]\n---\nChained.\n",
    );
    file(&r[2], "unknown/0.md", "Unknown.\n");
    declare(
        &r[0],
        "[ { { Vision healthy Single.0 } «healthy/0.md» }
  { { Vision misnamed Single.1 } «misnamed/0.md» }
  { { Vision consumer Single.0 } «consumer/0.md» }
  { { Vision chained Single.0 } «chained/0.md» } ]\n",
    );
    declare(
        &r[2],
        "[ { { Unconfigured topic Single.0 } «unknown/0.md» } ]\n",
    );
    let registry =
        SkillRegistry::from_context_repositories(&r, &revisions(), &support::kind_configuration())
            .unwrap();
    let left_out: Vec<_> = registry
        .reports()
        .iter()
        .map(|report| report.name.as_str())
        .collect();
    assert_eq!(
        left_out,
        [
            "unconfigured:topic:0",
            "vision:misnamed:1",
            "vision:consumer:0",
            "vision:chained:0"
        ]
    );
    assert!(matches!(
        registry.reports()[3].finding,
        DeclarationFinding::Refused(SourceFailure::UnheldDependency(_))
    ));
    assert_eq!(
        registry
            .resolved_sources(&["vision:healthy:0".into()])
            .unwrap()[0]
            .source_relative_path
            .0,
        "healthy/0.md"
    );
    assert!(
        registry
            .resolved_sources(&["vision:chained:0".into()])
            .is_err()
    );
}

#[cfg(feature = "datom")]
#[test]
fn dependencies_naming_the_actual_point_are_cycles() {
    for (versions, identity, path) in [
        ("Single.1", "vision:topic:1", "topic/1.md"),
        ("Number.{ 0 2 0 }", "vision:topic:0.2.0", "topic/0.2.0.md"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let r = roots(temp.path());
        file(
            &r[0],
            path,
            &format!("---\ndependencies: [ {identity} ]\n---\nSelf.\n"),
        );
        declare(
            &r[0],
            &format!("[ {{ {{ Vision topic {versions} }} «{path}» }} ]\n"),
        );
        assert_eq!(
            support::refused(SkillRegistry::from_context_repositories(
                &r,
                &revisions(),
                &support::kind_configuration()
            )),
            SourceFailure::DependencyCycle(identity.module_identity(&support::kinds()).unwrap())
        );
    }
}
