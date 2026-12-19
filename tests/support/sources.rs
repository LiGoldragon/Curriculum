//! Three roots at a Git revision, read with a refresh program that answers
//! as the test says, and the fault a refused source names.
use curriculum::{
    emission::{RefreshOutcome, RefreshProgram},
    emitting::Carried,
    registry::{SkillRegistry, SourceConfiguration},
};
use nexus::Unobserved;
use signal_curriculum_nexus::{SourceFailure, SourceFault};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
pub const PROGRAM: &str = "/refresh";

/// A translator that answers every refresh with one outcome, or leaves it
/// unobserved one way.
pub struct Answering(Result<RefreshOutcome, Unobserved>);

impl Carried<Answering> for RefreshProgram {
    type Outcome = RefreshOutcome;

    fn carried(&self, translator: &Answering) -> Result<RefreshOutcome, Unobserved> {
        translator.0.clone()
    }
}

pub struct Sources {
    /// Kept so the directory lasts as long as the sources do.
    _directory: tempfile::TempDir,
    pub roots: [PathBuf; 3],
}

impl Sources {
    /// Three roots, each at a Git revision and declaring nothing.
    pub fn empty() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let roots = ["psyche", "mind", "field"].map(|name| directory.path().join(name));
        for root in &roots {
            fs::create_dir_all(root.join(".git")).unwrap();
            fs::write(root.join(".git/HEAD"), format!("{REVISION}\n")).unwrap();
            fs::write(root.join("modules.datom"), "[]").unwrap();
        }
        Self {
            _directory: directory,
            roots,
        }
    }

    pub fn read(
        &self,
        refresh: Result<RefreshOutcome, Unobserved>,
    ) -> Result<SkillRegistry, SourceFailure> {
        SourceConfiguration {
            edition_main_branch: None,
            roots: self.roots.clone(),
            refresh_program: RefreshProgram(PROGRAM.into()),
            kind_configuration: super::support::kind_configuration(),
        }
        .read(&Answering(refresh))
    }

    /// The registry as the sources stand, their refresh program succeeding.
    pub fn refreshed(&self) -> Result<SkillRegistry, SourceFailure> {
        self.read(Ok(RefreshOutcome::Refreshed))
    }
}

/// The fault of a source that failed at the path, which ends as `path` does.
pub fn fault_at(failure: SourceFailure, path: &Path) -> SourceFault {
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
