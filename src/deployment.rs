//! A place's deployment: the settings it starts with, kept as
//! `curriculum.deployment` in its state directory, the one Signal of ordered
//! sets `curriculum-compile-deployment` writes. It is read at a place's
//! first use alone, when the Matrix keeps no configuration; a Matrix that
//! keeps one holds the configuration, and the deployment is not opened.

use std::path::PathBuf;

use meta_signal_curriculum_nexus::Set;
use signal::{Restorable as _, Signal};

/// The file a place's deployment is compiled into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentFile(pub PathBuf);

/// Why a deployment that is present could not be taken.
#[derive(Debug, thiserror::Error)]
pub enum DeploymentFault {
    #[error("the deployment {0} could not be read: {1}")]
    Unreadable(PathBuf, std::io::Error),
    #[error("the deployment {0} is not a Signal of settings: {1}")]
    Undecodable(PathBuf, String),
}

/// What a place's deployment holds.
pub trait Deploying {
    /// The deployment's settings in order; none when the place has no
    /// deployment.
    fn sets(&self) -> Result<Option<Vec<Set>>, DeploymentFault>;
}

impl Deploying for DeploymentFile {
    fn sets(&self) -> Result<Option<Vec<Set>>, DeploymentFault> {
        let bytes = match std::fs::read(&self.0) {
            Ok(bytes) => bytes,
            // A place has no deployment only when it has no entry for one: a
            // link to nothing is a deployment that cannot be read.
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    && std::fs::symlink_metadata(&self.0)
                        .is_err_and(|entry| entry.kind() == std::io::ErrorKind::NotFound) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(DeploymentFault::Unreadable(self.0.clone(), error)),
        };
        Signal::<Vec<Set>>::from(bytes)
            .restore()
            .map(Some)
            .map_err(|error| DeploymentFault::Undecodable(self.0.clone(), format!("{error:?}")))
    }
}
