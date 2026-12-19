//! The plain fixture helpers, and the front matter read as datom. A test file
//! that reads datom reaches these as `support`, and one that does not reaches
//! the plain ones alone.
#[path = "mod.rs"]
mod plain;
pub use plain::*;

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
