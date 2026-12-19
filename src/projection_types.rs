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
pub enum ProjectionOutput {
    RolesProjected(i64),
    ProjectionRejected(alloc::string::String),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct CurriculumSocket(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for CurriculumSocket {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ExchangeTimeoutMilliseconds(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct WorkspaceRoot(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for WorkspaceRoot {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct RoleOutputPath(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for RoleOutputPath {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct RoleOutputSha256(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for RoleOutputSha256 {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct ModuleIdentityText(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for ModuleIdentityText {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RoleProjection {
    pub role_selection: signal_curriculum_nexus::RoleSelection,
    pub role_output_path: RoleOutputPath,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RoleProjectionConfiguration {
    pub curriculum_socket: CurriculumSocket,
    pub exchange_timeout_milliseconds: ExchangeTimeoutMilliseconds,
    pub workspace_root: WorkspaceRoot,
    pub role_projection_vector: alloc::vec::Vec<RoleProjection>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct GeneratedRoleOutputs {
    pub role_output_path_vector: alloc::vec::Vec<RoleOutputPath>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RoleSourceProvenance {
    pub module_identity_text: ModuleIdentityText,
    pub repository_name: signal_curriculum_nexus::RepositoryName,
    pub source_revision: signal_curriculum_nexus::SourceRevision,
    pub source_relative_path: signal_curriculum_nexus::SourceRelativePath,
    pub source_sha256: signal_curriculum_nexus::SourceSha256,
    pub body_sha256: signal_curriculum_nexus::BodySha256,
    pub rendered_sha256: signal_curriculum_nexus::RenderedSha256,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RoleOutputProvenance {
    pub role_output_path: RoleOutputPath,
    pub role_name: signal_curriculum_nexus::RoleName,
    pub surface: signal_curriculum_nexus::Surface,
    pub role_output_sha256: RoleOutputSha256,
    pub description_payload_sha256: signal_curriculum_nexus::DescriptionPayloadSha256,
    pub context_payload_sha256: signal_curriculum_nexus::ContextPayloadSha256,
    pub role_source_provenance_vector: alloc::vec::Vec<RoleSourceProvenance>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct GeneratedRoleProvenance {
    pub role_output_provenance_vector: alloc::vec::Vec<RoleOutputProvenance>,
}
#[rustfmt::skip]
impl ::signal::Contracted for ProjectionOutput {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3528098288679976429i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for CurriculumSocket {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8918381856971056171i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ExchangeTimeoutMilliseconds {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5162652848494471046i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for WorkspaceRoot {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5778987896909513738i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleOutputPath {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2196957896986469379i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleOutputSha256 {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1743632436336423649i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModuleIdentityText {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1531669658057287632i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleProjection {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-2546323248489537349i64),
        &[
            <::signal_curriculum_nexus::RoleSelection as ::signal::Contracted>::CONTRACT_DIGEST,
            <RoleOutputPath as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleProjectionConfiguration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1698716411309453264i64),
        &[
            <CurriculumSocket as ::signal::Contracted>::CONTRACT_DIGEST,
            <ExchangeTimeoutMilliseconds as ::signal::Contracted>::CONTRACT_DIGEST,
            <WorkspaceRoot as ::signal::Contracted>::CONTRACT_DIGEST,
            <RoleProjection as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for GeneratedRoleOutputs {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2335797765368971058i64),
        &[<RoleOutputPath as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleSourceProvenance {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2954541824131033893i64),
        &[
            <ModuleIdentityText as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RepositoryName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRevision as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRelativePath as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::BodySha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RenderedSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleOutputProvenance {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7649111581523938898i64),
        &[
            <RoleOutputPath as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RoleName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Surface as ::signal::Contracted>::CONTRACT_DIGEST,
            <RoleOutputSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::DescriptionPayloadSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ContextPayloadSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <RoleSourceProvenance as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for GeneratedRoleProvenance {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5642130999868968729i64),
        &[<RoleOutputProvenance as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
