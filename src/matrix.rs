#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct StoredConfiguration {
    pub configuration_revision: meta_signal_curriculum_nexus::ConfigurationRevision,
    pub set_vector: alloc::vec::Vec<meta_signal_curriculum_nexus::Set>,
}
#[rustfmt::skip]
impl ::signal::Contracted for StoredConfiguration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-451793143686231015i64),
        &[
            <::meta_signal_curriculum_nexus::ConfigurationRevision as ::signal::Contracted>::CONTRACT_DIGEST,
            <::meta_signal_curriculum_nexus::Set as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
