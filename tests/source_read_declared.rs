//! Declarations a registry is read from: a missing, misplaced or unreadable
//! `modules.datom`, and the modules it declares that fail by their own front
//! matter.
#[path = "support/sources.rs"]
mod sources;
mod support;
use signal_curriculum_nexus::{Diagnostic, SourceFault};
use sources::{Sources, fault_at};
use std::{fs, path::Path};

impl Sources {
    fn declare(&self, declarations: &str, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = self.roots[0].join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fs::write(self.roots[0].join("modules.datom"), declarations).unwrap();
    }
}

mod declared {
    use super::*;
    use signal_curriculum_nexus::{FrontmatterFault, ModuleFault};

    #[test]
    fn declarations_that_are_missing_not_a_file_or_not_datom_are_refused_by_the_file() {
        let sources = Sources::empty();
        assert!(sources.refreshed().is_ok());
        let declarations = sources.roots[0].join("modules.datom");

        fs::remove_file(&declarations).unwrap();
        assert!(matches!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::Unreadable(Diagnostic(_))
        ));

        fs::create_dir(&declarations).unwrap();
        assert_eq!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::DeclarationsNotFile
        );

        fs::remove_dir(&declarations).unwrap();
        fs::write(&declarations, "{ not a vector }").unwrap();
        assert!(matches!(
            fault_at(
                sources.refreshed().err().unwrap(),
                Path::new("psyche/modules.datom")
            ),
            SourceFault::DeclarationsUnparsable(Diagnostic(_))
        ));
    }

    #[test]
    fn a_module_source_that_is_malformed_is_refused_at_its_file_by_its_frontmatter_fault() {
        for (source, fault) in [
            (
                "---\ndescription: unterminated\n",
                FrontmatterFault::Unterminated,
            ),
            (
                "---\ndescription: empty\n---\n   \n",
                FrontmatterFault::EmptyBody,
            ),
            (
                "---\nvisibility: legacy-harness\nvisibility: start\n---\nBody.\n",
                FrontmatterFault::DuplicateVisibility,
            ),
            (
                "---\ndependencies: vision:other:0\n---\nBody.\n",
                FrontmatterFault::DependenciesNotList,
            ),
            (
                "---\ndependencies: [not-a-reference]\n---\nBody.\n",
                FrontmatterFault::InvalidDependency,
            ),
        ] {
            let sources = Sources::empty();
            sources.declare(
                "[ { { Vision topic Single.0 } vision/topic/0.md } ]",
                &[("vision/topic/0.md", source)],
            );
            assert_eq!(
                fault_at(
                    support::refused(sources.refreshed()),
                    Path::new("psyche/vision/topic/0.md")
                ),
                SourceFault::ModuleFault(ModuleFault::FrontmatterFault(fault)),
                "{source}"
            );
        }
    }
}
