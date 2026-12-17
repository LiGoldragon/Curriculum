//! Fixture sources are written as files under kind/topic/version.md; each
//! fixture root is then given a modules.datom declaring every such file, so
//! the registry reads them by their declarations.
#![allow(dead_code)]
use curriculum::registry::{MODULE_KINDS, SkillRegistry, Worded};
use signal_curriculum_nexus::SourceFailure;
use std::{fs, path::Path, path::PathBuf};

pub fn identity(text: &str) -> signal_curriculum_nexus::ModuleIdentity {
    let mut fields = text.split(':');
    let Some(kind) = fields.next() else {
        return invalid_identity(text);
    };
    let module_kind = match kind {
        "spirit" => signal_curriculum_nexus::ModuleKind::Spirit,
        "intent" => signal_curriculum_nexus::ModuleKind::Intent,
        "vision" => signal_curriculum_nexus::ModuleKind::Vision,
        "knowledge" => signal_curriculum_nexus::ModuleKind::Knowledge,
        "inquiry" => signal_curriculum_nexus::ModuleKind::Inquiry,
        "compensation" => signal_curriculum_nexus::ModuleKind::Compensation,
        "role" => signal_curriculum_nexus::ModuleKind::Role,
        "raw" => signal_curriculum_nexus::ModuleKind::Raw,
        "notion" => signal_curriculum_nexus::ModuleKind::Notion,
        "state" => signal_curriculum_nexus::ModuleKind::State,
        _ => return invalid_identity(text),
    };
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
        module_kind: signal_curriculum_nexus::ModuleKind::Vision,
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

/// Writes the root's modules.datom: one declaration per kind/topic/version.md file.
pub fn declare(root: &Path) {
    let mut declarations = Vec::new();
    for kind in MODULE_KINDS.iter() {
        let Ok(topics) = fs::read_dir(root.join(kind.word())) else {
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
                    "{{ {{ {:?} {} Single.{version} }} «{}» }}",
                    kind,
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

/// Declares every fixture file in each root, then reads the registry.
pub fn registry(
    roots: &[PathBuf; 3],
    revisions: &[String; 3],
) -> Result<SkillRegistry, SourceFailure> {
    for root in roots {
        declare(root);
    }
    SkillRegistry::from_context_repositories(roots, revisions)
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
