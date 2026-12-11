//! Curriculum's Matrix on matrix-engine, `curriculum.matrix` in its place's
//! state directory. It holds one record, the configuration, written on each
//! Configure that is accepted. The engine has one owner, so every reading
//! and writing goes through one lock.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use matrix_engine::{
    Engine, EngineOpen, EngineRecord, Error, FamilyName, QueryPlan, RecordKey, SchemaHash,
    SchemaVersion, TableDescriptor, TableName, TableReference,
};

use crate::matrix::StoredConfiguration;

const SCHEMA_VERSION: SchemaVersion = SchemaVersion::new(1);
const CONFIGURATION: TableName = TableName::new("curriculum_configuration_v1");
const CONFIGURATION_FAMILY: &str = "curriculum-configuration";
const CONFIGURATION_SCHEMA: &str = "curriculum-configuration-v1";
const CONFIGURATION_KEY: &str = "configuration";

/// The Matrix holds one configuration.
impl EngineRecord for StoredConfiguration {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CONFIGURATION_KEY)
    }
}

/// A family names itself once, so it is declared and registered alike.
trait Familial: Sized {
    fn descriptor() -> TableDescriptor<Self>;
}

impl Familial for StoredConfiguration {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CONFIGURATION,
            FamilyName::new(CONFIGURATION_FAMILY),
            SchemaHash::for_label(CONFIGURATION_SCHEMA),
        )
    }
}

/// The engine, behind its one lock, and its configuration's table.
pub struct Store {
    engine: Mutex<Engine>,
    configuration: TableReference<StoredConfiguration>,
}

/// A store is opened at its path, its family declared in the open.
pub trait Opening: Sized {
    fn open(path: &Path) -> Result<Self, Error>;
}

impl Opening for Store {
    fn open(path: &Path) -> Result<Self, Error> {
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION).with_family(&StoredConfiguration::descriptor()),
        )?;
        let configuration = engine.register_table(StoredConfiguration::descriptor())?;
        Ok(Self {
            engine: Mutex::new(engine),
            configuration,
        })
    }
}

/// What the store remembers: the configuration, or none at a place's first
/// use.
pub trait Remembering {
    /// The configuration kept, or none when nothing was ever kept.
    fn kept(&self) -> Result<Option<StoredConfiguration>, Error>;

    /// Keeps `configuration` in place of the one kept, in one commit.
    fn keep(&self, configuration: &StoredConfiguration) -> Result<(), Error>;
}

impl Store {
    fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn kept_in(&self, engine: &Engine) -> Result<Option<StoredConfiguration>, Error> {
        let snapshot = engine.match_records(QueryPlan::key(
            self.configuration,
            RecordKey::new(CONFIGURATION_KEY),
        ))?;
        Ok(snapshot.records().first().cloned())
    }
}

impl Remembering for Store {
    fn kept(&self) -> Result<Option<StoredConfiguration>, Error> {
        self.kept_in(&self.engine())
    }

    fn keep(&self, configuration: &StoredConfiguration) -> Result<(), Error> {
        let engine = self.engine();
        let present = self.kept_in(&engine)?.is_some();
        let commit = engine.begin_atomic_commit();
        let commit = if present {
            commit.mutate(self.configuration, configuration.clone())
        } else {
            commit.assert(self.configuration, configuration.clone())
        };
        engine.commit_atomic(commit).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::configuration::Configuring;
    use meta_signal_curriculum_nexus::{Path as SetPath, Set};

    #[test]
    fn a_configuration_kept_is_read_back_after_the_store_is_opened_again() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("curriculum.matrix");
        let store = Store::open(&path).unwrap();
        assert_eq!(store.kept().unwrap(), None);
        let first = StoredConfiguration::unset();
        store.keep(&first).unwrap();
        let second = first
            .configured(None, Set::MindContext(SetPath("/mind".into())))
            .unwrap();
        store.keep(&second).unwrap();
        drop(store);
        assert_eq!(Store::open(&path).unwrap().kept().unwrap(), Some(second));
    }
}
