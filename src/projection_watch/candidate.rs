//! Publish a completed tree, never a staging name.

use std::{
    fs::{self, File},
    io,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use signal_curriculum_nexus::SourcePath;
use tempfile::{Builder, TempDir};

use super::{WatchRefusal, candidate_problem, source_path};

pub(super) struct CandidateDirectories {
    staging: PathBuf,
    parent: PathBuf,
}

impl CandidateDirectories {
    pub(super) fn open(staging: &str, parent: &str) -> io::Result<Self> {
        let staging = fs::canonicalize(staging)?;
        let parent = fs::canonicalize(parent)?;
        let staging_metadata = staging.metadata()?;
        let parent_metadata = parent.metadata()?;
        if staging == parent
            || staging.parent() != parent.parent()
            || !staging_metadata.is_dir()
            || !parent_metadata.is_dir()
            || staging_metadata.dev() != parent_metadata.dev()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "staging and candidates must be distinct sibling directories on one filesystem",
            ));
        }
        Ok(Self { staging, parent })
    }

    pub(super) fn leftovers(&self) -> Result<Vec<SourcePath>, WatchRefusal> {
        let failed = candidate_problem(&self.staging);
        let mut paths = self
            .staging
            .read_dir()
            .map_err(&failed)?
            .map(|entry| entry.map(|entry| entry.path()).map_err(&failed))
            .collect::<Result<Vec<_>, _>>()?;
        paths.sort();
        Ok(paths.iter().map(|path| source_path(path)).collect())
    }

    pub(super) fn stage(&self) -> Result<TempDir, WatchRefusal> {
        Builder::new()
            .prefix("")
            .tempdir_in(&self.staging)
            .map_err(candidate_problem(&self.staging))
    }

    pub(super) fn publish(
        &self,
        staged: TempDir,
        cohort_name: &str,
    ) -> Result<PathBuf, WatchRefusal> {
        let mut name = std::ffi::OsString::from(cohort_name);
        name.push("-");
        name.push(
            staged
                .path()
                .file_name()
                .expect("a staged tree has a basename"),
        );
        let complete = self.parent.join(name);
        sync_tree(staged.path())?;
        sync(&self.staging)?;
        sync(&self.parent)?;
        fs::rename(staged.path(), &complete).map_err(candidate_problem(&complete))?;
        let _moved = staged.keep();
        // Persist both sides of the rename before announcing the candidate.
        sync(&self.staging)?;
        sync(&self.parent)?;
        Ok(complete)
    }
}

fn sync_tree(directory: &Path) -> Result<(), WatchRefusal> {
    let failed = candidate_problem(directory);
    for entry in directory.read_dir().map_err(&failed)? {
        let entry = entry.map_err(&failed)?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(candidate_problem(&path))?
            .is_dir()
        {
            sync_tree(&path)?;
        } else {
            sync(&path)?;
        }
    }
    sync(directory)
}

fn sync(path: &Path) -> Result<(), WatchRefusal> {
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(candidate_problem(path))
}
