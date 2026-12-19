//! The datom fixture helpers, and a registry read from declared fixture
//! sources.
#[path = "datom.rs"]
mod datom;
pub use datom::*;

use curriculum::registry::SkillRegistry;
use signal_curriculum_nexus::SourceFailure;
use std::path::PathBuf;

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
