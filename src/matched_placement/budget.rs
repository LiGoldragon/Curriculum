//! One writer, shared only as an operation, never as a duplicated descriptor.
use meta_signal_curriculum_nexus::{
    Answering, ConfigureRefusal, MatchedExchangeMilliseconds, Output, Set,
};
use rustix::{
    fs::{self, MemfdFlags, Mode, OFlags, SealFlags},
    process::{Resource, getrlimit},
};
use std::{
    io,
    num::NonZeroU64,
    os::fd::{AsRawFd, OwnedFd},
    path::Path,
    sync::Mutex,
    time::Duration,
};
use tokio::time::Instant;

pub(super) struct Budget {
    writer: Mutex<Option<Writer>>,
}

impl Budget {
    pub(super) fn seed(seed: MatchedExchangeMilliseconds) -> io::Result<Self> {
        let writer = Writer::seed(seed)?;
        if writer.read()? != seed {
            return Err(io::Error::other("Curriculum seed did not read back"));
        }
        Ok(Self {
            writer: Mutex::new(Some(writer)),
        })
    }

    pub(super) fn capture(&self, accepted_at: Instant) -> io::Result<Instant> {
        self.with_writer(|writer| {
            let milliseconds = writer.read()?;
            let deadline = BudgetDuration::new(milliseconds)
                .and_then(|duration| duration.deadline(accepted_at))
                .map_err(|_| io::Error::other("invalid captured Curriculum budget"))?;
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "captured Curriculum deadline expired",
                ));
            }
            Ok(deadline)
        })
        .ok_or_else(unavailable)?
    }

    pub(super) fn attachment_view(&self) -> io::Result<OwnedFd> {
        self.with_writer(Writer::attachment_view)
            .ok_or_else(unavailable)?
    }

    pub(super) fn withdraw(&self) {
        // Withdraw even if an earlier operation poisoned this lock.
        drop(
            self.writer
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take(),
        );
    }

    fn with_writer<T>(&self, operation: impl FnOnce(&Writer) -> T) -> Option<T> {
        let writer = self.writer.lock().ok()?;
        writer.as_ref().map(operation)
    }

    pub(super) fn meta(&self, deadline: Instant) -> MetaAdmission<'_> {
        MetaAdmission {
            budget: self,
            deadline,
        }
    }
}

pub(super) struct MetaAdmission<'a> {
    budget: &'a Budget,
    deadline: Instant,
}

impl Answering for MetaAdmission<'_> {
    fn configure(&self, set: &Set) -> Result<Set, Output> {
        let Set::MatchedExchangeBudget(value) = set;
        self.budget
            .with_writer(|writer| writer.publish(*value, Some(self.deadline)))
            .unwrap_or(Err(ConfigureRefusal::Unavailable))
            .map_err(Output::ConfigureRefused)?;
        Ok(Set::MatchedExchangeBudget(*value))
    }

    fn matched_exchange_budget(&self) -> Result<MatchedExchangeMilliseconds, Output> {
        self.budget
            .with_writer(|writer| {
                (Instant::now() < self.deadline)
                    .then(|| writer.read().ok())
                    .flatten()
            })
            .flatten()
            .ok_or(Output::Unavailable)
    }
}

struct BudgetDuration(NonZeroU64);

impl BudgetDuration {
    fn new(
        MatchedExchangeMilliseconds(milliseconds): MatchedExchangeMilliseconds,
    ) -> Result<Self, ConfigureRefusal> {
        u64::try_from(milliseconds)
            .ok()
            .and_then(NonZeroU64::new)
            .map(Self)
            .ok_or(ConfigureRefusal::InvalidBudget)
    }

    fn deadline(&self, accepted_at: Instant) -> Result<Instant, ConfigureRefusal> {
        accepted_at
            .checked_add(Duration::from_millis(self.0.get()))
            .ok_or(ConfigureRefusal::InvalidBudget)
    }
}

const INODE_NAME: &str = "curriculum-matched-exchange-budget";
const PROCESS_DESCRIPTOR_DIRECTORY: &str = "/proc/self/fd";

struct Writer(OwnedFd);

impl Writer {
    fn seed(seed: MatchedExchangeMilliseconds) -> io::Result<Self> {
        let fd = fs::memfd_create(INODE_NAME, MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)?;
        // Seal contents, not length: length is the only publication medium.
        fs::fcntl_add_seals(&fd, SealFlags::WRITE | SealFlags::SEAL)?;
        let writer = Self(fd);
        if fs::fstat(&writer.0)?.st_size != 0 {
            return Err(io::Error::other("new Curriculum writer was not empty"));
        }
        writer
            .publish(seed, None)
            .map_err(|error| io::Error::other(format!("Curriculum seed refused: {error:?}")))?;
        Ok(writer)
    }

    fn publish(
        &self,
        value: MatchedExchangeMilliseconds,
        control_deadline: Option<Instant>,
    ) -> Result<(), ConfigureRefusal> {
        let duration = BudgetDuration::new(value)?;
        duration.deadline(Instant::now())?;
        let size = duration.0.get();
        // ftruncate is bounded by the native off_t and effective file-size ceiling.
        if getrlimit(Resource::Fsize)
            .current
            .is_some_and(|limit| size > limit)
        {
            return Err(ConfigureRefusal::NativeLimit);
        }
        if control_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(ConfigureRefusal::Unavailable);
        }
        // Sole commit point. Do not read back, roll back or refuse after success.
        fs::ftruncate(&self.0, size).map_err(|_| ConfigureRefusal::PublishFailed)
    }

    fn read(&self) -> io::Result<MatchedExchangeMilliseconds> {
        let size = fs::fstat(&self.0)?.st_size;
        if size <= 0 {
            return Err(unavailable());
        }
        Ok(MatchedExchangeMilliseconds(size))
    }

    fn attachment_view(&self) -> io::Result<OwnedFd> {
        let path = Path::new(PROCESS_DESCRIPTOR_DIRECTORY).join(self.0.as_raw_fd().to_string());
        let view = fs::open(path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())?;
        let writer = fs::fstat(&self.0)?;
        let opened = fs::fstat(&view)?;
        if (writer.st_dev, writer.st_ino) != (opened.st_dev, opened.st_ino) {
            return Err(io::Error::other("Curriculum attachment inode mismatch"));
        }
        Ok(view)
    }
}

fn unavailable() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "Curriculum writer unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use meta_signal_curriculum_nexus::{Answerable, Input};

    #[test]
    fn one_inode_keeps_captures_fixed_and_readback_tracks_commit() {
        let seed = MatchedExchangeMilliseconds(30_000);
        let budget = Budget::seed(seed).unwrap();
        let accept = Instant::now();
        let before = budget.capture(accept).unwrap();
        let meta = budget.meta(accept + Duration::from_secs(30));
        let view = budget.attachment_view().unwrap();
        assert!(fs::fcntl_getfl(&view).unwrap().contains(OFlags::PATH));
        assert_eq!(fs::fstat(&view).unwrap().st_size, seed.0);

        let changed = Set::MatchedExchangeBudget(MatchedExchangeMilliseconds(31_000));
        assert_eq!(
            Input::Configure(changed.clone()).answer(&meta),
            Output::Configured(changed)
        );
        assert_eq!(
            Input::MatchedExchangeBudget.answer(&meta),
            Output::MatchedExchangeBudgetObserved(MatchedExchangeMilliseconds(31_000))
        );
        assert_eq!(fs::fstat(&view).unwrap().st_size, 31_000);
        assert_eq!(before, accept + Duration::from_secs(30));
        assert_eq!(
            budget.capture(accept).unwrap(),
            accept + Duration::from_secs(31)
        );

        assert_eq!(
            Input::Configure(Set::MatchedExchangeBudget(MatchedExchangeMilliseconds(0)))
                .answer(&meta),
            Output::ConfigureRefused(ConfigureRefusal::InvalidBudget)
        );
        assert_eq!(fs::fstat(&view).unwrap().st_size, 31_000);
        budget.withdraw();
        assert_eq!(
            Input::MatchedExchangeBudget.answer(&meta),
            Output::Unavailable
        );
        assert!(budget.capture(accept).is_err());
        assert_eq!(fs::fstat(&view).unwrap().st_size, 31_000);
    }
}
