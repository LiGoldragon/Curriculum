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
pub enum DeclaredNumber {
    Single(signal_curriculum_nexus::Version),
    Number(signal_curriculum_nexus::Number),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DeclaredModuleIdentity {
    pub module_kind: signal_curriculum_nexus::ModuleKind,
    pub module_subject: signal_curriculum_nexus::ModuleSubject,
    pub declared_number: DeclaredNumber,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModuleDeclaration {
    pub declared_module_identity: DeclaredModuleIdentity,
    pub module_file: signal_curriculum_nexus::ModuleFile,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModuleDeclarations(pub alloc::vec::Vec<ModuleDeclaration>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SkillDirectory {
    Claude,
    Agents,
    Codex,
    Pi,
    OpenCode,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct DeploymentDestination(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for DeploymentDestination {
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
pub struct RepositoryRevision {
    pub repository_name: signal_curriculum_nexus::RepositoryName,
    pub source_revision: signal_curriculum_nexus::SourceRevision,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct PublishedInventoryDigest(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for PublishedInventoryDigest {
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
pub struct PublishedContentDigest(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for PublishedContentDigest {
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
pub struct RendererVersion(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for RendererVersion {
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
pub struct ProjectionCandidate {
    pub deployment_destination: DeploymentDestination,
    pub repository_revision_vector: alloc::vec::Vec<RepositoryRevision>,
    pub published_inventory_digest: PublishedInventoryDigest,
    pub published_content_digest: PublishedContentDigest,
    pub renderer_version: RendererVersion,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DescriptionModule(pub signal_curriculum_nexus::ModuleReference);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ContextModules(pub alloc::vec::Vec<signal_curriculum_nexus::ModuleReference>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModelRolesModule(pub signal_curriculum_nexus::ModuleReference);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct ModelsFile(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for ModelsFile {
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
pub struct ModelsVariant(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for ModelsVariant {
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
pub struct ModelsSource {
    pub models_file: ModelsFile,
    pub models_variant_vector: alloc::vec::Vec<ModelsVariant>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum PacketModel {
    Role(signal_curriculum_nexus::WorkRole),
    Model(signal_curriculum_nexus::ModelName),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SurfaceModels {
    pub surface: signal_curriculum_nexus::Surface,
    pub model_name_vector: alloc::vec::Vec<signal_curriculum_nexus::ModelName>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RoleDefinition {
    pub role_name: signal_curriculum_nexus::RoleName,
    pub surface: signal_curriculum_nexus::Surface,
    pub packet_model: PacketModel,
    pub effort: signal_curriculum_nexus::Effort,
    pub permission: signal_curriculum_nexus::Permission,
    pub description_module: DescriptionModule,
    pub context_modules: ContextModules,
    pub role_tools: signal_curriculum_nexus::RoleTools,
    pub role_callers: signal_curriculum_nexus::RoleCallers,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Roles {
    pub model_roles_module: ModelRolesModule,
    pub models_source: ModelsSource,
    pub surface_models_vector: alloc::vec::Vec<SurfaceModels>,
    pub role_definition_vector: alloc::vec::Vec<RoleDefinition>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModelRoles {
    pub model_name: signal_curriculum_nexus::ModelName,
    pub work_role_vector: alloc::vec::Vec<signal_curriculum_nexus::WorkRole>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModelRolesTable(pub alloc::vec::Vec<ModelRoles>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ConfigureModel {
    pub model_name: signal_curriculum_nexus::ModelName,
    pub model_id: signal_curriculum_nexus::ModelId,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ConfiguredModels(pub alloc::vec::Vec<ConfigureModel>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct FenceCount(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TableFences_Data {
    pub model_roles_module: ModelRolesModule,
    pub fence_count: FenceCount,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TableUndecodable_Data {
    pub model_roles_module: ModelRolesModule,
    pub diagnostic: signal_curriculum_nexus::Diagnostic,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct HeldTwice_Data {
    pub work_role: signal_curriculum_nexus::WorkRole,
    pub model_name_vector: alloc::vec::Vec<signal_curriculum_nexus::ModelName>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModelsUnreadable_Data {
    pub models_file: ModelsFile,
    pub diagnostic: signal_curriculum_nexus::Diagnostic,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum ModelFinding {
    TableNotHeld(ModelRolesModule),
    TableFences(TableFences_Data),
    TableUndecodable(TableUndecodable_Data),
    HeldTwice(HeldTwice_Data),
    ModelsUnreadable(ModelsUnreadable_Data),
    Unfurnished(signal_curriculum_nexus::Refusal),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RepositorySnapshot {
    pub repository_name: signal_curriculum_nexus::RepositoryName,
    pub source_root: signal_curriculum_nexus::SourceRoot,
    pub source_revision: signal_curriculum_nexus::SourceRevision,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ContextSnapshots {
    pub first_repository_snapshot: RepositorySnapshot,
    pub second_repository_snapshot: RepositorySnapshot,
    pub third_repository_snapshot: RepositorySnapshot,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum OfflineContextRequest {
    Inspect(ContextSnapshots),
    Resolve(OfflineContextSelection),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct OfflineContextSelection {
    pub context_snapshots: ContextSnapshots,
    pub module_selector_vector: alloc::vec::Vec<signal_curriculum_nexus::ModuleSelector>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct DeclaredModuleName(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for DeclaredModuleName {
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
pub enum SkillProjection {
    Projected,
    NotProjected,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct AdmittedModule {
    pub declared_module_name: DeclaredModuleName,
    pub module_identity: signal_curriculum_nexus::ModuleIdentity,
    pub repository_name: signal_curriculum_nexus::RepositoryName,
    pub source_revision: signal_curriculum_nexus::SourceRevision,
    pub source_relative_path: signal_curriculum_nexus::SourceRelativePath,
    pub source_sha256: signal_curriculum_nexus::SourceSha256,
    pub skill_projection: SkillProjection,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModuleSelection {
    pub module_selector: signal_curriculum_nexus::ModuleSelector,
    pub admitted_module: AdmittedModule,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum OfflineContextReply {
    Inspected(alloc::vec::Vec<AdmittedModule>),
    Resolved(alloc::vec::Vec<ModuleSelection>),
}
#[rustfmt::skip]
impl ::signal::Contracted for DeclaredNumber {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7933964058248060014i64),
        &[
            <::signal_curriculum_nexus::Version as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Number as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DeclaredModuleIdentity {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7974647864539297651i64),
        &[
            <::signal_curriculum_nexus::ModuleKind as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModuleSubject as ::signal::Contracted>::CONTRACT_DIGEST,
            <DeclaredNumber as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModuleDeclaration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4132101753179866238i64),
        &[
            <DeclaredModuleIdentity as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModuleFile as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModuleDeclarations {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2673376278919705686i64),
        &[<ModuleDeclaration as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SkillDirectory {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-2505507812395566141i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DeploymentDestination {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7228687753535338750i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RepositoryRevision {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2891409962120200038i64),
        &[
            <::signal_curriculum_nexus::RepositoryName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRevision as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PublishedInventoryDigest {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-883737189961861905i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PublishedContentDigest {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7945776715414604770i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RendererVersion {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(4842576027905375950i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ProjectionCandidate {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4747945827312339045i64),
        &[
            <DeploymentDestination as ::signal::Contracted>::CONTRACT_DIGEST,
            <RepositoryRevision as ::signal::Contracted>::CONTRACT_DIGEST,
            <PublishedInventoryDigest as ::signal::Contracted>::CONTRACT_DIGEST,
            <PublishedContentDigest as ::signal::Contracted>::CONTRACT_DIGEST,
            <RendererVersion as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DescriptionModule {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(4641333029521790971i64),
        &[
            <::signal_curriculum_nexus::ModuleReference as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ContextModules {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(4195105786938925144i64),
        &[
            <::signal_curriculum_nexus::ModuleReference as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelRolesModule {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4953808974941175515i64),
        &[
            <::signal_curriculum_nexus::ModuleReference as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelsFile {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(30053893263134721i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelsVariant {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7173871203194905456i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelsSource {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-248946362531643949i64),
        &[
            <ModelsFile as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModelsVariant as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PacketModel {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3338987553988737087i64),
        &[
            <::signal_curriculum_nexus::WorkRole as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModelName as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SurfaceModels {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-8932131615179753043i64),
        &[
            <::signal_curriculum_nexus::Surface as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModelName as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RoleDefinition {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7287234225166791762i64),
        &[
            <::signal_curriculum_nexus::RoleName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Surface as ::signal::Contracted>::CONTRACT_DIGEST,
            <PacketModel as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Effort as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Permission as ::signal::Contracted>::CONTRACT_DIGEST,
            <DescriptionModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <ContextModules as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RoleTools as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RoleCallers as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Roles {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(6233708025893633958i64),
        &[
            <ModelRolesModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModelsSource as ::signal::Contracted>::CONTRACT_DIGEST,
            <SurfaceModels as ::signal::Contracted>::CONTRACT_DIGEST,
            <RoleDefinition as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelRoles {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3469820491981275756i64),
        &[
            <::signal_curriculum_nexus::ModelName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::WorkRole as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelRolesTable {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3420880137403532775i64),
        &[<ModelRoles as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ConfigureModel {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5852460275943134397i64),
        &[
            <::signal_curriculum_nexus::ModelName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModelId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ConfiguredModels {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7801111555489820598i64),
        &[<ConfigureModel as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for FenceCount {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3185053294669434162i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModelFinding {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3127919352063617799i64),
        &[
            <ModelRolesModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModelRolesModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <FenceCount as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModelRolesModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Diagnostic as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::WorkRole as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModelName as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModelsFile as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Diagnostic as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::Refusal as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for RepositorySnapshot {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5553193829555568290i64),
        &[
            <::signal_curriculum_nexus::RepositoryName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRoot as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRevision as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ContextSnapshots {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1148379950001197022i64),
        &[
            <RepositorySnapshot as ::signal::Contracted>::CONTRACT_DIGEST,
            <RepositorySnapshot as ::signal::Contracted>::CONTRACT_DIGEST,
            <RepositorySnapshot as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for OfflineContextRequest {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1625771910598396851i64),
        &[
            <ContextSnapshots as ::signal::Contracted>::CONTRACT_DIGEST,
            <OfflineContextSelection as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for OfflineContextSelection {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5578514440736386234i64),
        &[
            <ContextSnapshots as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModuleSelector as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DeclaredModuleName {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3871204442710847864i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SkillProjection {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4293187242147505683i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for AdmittedModule {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-8405381063029490320i64),
        &[
            <DeclaredModuleName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::ModuleIdentity as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::RepositoryName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRevision as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceRelativePath as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_curriculum_nexus::SourceSha256 as ::signal::Contracted>::CONTRACT_DIGEST,
            <SkillProjection as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ModuleSelection {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2723938654100270381i64),
        &[
            <::signal_curriculum_nexus::ModuleSelector as ::signal::Contracted>::CONTRACT_DIGEST,
            <AdmittedModule as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for OfflineContextReply {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(6262163564280120113i64),
        &[
            <AdmittedModule as ::signal::Contracted>::CONTRACT_DIGEST,
            <ModuleSelection as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
