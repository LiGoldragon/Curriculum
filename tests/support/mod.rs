//! Fixture sources are written as files under kind/topic/version.md; each
//! fixture root is then given a modules.datom declaring every such file, so
//! the registry reads them by their declarations.
#![allow(dead_code)]
use curriculum::registry::SkillRegistry;
use meta_signal_curriculum_nexus::KindDeclaration;
#[cfg(not(feature = "datom"))]
use meta_signal_curriculum_nexus::{Placement, Projection};
#[cfg(not(feature = "datom"))]
use signal_curriculum_nexus::ModuleKind as ConfiguredKind;
use signal_curriculum_nexus::SourceFailure;
use std::{fs, path::Path, path::PathBuf};

pub fn identity(text: &str) -> signal_curriculum_nexus::ModuleIdentity {
    let mut fields = text.split(':');
    let Some(kind) = fields.next() else {
        return invalid_identity(text);
    };
    let module_kind = kinds()
        .into_iter()
        .find(|row| row.module_kind.0.eq_ignore_ascii_case(kind))
        .map(|row| row.module_kind)
        .unwrap_or_else(|| signal_curriculum_nexus::ModuleKind(kind.into()));
    let Some(subject) = fields.next() else {
        return invalid_identity(text);
    };
    let Some(version_text) = fields.next() else {
        return invalid_identity(text);
    };
    if (version_text.len() > 1 && version_text.starts_with('0')) || fields.next().is_some() {
        return invalid_identity(text);
    }
    let Some(version) = version_text.parse().ok() else {
        return invalid_identity(text);
    };
    let module_subject = signal_curriculum_nexus::ModuleSubject(subject.into());
    signal_curriculum_nexus::ModuleIdentity {
        module_kind,
        module_subject,
        number: number(version),
    }
}

pub fn reference(text: &str) -> signal_curriculum_nexus::ModuleReference {
    use signal_curriculum_nexus::{ModuleReference, ReferenceVersion};
    let parsed = identity(text);
    ModuleReference {
        module_kind: parsed.module_kind,
        module_subject: parsed.module_subject,
        reference_version: ReferenceVersion::Single(parsed.number.version),
    }
}

fn invalid_identity(text: &str) -> signal_curriculum_nexus::ModuleIdentity {
    signal_curriculum_nexus::ModuleIdentity {
        module_kind: signal_curriculum_nexus::ModuleKind("Vision".into()),
        module_subject: signal_curriculum_nexus::ModuleSubject(text.into()),
        number: number(0),
    }
}

fn number(version: i64) -> signal_curriculum_nexus::Number {
    use signal_curriculum_nexus::{Number, Revision, Subversion, Version};
    Number {
        version: Version(version),
        subversion: Subversion(0),
        revision: Revision(0),
    }
}

/// The kind table used to name modules in fixtures.
pub fn kinds() -> Vec<KindDeclaration> {
    let table = include_str!("../../reference/kinds.datom");
    #[cfg(feature = "datom")]
    {
        curriculum::registry::offline::read_kinds(table).unwrap()
    }
    #[cfg(not(feature = "datom"))]
    {
        table
            .lines()
            .filter_map(|line| {
                let row = line.trim().strip_prefix("{ ")?.strip_suffix(" }")?;
                let mut fields = row.split_whitespace();
                let kind = fields.next()?;
                let placement = match fields.next()? {
                    "System" => Placement::System,
                    "Prompt" => Placement::Prompt,
                    _ => return None,
                };
                let projection = match fields.next()? {
                    "LegacyHarness" => Projection::LegacyHarness,
                    "Never" => Projection::Never,
                    _ => return None,
                };
                Some(KindDeclaration {
                    module_kind: ConfiguredKind(kind.into()),
                    placement,
                    projection,
                })
            })
            .collect()
    }
}

/// The kind configuration fixtures are read with: the reference kind table
/// and the reference legacy harness visibility.
pub fn kind_configuration() -> curriculum::registry::KindConfiguration {
    curriculum::registry::KindConfiguration {
        kinds: kinds(),
        legacy_harness_visibility: legacy_harness_visibility(),
    }
}

/// The reference legacy harness visibility.
pub fn legacy_harness_visibility() -> meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
    let setting = include_str!("../../reference/legacy-harness-visibility.datom");
    #[cfg(feature = "datom")]
    {
        curriculum::registry::offline::read_legacy_harness_visibility(setting).unwrap()
    }
    #[cfg(not(feature = "datom"))]
    {
        let fields = setting
            .trim()
            .strip_prefix("LegacyHarnessVisibility.{")
            .and_then(|rest| rest.strip_suffix('}'))
            .expect("the reference legacy harness visibility");
        let mut fields = fields.split_whitespace();
        meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
            front_matter_key: meta_signal_curriculum_nexus::FrontMatterKey(
                fields.next().expect("a key").into(),
            ),
            front_matter_word: meta_signal_curriculum_nexus::FrontMatterWord(
                fields.next().expect("a word").into(),
            ),
        }
    }
}

/// Writes the root's modules.datom: one declaration per kind/topic/version.md file.
pub fn declare(root: &Path) {
    let mut declarations = Vec::new();
    for kind in kinds().iter() {
        let kind_name = kind.module_kind.0.to_lowercase();
        let Ok(topics) = fs::read_dir(root.join(&kind_name)) else {
            continue;
        };
        let mut topics: Vec<_> = topics.map(|entry| entry.unwrap().path()).collect();
        topics.sort();
        for topic in topics.iter().filter(|path| path.is_dir()) {
            let mut files: Vec<_> = fs::read_dir(topic)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            files.sort();
            for file in files {
                let Some(version) = file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.strip_suffix(".md"))
                    .and_then(|stem| stem.parse::<u64>().ok())
                else {
                    continue;
                };
                declarations.push(format!(
                    "{{ {{ {} {} Single.{version} }} «{}» }}",
                    kind.module_kind.0,
                    topic.file_name().unwrap().to_str().unwrap(),
                    file.strip_prefix(root).unwrap().display()
                ));
            }
        }
    }
    fs::write(
        root.join("modules.datom"),
        format!("[ {} ]\n", declarations.join("\n  ")),
    )
    .unwrap();
}

/// The first module failure a readable registry reported and left out: what
/// once refused the whole registry now refuses only its module.
pub fn refused(registry: Result<SkillRegistry, SourceFailure>) -> SourceFailure {
    let registry = registry.expect("a failing module leaves the registry readable");
    registry
        .reports()
        .iter()
        .find_map(|report| match &report.finding {
            curriculum::registry::DeclarationFinding::Refused(failure) => Some(failure.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no module was refused: {:?}", registry.reports()))
}

/// Declares every fixture file in each root, then reads the registry.
pub fn registry(
    roots: &[PathBuf; 3],
    revisions: &[String; 3],
) -> Result<SkillRegistry, SourceFailure> {
    for root in roots {
        declare(root);
    }
    SkillRegistry::from_context_repositories(roots, revisions, &kind_configuration())
        .map(|registry| registry.with_front_matter(front_matter()))
}

#[cfg(feature = "datom")]
pub fn front_matter() -> Vec<meta_signal_curriculum_nexus::FrontMatterRule> {
    use datom_codec::{Actualizing, Budget, Potential};
    use meta_signal_curriculum_nexus::Set;

    let Set::FrontMatter(rules) =
        Potential::from(include_str!("../../reference/front-matter.datom"))
            .actualize(&mut Budget {
                remaining: 4096,
                reader: protos::ReaderBudget::try_from(4096).unwrap(),
                depth: 0,
                maximum_depth: 32,
            })
            .unwrap()
    else {
        panic!("the qualification data holds a FrontMatter setting");
    };
    rules
}

#[cfg(not(feature = "datom"))]
pub fn front_matter() -> Vec<meta_signal_curriculum_nexus::FrontMatterRule> {
    unreachable!("the fixture registry requires the datom feature")
}

/// A roles file of `packets` whose every surface runs `model`, its table
/// module and models file named but never read.
pub fn roles(
    model: &str,
    packets: Vec<curriculum::generated::RoleDefinition>,
) -> curriculum::generated::Roles {
    use curriculum::generated::{ModelRolesModule, ModelsFile, ModelsSource, Roles, SurfaceModels};
    use signal_curriculum_nexus::{ModelName, Surface};
    Roles {
        model_roles_module: ModelRolesModule(reference("vision:model-roles:0")),
        models_source: ModelsSource {
            models_file: ModelsFile("models.datom".into()),
            models_variant_vector: vec![],
        },
        surface_models_vector: [Surface::ClaudeAgent, Surface::CodexAgent, Surface::PiAgent]
            .into_iter()
            .map(|surface| SurfaceModels {
                surface,
                model_name_vector: vec![ModelName(model.into())],
            })
            .collect(),
        role_definition_vector: packets,
    }
}

/// The models of `roles` when the table holds no work role and `model`'s
/// id is `id`.
pub fn models(
    roles: &curriculum::generated::Roles,
    model: &str,
    id: &str,
) -> curriculum::model_table::ModelTable {
    use curriculum::generated::{ConfigureModel, ConfiguredModels, ModelRolesTable};
    use signal_curriculum_nexus::{ModelId, ModelName};
    curriculum::model_table::ModelTable::assembled(
        Ok(ModelRolesTable(vec![])),
        Ok(ConfiguredModels(vec![ConfigureModel {
            model_name: ModelName(model.into()),
            model_id: ModelId(id.into()),
        }])),
        roles,
    )
}
