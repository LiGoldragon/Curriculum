//! The kind table, and how a module is named in writing: `intent:seat:0.1.0`,
//! its kind in lower case, with all three of its numbers or the first ones.

use meta_signal_curriculum_nexus::{KindDeclaration, Placement};
use signal_curriculum_nexus::{
    ModuleIdentity, ModuleKind, ModuleReference, ModuleSelector, ModuleSubject, Number,
    ReferenceVersion, Revision, StartupPlacement, Subversion, SubversionPrefix, Version,
};

/// What a module, or a reference to one, is called in writing.
pub trait Selector {
    fn selector(&self) -> ModuleSelector;
}

/// A number as a file and a title have it, `0.1.0`.
pub(crate) trait Written {
    fn written(&self) -> String;
}

impl Written for Number {
    fn written(&self) -> String {
        format!(
            "{}.{}.{}",
            self.version.0, self.subversion.0, self.revision.0
        )
    }
}

impl Selector for ModuleReference {
    fn selector(&self) -> ModuleSelector {
        let version = match &self.reference_version {
            ReferenceVersion::Single(version) => version.0.to_string(),
            ReferenceVersion::Pair(pair) => format!("{}.{}", pair.version.0, pair.subversion.0),
            ReferenceVersion::Exact(number) => number.written(),
        };
        ModuleSelector(format!(
            "{}:{}:{version}",
            self.module_kind.0.to_ascii_lowercase(),
            self.module_subject.0
        ))
    }
}

impl Selector for ModuleIdentity {
    fn selector(&self) -> ModuleSelector {
        ModuleReference {
            module_kind: self.module_kind.clone(),
            module_subject: self.module_subject.clone(),
            reference_version: ReferenceVersion::Exact(self.number.clone()),
        }
        .selector()
    }
}

/// The kinds a module may have, and where a startup places each.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Kinds(pub Vec<KindDeclaration>);

impl Kinds {
    /// Where a startup places the modules of a kind.
    pub fn placement(&self, kind: &ModuleKind) -> Option<StartupPlacement> {
        let row = self.0.iter().find(|row| row.module_kind == *kind)?;
        Some(match row.placement {
            Placement::System => StartupPlacement::System,
            Placement::Prompt => StartupPlacement::User,
        })
    }

    /// The reference written `intent:seat:0.1`.
    pub fn reference(&self, selector: &str) -> Option<ModuleReference> {
        let [kind, subject, version] = selector.split(':').collect::<Vec<_>>()[..] else {
            return None;
        };
        self.named(|row| row.0.to_ascii_lowercase() == kind, subject, version)
    }

    /// The reference written `{ Intent seat 0.1 }`.
    pub fn datom_reference(&self, datom: &str) -> Option<ModuleReference> {
        let fields = datom.trim().strip_prefix('{')?.strip_suffix('}')?;
        let [kind, subject, version] = fields.split_whitespace().collect::<Vec<_>>()[..] else {
            return None;
        };
        self.named(|row| row.0 == kind, subject, version)
    }

    fn named(
        &self,
        is: impl Fn(&ModuleKind) -> bool,
        subject: &str,
        version: &str,
    ) -> Option<ModuleReference> {
        let row = self.0.iter().find(|row| is(&row.module_kind))?;
        let number = |text: &str| {
            text.parse::<i64>()
                .ok()
                .filter(|number| number.to_string() == text)
        };
        let numbers = version.split('.').map(number).collect::<Option<Vec<_>>>()?;
        Some(ModuleReference {
            module_kind: row.module_kind.clone(),
            module_subject: ModuleSubject(subject.into()),
            reference_version: match numbers[..] {
                [version] => ReferenceVersion::Single(Version(version)),
                [version, subversion] => ReferenceVersion::Pair(SubversionPrefix {
                    version: Version(version),
                    subversion: Subversion(subversion),
                }),
                [version, subversion, revision] => ReferenceVersion::Exact(Number {
                    version: Version(version),
                    subversion: Subversion(subversion),
                    revision: Revision(revision),
                }),
                _ => return None,
            },
        })
    }
}
