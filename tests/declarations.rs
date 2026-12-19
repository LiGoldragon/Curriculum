//! A source's modules are what its modules.datom declares; a file's own name
//! and folder mean nothing.
mod support;
use curriculum::registry::{IdentityText, ModuleIdentityConversion, SkillRegistry};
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

#[test]
fn malformed_typed_identity_is_refused_in_shared_codecs() {
    let malformed = signal_curriculum_nexus::ModuleIdentity {
        edition_option: None,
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
                &support::registry_configuration()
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
                &support::registry_configuration()
            )
            .is_err(),
            "{declarations:?}"
        );
    }
}
