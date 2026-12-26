//! Fixture sources are written as files under kind/topic/version.md; each
//! fixture root is then given a modules.datom declaring every such file, so
//! the registry reads them by their declarations.
#![allow(dead_code)]
use curriculum::registry::SkillRegistry;
use meta_signal_curriculum_nexus::KindDeclaration;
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

/// The kind table fixtures are read with: the reference table.
pub fn kinds() -> Vec<KindDeclaration> {
    use meta_signal_curriculum_nexus::Set;
    let Ok(Set::Kinds(kinds)) =
        curriculum::datom::read(include_str!("../../reference/kinds.datom"))
    else {
        panic!("the reference kind table is a Kinds setting");
    };
    kinds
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
                    "{{ {{ {} {} Single.{version} }} {} }}",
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
