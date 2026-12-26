//! Curriculum: the module registry, and the Nexus that answers from it.
//!
//! The Nexus stands on nexus-serving: a meta socket where its configuration
//! is set and observed, kept in its Matrix, and a public socket, published
//! once the configuration is Ready, where modules, startups and roles are
//! composed. Its translator speaks text for both. The modules are read from
//! the context repositories as they stand; bringing those up to date is
//! somebody else's work.

pub mod datom;
pub mod front_matter;
pub mod generated;
pub mod kinds;
pub mod model_table;
pub mod registry;
pub mod roles;
pub mod service;

pub mod startup;

pub mod configuration;
pub mod deployment;
pub mod matrix;
pub mod naming;
pub mod serving;
pub mod store;
#[cfg(feature = "text")]
pub mod translating;

pub mod projection;
mod projection_types;
