//! The plain fixture helpers, and the front matter read as datom. A test file
//! that reads datom reaches these as `support`, and one that does not reaches
//! the plain ones alone.
#[path = "mod.rs"]
mod plain;
pub use plain::*;

pub fn front_matter() -> Vec<meta_signal_curriculum_nexus::FrontMatterRule> {
    use meta_signal_curriculum_nexus::Set;
    let Ok(Set::FrontMatter(rules)) =
        curriculum::datom::read(include_str!("../../reference/front-matter.datom"))
    else {
        panic!("the reference front matter table is a FrontMatter setting");
    };
    rules
}
