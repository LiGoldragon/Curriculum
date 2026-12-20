//! Curriculum's configuration: the revision it is at and each setting that
//! is set, one `Set` each in `SettingName` order, as its Matrix keeps it.
//! A Configure sets one value under the revision. The three context
//! repositories, the refresh program, records directory, both tables,
//! legacy harness visibility and edition Main branch make it Ready. The
//! roles file is optional, and `RolesFile.None` clears it. A path is kept
//! as it was given: a value that cannot be used is reported where it is used.

use std::path::PathBuf;

use meta_signal_curriculum_nexus::{
    ConfigurationRefusal, ConfigurationRevision, CurrentConfiguration, Path, Readiness, Set,
    SettingName, StaleRevision,
};

use crate::emission::RefreshProgram;
pub use crate::matrix::StoredConfiguration;
use crate::naming::bare_name;
use crate::registry::{KindConfiguration, RegistryConfiguration, SourceConfiguration};

/// The settings a Ready configuration holds, in `SettingName` order.
const REQUIRED: [SettingName; 9] = [
    SettingName::PsycheRepository,
    SettingName::MindContext,
    SettingName::FieldContext,
    SettingName::RefreshProgram,
    SettingName::RecordsDirectory,
    SettingName::FrontMatter,
    SettingName::Kinds,
    SettingName::LegacyHarnessVisibility,
    SettingName::EditionMainBranch,
];

/// The name of the setting a value sets.
pub trait SettingNaming {
    fn setting_name(&self) -> SettingName;
}

impl SettingNaming for Set {
    fn setting_name(&self) -> SettingName {
        match self {
            Set::PsycheRepository(_) => SettingName::PsycheRepository,
            Set::MindContext(_) => SettingName::MindContext,
            Set::FieldContext(_) => SettingName::FieldContext,
            Set::RefreshProgram(_) => SettingName::RefreshProgram,
            Set::RecordsDirectory(_) => SettingName::RecordsDirectory,
            Set::RolesFile(_) => SettingName::RolesFile,
            Set::FrontMatter(_) => SettingName::FrontMatter,
            Set::Kinds(_) => SettingName::Kinds,
            Set::LegacyHarnessVisibility(_) => SettingName::LegacyHarnessVisibility,
            Set::EditionMainBranch(_) => SettingName::EditionMainBranch,
        }
    }
}

/// A setting's place in `SettingName` order.
trait Ordinal {
    fn ordinal(&self) -> usize;
}

impl Ordinal for SettingName {
    fn ordinal(&self) -> usize {
        match self {
            SettingName::PsycheRepository => 0,
            SettingName::MindContext => 1,
            SettingName::FieldContext => 2,
            SettingName::RefreshProgram => 3,
            SettingName::RecordsDirectory => 4,
            SettingName::RolesFile => 5,
            SettingName::FrontMatter => 6,
            SettingName::Kinds => 7,
            SettingName::LegacyHarnessVisibility => 8,
            SettingName::EditionMainBranch => 9,
        }
    }
}

/// What a configuration is, what one Configure makes of it, and what it
/// gives the registry, the records and the roles.
pub trait Configuring: Sized {
    /// The configuration of a place that has none yet: revision 0, nothing
    /// set.
    fn unset() -> Self;

    /// This configuration with `set` applied at the next revision, when
    /// `expected` is none or the revision it is at and the setting is valid;
    /// otherwise a refusal, and nothing applied.
    fn configured(
        &self,
        expected: Option<ConfigurationRevision>,
        set: Set,
    ) -> Result<Self, ConfigurationRefusal>;

    /// Ready when every required setting is set; otherwise awaiting those
    /// that are not, in `SettingName` order.
    fn readiness(&self) -> Readiness;

    /// Observe's answer: the revision, each setting that is set and the
    /// readiness.
    fn current(&self) -> CurrentConfiguration;

    /// The three context repositories, their refresh program and the
    /// complete registry configuration.
    fn sources(&self) -> Option<SourceConfiguration>;

    /// The directory the remembered flows' records are read from.
    fn records_directory(&self) -> Option<PathBuf>;

    /// The roles file, when one is set.
    fn roles_file(&self) -> Option<PathBuf>;
}

impl Configuring for StoredConfiguration {
    fn unset() -> Self {
        Self {
            configuration_revision: ConfigurationRevision(0),
            set_vector: Vec::new(),
        }
    }

    fn configured(
        &self,
        expected: Option<ConfigurationRevision>,
        set: Set,
    ) -> Result<Self, ConfigurationRefusal> {
        if expected
            .as_ref()
            .is_some_and(|revision| *revision != self.configuration_revision)
        {
            return Err(ConfigurationRefusal::StaleRevision(StaleRevision {
                configuration_revision_option: expected,
                configuration_revision: self.configuration_revision,
            }));
        }
        if let Set::EditionMainBranch(branch) = &set
            && !bare_name(&branch.0)
        {
            return Err(ConfigurationRefusal::InvalidEditionMainBranch(
                branch.clone(),
            ));
        }
        let name = set.setting_name();
        let mut set_vector: Vec<Set> = self
            .set_vector
            .iter()
            .filter(|kept| kept.setting_name() != name)
            .cloned()
            .collect();
        if set != Set::RolesFile(None) {
            let place = set_vector
                .iter()
                .position(|kept| kept.setting_name().ordinal() > name.ordinal())
                .unwrap_or(set_vector.len());
            set_vector.insert(place, set);
        }
        Ok(Self {
            configuration_revision: ConfigurationRevision(self.configuration_revision.0 + 1),
            set_vector,
        })
    }

    fn readiness(&self) -> Readiness {
        let awaiting: Vec<SettingName> = REQUIRED
            .into_iter()
            .filter(|name| {
                !self
                    .set_vector
                    .iter()
                    .any(|set| set.setting_name() == *name)
            })
            .collect();
        if awaiting.is_empty() {
            Readiness::Ready
        } else {
            Readiness::Awaiting(awaiting)
        }
    }

    fn current(&self) -> CurrentConfiguration {
        CurrentConfiguration {
            configuration_revision: self.configuration_revision,
            set_vector: self.set_vector.clone(),
            readiness: self.readiness(),
        }
    }

    fn sources(&self) -> Option<SourceConfiguration> {
        let mut psyche = None;
        let mut mind = None;
        let mut field = None;
        let mut refresh = None;
        let mut kinds = None;
        let mut legacy_harness_visibility = None;
        let mut front_matter = None;
        let mut edition_main_branch = None;
        for set in &self.set_vector {
            match set {
                Set::PsycheRepository(path) => psyche = Some(path.buf()),
                Set::MindContext(path) => mind = Some(path.buf()),
                Set::FieldContext(path) => field = Some(path.buf()),
                Set::RefreshProgram(Path(program)) => {
                    refresh = Some(RefreshProgram(program.clone()))
                }
                Set::Kinds(rows) => kinds = Some(rows.clone()),
                Set::LegacyHarnessVisibility(selection) => {
                    legacy_harness_visibility = Some(selection.clone())
                }
                Set::EditionMainBranch(branch) => edition_main_branch = Some(branch.clone()),
                Set::FrontMatter(rules) => front_matter = Some(rules.clone()),
                Set::RecordsDirectory(_) | Set::RolesFile(_) => {}
            }
        }
        Some(SourceConfiguration {
            roots: [psyche?, mind?, field?],
            refresh_program: refresh?,
            registry_configuration: RegistryConfiguration {
                kinds: KindConfiguration {
                    kinds: kinds?,
                    legacy_harness_visibility: legacy_harness_visibility?,
                },
                front_matter: front_matter?,
                edition_main_branch: edition_main_branch?,
            },
        })
    }

    fn records_directory(&self) -> Option<PathBuf> {
        self.set_vector.iter().find_map(|set| match set {
            Set::RecordsDirectory(path) => Some(path.buf()),
            _ => None,
        })
    }

    fn roles_file(&self) -> Option<PathBuf> {
        self.set_vector.iter().find_map(|set| match set {
            Set::RolesFile(Some(path)) => Some(path.buf()),
            _ => None,
        })
    }
}

/// A configured path, as the file system path it names.
trait PathNaming {
    fn buf(&self) -> PathBuf;
}

impl PathNaming for Path {
    fn buf(&self) -> PathBuf {
        PathBuf::from(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use signal_curriculum_nexus::BranchName;

    fn path(text: &str) -> Path {
        Path(text.into())
    }

    fn visibility() -> meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
        meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
            front_matter_key: meta_signal_curriculum_nexus::FrontMatterKey("key".into()),
            front_matter_word: meta_signal_curriculum_nexus::FrontMatterWord("word".into()),
        }
    }

    fn configured(sets: Vec<Set>) -> StoredConfiguration {
        sets.into_iter()
            .fold(StoredConfiguration::unset(), |configuration, set| {
                configuration.configured(None, set).unwrap()
            })
    }

    #[test]
    fn each_set_is_kept_once_in_setting_name_order_and_bumps_the_revision() {
        let configuration = configured(vec![
            Set::RolesFile(Some(path("/roles"))),
            Set::RecordsDirectory(path("/records")),
            Set::PsycheRepository(path("/psyche")),
            Set::PsycheRepository(path("/psyche-2")),
        ]);
        assert_eq!(
            configuration.configuration_revision,
            ConfigurationRevision(4)
        );
        assert_eq!(
            configuration.set_vector,
            vec![
                Set::PsycheRepository(path("/psyche-2")),
                Set::RecordsDirectory(path("/records")),
                Set::RolesFile(Some(path("/roles"))),
            ]
        );
        assert_eq!(
            configuration.readiness(),
            Readiness::Awaiting(vec![
                SettingName::MindContext,
                SettingName::FieldContext,
                SettingName::RefreshProgram,
                SettingName::FrontMatter,
                SettingName::Kinds,
                SettingName::LegacyHarnessVisibility,
                SettingName::EditionMainBranch,
            ])
        );
    }

    #[test]
    fn nine_settings_make_it_ready_and_the_roles_file_is_cleared_by_none() {
        let configuration = configured(vec![
            Set::PsycheRepository(path("/psyche")),
            Set::MindContext(path("/mind")),
            Set::FieldContext(path("/field")),
            Set::RefreshProgram(path("/refresh")),
            Set::RecordsDirectory(path("/records")),
            Set::RolesFile(Some(path("/roles"))),
            Set::FrontMatter(vec![]),
            Set::Kinds(vec![]),
            Set::LegacyHarnessVisibility(visibility()),
        ]);
        assert_eq!(
            configuration.readiness(),
            Readiness::Awaiting(vec![SettingName::EditionMainBranch])
        );
        assert!(configuration.sources().is_none());
        let configuration = configuration
            .configured(None, Set::EditionMainBranch(BranchName("Main".into())))
            .unwrap();
        assert_eq!(configuration.readiness(), Readiness::Ready);
        assert_eq!(configuration.roles_file(), Some(PathBuf::from("/roles")));
        assert_eq!(
            configuration.sources(),
            Some(SourceConfiguration {
                roots: ["/psyche", "/mind", "/field"].map(PathBuf::from),
                refresh_program: RefreshProgram("/refresh".into()),
                registry_configuration: RegistryConfiguration {
                    edition_main_branch: BranchName("Main".into()),
                    front_matter: vec![],
                    kinds: KindConfiguration {
                        kinds: vec![],
                        legacy_harness_visibility: visibility(),
                    },
                },
            })
        );
        assert_eq!(
            configuration.records_directory(),
            Some(PathBuf::from("/records"))
        );
        let cleared = configuration
            .configured(None, Set::RolesFile(None))
            .unwrap();
        assert_eq!(cleared.roles_file(), None);
        assert_eq!(cleared.set_vector.len(), 9);
        assert_eq!(cleared.readiness(), Readiness::Ready);
        assert_eq!(cleared.configuration_revision, ConfigurationRevision(11));
    }

    #[test]
    fn a_stale_revision_applies_nothing() {
        let configuration = configured(vec![Set::MindContext(path("/mind"))]);
        assert_eq!(
            configuration.configured(
                Some(ConfigurationRevision(0)),
                Set::FieldContext(path("/field"))
            ),
            Err(ConfigurationRefusal::StaleRevision(StaleRevision {
                configuration_revision_option: Some(ConfigurationRevision(0)),
                configuration_revision: ConfigurationRevision(1),
            }))
        );
        let next = configuration
            .configured(
                Some(ConfigurationRevision(1)),
                Set::FieldContext(path("/field")),
            )
            .unwrap();
        assert_eq!(next.configuration_revision, ConfigurationRevision(2));
    }
}
