#[cfg(feature = "datom")]
pub mod client;
mod faculty;
pub mod generated;
pub mod memory;
pub mod registry;
pub mod roles;
pub mod service;

pub use registry::{ExpandsSkills, RegistryError, ResolvedSkill, SkillEntry, SkillRegistry};

mod description_block;
pub mod startup;
mod startup_metadata;

pub mod context_render;
pub mod emission;
pub mod refresh;

#[cfg(feature = "datom")]
pub mod publication;
#[cfg(feature = "datom")]
mod publication_types;

#[cfg(feature = "datom")]
pub mod projection;
#[cfg(feature = "datom")]
mod projection_types;
