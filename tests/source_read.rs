//! A registry refused at its sources, each by the fault of the source: the
//! refresh program, the Git revision, the roots, their declarations and the
//! modules they declare.
mod support;
use curriculum::{
    emission::{RefreshOutcome, RefreshProgram},
    emitting::Carried,
    registry::{SkillRegistry, SourceConfiguration},
};
use nexus::{Rejection, Unobserved};
use signal_curriculum_nexus::{Diagnostic, SourceFailure, SourceFault};
use std::{
    fs,
    path::{Path, PathBuf},
};

const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
const PROGRAM: &str = "/refresh";

/// A translator that answers every refresh with one outcome, or leaves it
/// unobserved one way.
struct Answering(Result<RefreshOutcome, Unobserved>);

impl Carried<Answering> for RefreshProgram {
    type Outcome = RefreshOutcome;

    fn carried(&self, translator: &Answering) -> Result<RefreshOutcome, Unobserved> {
        translator.0.clone()
    }
}

struct Sources {
    directory: tempfile::TempDir,
    roots: [PathBuf; 3],
}

impl Sources {
    /// Three roots, each at a Git revision and declaring nothing.
    fn empty() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let roots = ["psyche", "mind", "field"].map(|name| directory.path().join(name));
        for root in &roots {
            fs::create_dir_all(root.join(".git")).unwrap();
            fs::write(root.join(".git/HEAD"), format!("{REVISION}\n")).unwrap();
            fs::write(root.join("modules.datom"), "[]").unwrap();
        }
        Self { directory, roots }
    }

    fn read(
        &self,
        refresh: Result<RefreshOutcome, Unobserved>,
    ) -> Result<SkillRegistry, SourceFailure> {
        SourceConfiguration {
            roots: self.roots.clone(),
            refresh_program: RefreshProgram(PROGRAM.into()),
            kind_configuration: support::kind_configuration(),
        }
        .read(&Answering(refresh))
    }

    /// The registry as the sources stand, their refresh program succeeding.
    fn refreshed(&self) -> Result<SkillRegistry, SourceFailure> {
        self.read(Ok(RefreshOutcome::Refreshed))
    }
}

#[cfg(feature = "datom")]
impl Sources {
    fn declare(&self, declarations: &str, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = self.roots[0].join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fs::write(self.roots[0].join("modules.datom"), declarations).unwrap();
    }
}

/// The fault of a source that failed at the path, which ends as `path` does.
fn fault_at(failure: SourceFailure, path: &Path) -> SourceFault {
    let SourceFailure::InvalidSource(failure) = failure else {
        panic!("expected an invalid source, found {failure:?}");
    };
    assert!(
        Path::new(&failure.source_path.0).ends_with(path),
        "{} does not end as {}",
        failure.source_path.0,
        path.display()
    );
    failure.source_fault
}

#[test]
fn a_refresh_that_failed_did_not_start_or_went_unobserved_refuses_at_the_program() {
    let sources = Sources::empty();
    let program = Path::new(PROGRAM);
    assert_eq!(
        fault_at(
            sources.read(Ok(RefreshOutcome::Failed)).err().unwrap(),
            program
        ),
        SourceFault::RefreshFailed
    );
    assert_eq!(
        fault_at(
            sources
                .read(Ok(RefreshOutcome::Unstarted("absent".into())))
                .err()
                .unwrap(),
            program
        ),
        SourceFault::RefreshUnstartable(Diagnostic("absent".into()))
    );
    for unobserved in [
        Unobserved::Unsubmitted,
        Unobserved::Rejected(Rejection::Unadmitted),
        Unobserved::Rejected(Rejection::Undecodable),
        Unobserved::Unanswered,
    ] {
        assert_eq!(
            fault_at(
                sources.read(Err(unobserved.clone())).err().unwrap(),
                program
            ),
            SourceFault::RefreshUnobserved(unobserved)
        );
    }
}

#[test]
fn a_git_revision_that_cannot_be_read_names_the_fault_of_the_repository() {
    let sources = Sources::empty();
    let root = &sources.roots[0];
    let head = root.join(".git/HEAD");
    let refuse =
        |sources: &Sources, path: &Path| fault_at(sources.refreshed().err().unwrap(), path);

    fs::remove_file(&head).unwrap();
    assert!(matches!(
        refuse(&sources, Path::new("psyche/.git/HEAD")),
        SourceFault::Unreadable(Diagnostic(_))
    ));

    fs::write(&head, "ref: refs/tags/v1\n").unwrap();
    assert_eq!(
        refuse(&sources, Path::new("psyche")),
        SourceFault::DetachedHead
    );

    fs::write(&head, "ref: refs/heads/main\n").unwrap();
    assert!(matches!(
        refuse(&sources, Path::new("psyche/.git/packed-refs")),
        SourceFault::Unreadable(Diagnostic(_))
    ));

    fs::write(root.join(".git/packed-refs"), "# pack-refs\n").unwrap();
    assert_eq!(
        refuse(&sources, Path::new("psyche")),
        SourceFault::UnbornBranch
    );

    fs::create_dir_all(root.join(".git/refs/heads")).unwrap();
    fs::write(root.join(".git/refs/heads/main"), "not a revision\n").unwrap();
    assert_eq!(
        refuse(&sources, Path::new("psyche")),
        SourceFault::InvalidRevision
    );

    fs::remove_file(root.join(".git/refs/heads/main")).unwrap();
    fs::create_dir(root.join(".git/refs/heads/main")).unwrap();
    assert!(matches!(
        refuse(&sources, Path::new("psyche/.git/refs/heads/main")),
        SourceFault::Unreadable(Diagnostic(_))
    ));
}

#[test]
fn roots_that_overlap_or_cannot_be_resolved_are_refused_by_the_root() {
    let sources = Sources::empty();
    let revisions = [
        REVISION.to_owned(),
        REVISION.to_owned(),
        REVISION.to_owned(),
    ];
    let nested = sources.roots[0].join("nested");
    fs::create_dir_all(&nested).unwrap();
    let roots = [sources.roots[0].clone(), nested, sources.roots[2].clone()];
    assert_eq!(
        fault_at(
            SkillRegistry::from_context_repositories(
                &roots,
                &revisions,
                &support::kind_configuration()
            )
            .err()
            .unwrap(),
            Path::new("psyche")
        ),
        SourceFault::OverlappingRoots
    );

    let roots = [
        sources.roots[0].clone(),
        sources.directory.path().join("absent"),
        sources.roots[2].clone(),
    ];
    assert!(matches!(
        fault_at(
            SkillRegistry::from_context_repositories(
                &roots,
                &revisions,
                &support::kind_configuration()
            )
            .err()
            .unwrap(),
            Path::new("absent")
        ),
        SourceFault::Unreadable(Diagnostic(_))
    ));

    let revisions = ["abc".to_owned(), REVISION.to_owned(), REVISION.to_owned()];
    assert_eq!(
        fault_at(
            SkillRegistry::from_context_repositories(
                &sources.roots,
                &revisions,
                &support::kind_configuration()
            )
            .err()
            .unwrap(),
            Path::new("psyche")
        ),
        SourceFault::InvalidRevision
    );
}

#[cfg(not(feature = "datom"))]
#[test]
fn a_build_without_the_datom_feature_cannot_read_declarations() {
    let sources = Sources::empty();
    assert_eq!(
        fault_at(
            sources.refreshed().err().unwrap(),
            Path::new("psyche/modules.datom")
        ),
        SourceFault::DeclarationsUnsupported
    );
}

#[cfg(feature = "datom")]
mod declared {
    use super::*;
    use signal_curriculum_nexus::{FrontmatterFault, ModuleFault};

    #[test]
    fn declarations_that_are_missing_not_a_file_or_not_datom_are_refused_by_the_file() {
        let sources = Sources::empty();
        assert!(sources.refreshed().is_ok());
        let declarations = sources.roots[0].join("modules.datom");

        fs::remove_file(&declarations).unwrap();
        assert!(matches!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::Unreadable(Diagnostic(_))
        ));

        fs::create_dir(&declarations).unwrap();
        assert_eq!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::DeclarationsNotFile
        );

        fs::remove_dir(&declarations).unwrap();
        fs::write(&declarations, "{ not a vector }").unwrap();
        assert!(matches!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::DeclarationsUnparsable(Diagnostic(_))
        ));
    }

    #[test]
    fn a_module_source_that_is_malformed_is_refused_at_its_file_by_its_frontmatter_fault() {
        for (source, fault) in [
            (
                "---\ndescription: unterminated\n",
                FrontmatterFault::Unterminated,
            ),
            (
                "---\ndescription: empty\n---\n   \n",
                FrontmatterFault::EmptyBody,
            ),
            (
                "---\nvisibility: legacy-harness\nvisibility: start\n---\nBody.\n",
                FrontmatterFault::DuplicateVisibility,
            ),
            (
                "---\ndependencies: vision:other:0\n---\nBody.\n",
                FrontmatterFault::DependenciesNotList,
            ),
            (
                "---\ndependencies: [not-a-reference]\n---\nBody.\n",
                FrontmatterFault::InvalidDependency,
            ),
        ] {
            let sources = Sources::empty();
            sources.declare(
                "[ { { Vision topic Single.0 } «vision/topic/0.md» } ]",
                &[("vision/topic/0.md", source)],
            );
            assert_eq!(
                fault_at(
                    support::refused(sources.refreshed()),
                    Path::new("psyche/vision/topic/0.md")
                ),
                SourceFault::Authored(ModuleFault::Frontmatter(fault)),
                "{source}"
            );
        }
    }
}
