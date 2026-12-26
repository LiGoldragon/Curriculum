//! Three repositories in a directory of their own, read as Curriculum reads
//! them, with the reference tables.
#![allow(dead_code)]
use curriculum::{
    datom,
    kinds::Kinds,
    registry::{Registry, SourceConfiguration},
    service::Curriculum,
};
use meta_signal_curriculum_nexus::{FrontMatterRule, KindDeclaration, Set};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{ModuleReference, Output, Refusal};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn kinds() -> Vec<KindDeclaration> {
    let Ok(Set::Kinds(kinds)) = datom::read(include_str!("../../reference/kinds.datom")) else {
        panic!("the reference kind table is a Kinds setting");
    };
    kinds
}

pub fn front_matter() -> Vec<FrontMatterRule> {
    let Ok(Set::FrontMatter(rules)) =
        datom::read(include_str!("../../reference/front-matter.datom"))
    else {
        panic!("the reference front matter table is a FrontMatter setting");
    };
    rules
}

pub fn reference(selector: &str) -> ModuleReference {
    Kinds(kinds()).reference(selector).unwrap()
}

pub fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

/// The answer to one request, or its refusal.
pub fn answer<T>(answer: Result<T, Output>) -> Result<T, Refusal> {
    answer.map_err(|output| match output {
        Output::Rejected(refusal) => refusal,
        other => panic!("expected a refusal, found {other:?}"),
    })
}

/// Declares every file kind/subject/version.md that stands in a repository.
pub fn declare(root: &Path) {
    let within = |directory: &Path| {
        let mut paths: Vec<_> = fs::read_dir(directory)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        paths
    };
    let mut declarations = String::new();
    for kind in kinds() {
        let kind = kind.module_kind.0;
        for subject in within(&root.join(kind.to_lowercase())) {
            for file in within(&subject) {
                let version = file.file_stem().unwrap().to_str().unwrap();
                let number = match version.contains('.') {
                    true => format!("Number.{{ {} }}", version.replace('.', " ")),
                    false => format!("Single.{version}"),
                };
                declarations += &format!(
                    "  {{ {{ {kind} {} {number} }} {} }}\n",
                    subject.file_name().unwrap().to_str().unwrap(),
                    file.strip_prefix(root).unwrap().display()
                );
            }
        }
    }
    fs::write(root.join("modules.datom"), format!("[\n{declarations}]\n")).unwrap();
}

pub struct Place(tempfile::TempDir);

impl Place {
    /// Three repositories, `psyche`, `mind` and `field`, that hold and
    /// declare these files, `psyche/intent/seat/0.1.0.md` being psyche's.
    pub fn holding(files: &[(&str, &str)]) -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        for (root, revision) in [("psyche", "a"), ("mind", "b"), ("field", "c")] {
            place.write(&format!("{root}/.git/HEAD"), &revision.repeat(40));
        }
        fs::create_dir(place.path("flows")).unwrap();
        for (file, text) in files {
            place.write(file, text);
        }
        place.declare();
        place
    }

    pub fn declare(&self) {
        for root in ["psyche", "mind", "field"] {
            declare(&self.path(root));
        }
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.0.path().join(file)
    }

    pub fn write(&self, file: &str, text: &str) {
        let path = self.path(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn sources(&self) -> SourceConfiguration {
        SourceConfiguration {
            roots: ["psyche", "mind", "field"].map(|root| self.path(root)),
            kinds: Kinds(kinds()),
            front_matter: front_matter(),
        }
    }

    pub fn registry(&self) -> Registry {
        self.sources().standing().unwrap()
    }

    pub fn curriculum(&self) -> Curriculum {
        Curriculum {
            registry: self.registry(),
            roles_file: Some(self.path("roles.datom")),
            records_root: self.path("flows"),
        }
    }
}
