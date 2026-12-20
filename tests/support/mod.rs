//! Fixture sources are written as files under kind/topic/version.md; each
//! fixture root is then given a modules.datom declaring every such file, so
//! the registry reads them by their declarations.
#![allow(dead_code)]
use curriculum::registry::SkillRegistry;
use meta_signal_curriculum_nexus::KindDeclaration;
use meta_signal_curriculum_nexus::{Placement, Projection};
use signal_curriculum_nexus::ModuleKind as ConfiguredKind;
use signal_curriculum_nexus::SourceFailure;
use std::{fs, path::Path};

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
        edition_option: None,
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
        edition_option: None,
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

/// The kind table used to name modules in fixtures: the reference table's
/// rows, read as plain text so that no feature is needed to name a module.
/// A row this reader cannot read fails the test that asked for the table,
/// never leaves the table short; under `datom`, `reference_tables` holds it to
/// the crate's own reader.
pub fn kinds() -> Vec<KindDeclaration> {
    let table = include_str!("../../reference/kinds.datom");
    let rows = table
        .trim()
        .strip_prefix("Kinds.[")
        .and_then(|rest| rest.strip_suffix(']'))
        .expect("the reference kind table is one Kinds.[ … ]");
    rows.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let fields: Vec<&str> = line
                .strip_prefix("{ ")
                .and_then(|row| row.strip_suffix(" }"))
                .unwrap_or_else(|| panic!("a kind row on one line, in braces: {line}"))
                .split_whitespace()
                .collect();
            let [kind, placement, projection] = fields[..] else {
                panic!("a kind row of three words: {line}");
            };
            assert!(
                kind.chars().all(|glyph| glyph.is_ascii_alphanumeric()),
                "a kind name of one bare word: {line}"
            );
            let placement = match placement {
                "System" => Placement::System,
                "Prompt" => Placement::Prompt,
                other => panic!("a placement this reader knows, not {other}: {line}"),
            };
            let projection = match projection {
                "LegacyHarness" => Projection::LegacyHarness,
                "Never" => Projection::Never,
                other => panic!("a projection this reader knows, not {other}: {line}"),
            };
            KindDeclaration {
                module_kind: ConfiguredKind(kind.into()),
                placement,
                projection,
            }
        })
        .collect()
}

/// The kind configuration fixtures are read with: the reference kind table
/// and the reference legacy harness visibility.
pub fn kind_configuration() -> curriculum::registry::KindConfiguration {
    curriculum::registry::KindConfiguration {
        kinds: kinds(),
        legacy_harness_visibility: legacy_harness_visibility(),
    }
}

/// Fixture admissions use the reference tables together.
pub fn registry_configuration() -> curriculum::registry::RegistryConfiguration {
    let main = include_str!("../../reference/edition-main-branch.datom");
    #[cfg(feature = "datom")]
    let (front_matter, edition_main_branch) = (
        front_matter(),
        curriculum::registry::offline::read_edition_main_branch(main).unwrap(),
    );
    #[cfg(not(feature = "datom"))]
    let (front_matter, edition_main_branch) = (
        Vec::new(),
        signal_curriculum_nexus::BranchName(
            main.trim()
                .strip_prefix("EditionMainBranch.")
                .expect("the reference Main branch setting")
                .into(),
        ),
    );
    curriculum::registry::RegistryConfiguration {
        kinds: kind_configuration(),
        front_matter,
        edition_main_branch,
    }
}

#[cfg(feature = "datom")]
pub fn front_matter() -> Vec<meta_signal_curriculum_nexus::FrontMatterRule> {
    curriculum::registry::offline::read_front_matter(include_str!(
        "../../reference/front-matter.datom"
    ))
    .unwrap()
}

/// The reference legacy harness visibility, read as plain text; under
/// `datom`, `reference_tables` holds it to the crate's own reader.
pub fn legacy_harness_visibility() -> meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
    let setting = include_str!("../../reference/legacy-harness-visibility.datom");
    let fields = setting
        .trim()
        .strip_prefix("LegacyHarnessVisibility.{")
        .and_then(|rest| rest.strip_suffix('}'))
        .expect("the reference legacy harness visibility");
    let fields: Vec<&str> = fields.split_whitespace().collect();
    let [key, word] = fields[..] else {
        panic!("the reference legacy harness visibility holds a key and a word: {setting}");
    };
    meta_signal_curriculum_nexus::LegacyHarnessVisibility_Data {
        front_matter_key: meta_signal_curriculum_nexus::FrontMatterKey(key.into()),
        front_matter_word: meta_signal_curriculum_nexus::FrontMatterWord(word.into()),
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
