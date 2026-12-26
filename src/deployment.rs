//! A place's deployment: the settings it starts with, kept as
//! `curriculum.deployment` in its state directory, the one Signal of ordered
//! sets `curriculum-compile-deployment` writes. It is read at a place's
//! first use alone, when the Matrix keeps no configuration; a Matrix that
//! keeps one holds the configuration, and the deployment is not opened.

use std::{io::ErrorKind, path::PathBuf};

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
    /// deployment. A link to nothing is a deployment that cannot be read.
    fn sets(&self) -> Result<Vec<Set>, DeploymentFault>;
}

impl Deploying for DeploymentFile {
    fn sets(&self) -> Result<Vec<Set>, DeploymentFault> {
        let bytes = match std::fs::read(&self.0) {
            Err(error) if error.kind() == ErrorKind::NotFound && !self.0.is_symlink() => {
                return Ok(Vec::new());
            }
            bytes => bytes.map_err(|error| DeploymentFault::Unreadable(self.0.clone(), error))?,
        };
        Signal::<Vec<Set>>::from(bytes)
            .restore()
            .map_err(|error| DeploymentFault::Undecodable(self.0.clone(), format!("{error:?}")))
    }
}
