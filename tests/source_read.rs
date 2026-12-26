//! A registry refused at its sources, each by the fault of the source: the
//! refresh program, the Git revision, the roots, their declarations and the
//! modules they declare.
#[path = "support/sources.rs"]
mod sources;
mod support;
use curriculum::emission::RefreshOutcome;
use curriculum::registry::SkillRegistry;
use nexus::{Rejection, Unobserved};
use signal_curriculum_nexus::{Diagnostic, SourceFault};
use sources::{PROGRAM, REVISION, Sources, fault_at};
use std::{fs, path::Path};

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
                .read(Ok(RefreshOutcome::Unstarted(
                    translator_contract::Unstarted::NotFound
                )))
                .err()
                .unwrap(),
            program
        ),
        SourceFault::RefreshUnstartable(translator_contract::Unstarted::NotFound)
    );
    for unobserved in [
        Unobserved::Unsubmitted,
        Unobserved::Rejection(Rejection::Unadmitted),
        Unobserved::Rejection(Rejection::Undecodable),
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
        sources.roots[0].parent().unwrap().join("absent"),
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
