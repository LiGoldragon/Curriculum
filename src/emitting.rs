//! Curriculum's one call into the world, the refresh program, as an
//! emission. The Nexus decides when it is made, before each registry read,
//! and sends it to its paired translator on the emission lane; the
//! translator runs the program and answers how it ended. An emission whose
//! answer was never read is unobserved, which is neither a failed refresh
//! nor an unstarted one.

use nexus_exchange::ValidAdmission;
use nexus_serving::{EmissionLane, Emitting as _, Unobserved};

use crate::emission::{Emission, Outcome, RefreshContexts, RefreshOutcome, RefreshProgram};

/// An emission carried to a translator: answered with its outcome, or with
/// how it went unobserved.
pub trait Carried<Translator> {
    type Outcome;

    fn carried(&self, translator: &Translator) -> Result<Self::Outcome, Unobserved>;
}

/// The translator the Nexus is paired with, as the Nexus reaches it: the
/// emission lane to its public socket, and the admission every emission
/// frame is written and read within.
pub struct PairedTranslator {
    pub lane: EmissionLane,
    pub admission: ValidAdmission,
}

impl Carried<PairedTranslator> for RefreshProgram {
    type Outcome = RefreshOutcome;

    fn carried(&self, translator: &PairedTranslator) -> Result<RefreshOutcome, Unobserved> {
        let outcome: Outcome = translator.lane.emit(
            &Emission::RefreshContexts(RefreshContexts(self.clone())),
            translator.admission.deadline,
            translator.admission.frame_capacity,
        )?;
        let Outcome::ContextsRefreshed(refresh) = outcome;
        Ok(refresh)
    }
}

/// The translator's end: the program is run as a child process to its end,
/// and its exit is the outcome.
#[cfg(feature = "text")]
mod running {
    use std::process::Command;

    use nexus::Unobserved;

    use crate::emission::{Emission, Outcome, RefreshOutcome, RefreshProgram};

    /// A program run to its end, and how it ended.
    pub trait Running {
        fn run(&self) -> RefreshOutcome;
    }

    impl Running for RefreshProgram {
        fn run(&self) -> RefreshOutcome {
            match Command::new(&self.0).status() {
                Ok(status) if status.success() => RefreshOutcome::Refreshed,
                Ok(_) => RefreshOutcome::Failed,
                Err(error) => RefreshOutcome::Unstarted(error.to_string()),
            }
        }
    }

    impl translator_contract::Emittable for Emission {
        type Outcome = Outcome;

        fn emit(&self) -> Result<Outcome, Unobserved> {
            match self {
                Emission::RefreshContexts(refresh) => {
                    Ok(Outcome::ContextsRefreshed(refresh.0.run()))
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Running;
        use crate::emission::{Emission, Outcome, RefreshContexts, RefreshOutcome, RefreshProgram};
        use std::{fs, os::unix::fs::PermissionsExt, path::Path};
        use translator_contract::Emittable;

        fn program(directory: &Path, name: &str, exit: u8) -> RefreshProgram {
            let path = directory.join(name);
            fs::write(&path, format!("#!/bin/sh\nexit {exit}\n")).expect("refresh program");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("executable");
            RefreshProgram(path.to_string_lossy().into_owned())
        }

        #[test]
        fn the_outcome_is_what_the_program_did() {
            let directory = tempfile::tempdir().expect("temporary directory");
            assert_eq!(
                program(directory.path(), "succeeds", 0).run(),
                RefreshOutcome::Refreshed
            );
            assert_eq!(
                Emission::RefreshContexts(RefreshContexts(program(directory.path(), "fails", 1)))
                    .emit(),
                Ok(Outcome::ContextsRefreshed(RefreshOutcome::Failed))
            );
            let absent = RefreshProgram(
                directory
                    .path()
                    .join("absent")
                    .to_string_lossy()
                    .into_owned(),
            );
            assert!(matches!(absent.run(), RefreshOutcome::Unstarted(_)));
        }
    }
}
