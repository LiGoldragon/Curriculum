//! Curriculum: the module registry, and the Nexus that answers from it.
//!
//! The Nexus stands on nexus-serving: a meta socket where its configuration
//! is set and observed, kept in its Matrix, and a public socket, published
//! once the configuration is Ready, where modules, startups and roles are
//! composed. Its translator speaks text for both. The modules are read from
//! the context repositories as they stand; bringing those up to date is
//! somebody else's work.

#[cfg(feature = "datom")]
pub mod client;
mod faculty;
pub mod generated;
pub mod model_table;
pub mod registry;
pub mod roles;
pub mod service;

pub use registry::{ExpandsSkills, ResolvedSkill, SkillEntry, SkillRegistry};

mod description_block;
pub mod startup;
mod startup_metadata;

pub mod context_render;

pub mod configuration;
pub mod deployment;
pub mod matrix;
pub mod naming;
pub mod serving;
pub mod store;
#[cfg(feature = "text")]
pub mod translating;

#[cfg(feature = "datom")]
pub mod publication;
#[cfg(feature = "datom")]
mod publication_types;

#[cfg(feature = "datom")]
pub mod projection;
#[cfg(feature = "datom")]
mod projection_types;
#[cfg(feature = "watch")]
pub mod projection_watch;

mod matched_startup;
pub use matched_startup::compose as compose_matched_startup;
