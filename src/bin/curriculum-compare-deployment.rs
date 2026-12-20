//! Compare an incumbent's Meta read and Home's compiled deployment without
//! opening a Matrix or running the pair.

use std::{
    collections::{HashMap, hash_map::Entry},
    fs,
    path::PathBuf,
    process::ExitCode,
};

use curriculum::{
    client::PresentsOutput as _,
    configuration::SettingNaming as _,
    deployment::{Deploying as _, DeploymentFile},
    registry::offline::read_edition_main_branch,
};
use datom_codec::Datomizable;
use meta_signal_curriculum_nexus::{Output, Set, SettingName};
use translator_serving::{Budgeting as _, ValidTextBudget};

#[derive(Datomizable)]
enum Difference {
    Authored(SettingName),
    Derived(SettingName),
    MissingDerived(SettingName),
}

impl Difference {
    fn missing_from_seed(name: SettingName) -> Self {
        match Self::from(name) {
            Self::Derived(name) => Self::MissingDerived(name),
            authored => authored,
        }
    }

    fn blocks_switch(&self) -> bool {
        matches!(self, Self::Authored(_) | Self::MissingDerived(_))
    }
}

impl From<SettingName> for Difference {
    fn from(name: SettingName) -> Self {
        match name {
            SettingName::RefreshProgram | SettingName::RolesFile => Self::Derived(name),
            SettingName::PsycheRepository
            | SettingName::MindContext
            | SettingName::FieldContext
            | SettingName::RecordsDirectory
            | SettingName::FrontMatter
            | SettingName::Kinds
            | SettingName::LegacyHarnessVisibility
            | SettingName::EditionMainBranch => Self::Authored(name),
        }
    }
}

/// Neither a held read nor a Home seed should name a setting twice. With
/// duplicate settings their order may change the effective configuration,
/// so they cannot serve as proof of order-independent equality.
fn named_settings(sets: Vec<Set>, origin: &str) -> Result<HashMap<SettingName, Set>, String> {
    let mut settings = HashMap::new();
    for set in sets {
        let name = set.setting_name();
        if settings.insert(name.clone(), set).is_some() {
            return Err(format!("{origin}: duplicate setting {}", name.datom_text()));
        }
    }
    Ok(settings)
}

struct ComparisonFiles {
    held_observation: PathBuf,
    home_seed: DeploymentFile,
    edition_main_branch_reference: PathBuf,
}

impl ComparisonFiles {
    fn differences(&self) -> Result<Vec<Difference>, String> {
        let mut expected = self.held_settings()?;
        if let Entry::Vacant(setting) = expected.entry(SettingName::EditionMainBranch) {
            let reference = &self.edition_main_branch_reference;
            let text = fs::read_to_string(reference)
                .map_err(|error| format!("{}: {error}", reference.display()))?;
            let branch = read_edition_main_branch(&text)
                .map_err(|error| format!("{}: {error}", reference.display()))?;
            setting.insert(Set::EditionMainBranch(branch));
        }

        let sets = self
            .home_seed
            .sets()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("{}: deployment is absent", self.home_seed.0.display()))?;
        let mut candidate = named_settings(sets, "Home seed")?;
        let mut differences = Vec::new();
        for (name, held) in expected {
            let difference = match candidate.remove(&name) {
                Some(seed) if seed == held => continue,
                Some(_) => Difference::from(name),
                None => Difference::missing_from_seed(name),
            };
            differences.push(difference);
        }
        differences.extend(candidate.into_keys().map(Difference::from));
        differences.sort_by_cached_key(|difference| difference.datom_text());
        Ok(differences)
    }

    fn held_settings(&self) -> Result<HashMap<SettingName, Set>, String> {
        let path = &self.held_observation;
        let read =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let reply =
            shared_translator::decode::<Output>(&read, &mut ValidTextBudget::MAXIMUM.budget())
                .map_err(|error| format!("{}: {error:?}", path.display()))?;
        let Output::Observed(observed) = reply else {
            return Err(format!(
                "{}: expected a Meta Observed reply",
                path.display()
            ));
        };
        named_settings(observed.set_vector, "held settings")
    }
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let paths: Result<[PathBuf; 3], _> = arguments.try_into();
    let Ok([held_observation, home_seed, edition_main_branch_reference]) = paths else {
        eprintln!(
            "usage: curriculum-compare-deployment <held-observe.datom> <home-compiled-deployment> <edition-main-branch.datom>"
        );
        return ExitCode::from(2);
    };
    let files = ComparisonFiles {
        held_observation,
        home_seed: DeploymentFile(home_seed),
        edition_main_branch_reference,
    };
    match files.differences() {
        Ok(differences) => {
            for difference in &differences {
                println!("{}", difference.datom_text());
            }
            if differences.iter().any(Difference::blocks_switch) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(fault) => {
            eprintln!("{fault}");
            ExitCode::from(2)
        }
    }
}
