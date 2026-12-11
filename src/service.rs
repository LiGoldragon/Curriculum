use crate::{
    memory::SkillMemory,
    registry::{ModuleReferenceConversion, ReferenceText, ResolvedSkill, SkillRegistry},
    startup::records_directory,
};
use nexus::{Admission, Changed, MemoryHandle, Nexus, Operating, Remembering, Signaling};
use signal_curriculum_nexus::{
    Answerable, Answering, Input, MatchedStartupComposition, MatchedStartupSelection, Module,
    ModuleDescription, ModuleIdentity, ModuleReference, Output, Refusal, RegistryFailure,
    ResolvedModule, RoleComposition, RoleSelection, Setting, StartupComposition, StartupRefusal,
    StartupSelection,
};
use std::path::PathBuf;

/// Writes why the Nexus did not open, to the journal, as the failure's datom text.
#[cfg(feature = "datom")]
fn report_failure(failure: &impl datom_codec::Datomizable) {
    eprintln!("{}", crate::client::PresentsOutput::datom_text(failure));
}

/// The datom text needs the datom feature; without it the derived Debug is written.
#[cfg(not(feature = "datom"))]
fn report_failure(failure: &impl std::fmt::Debug) {
    eprintln!("{failure:?}");
}

/// Curriculum's memory is the roles its roles file declared when it opened.
/// It is read once, at start, and never changed or stored.
impl Remembering for SkillMemory {
    type Change = ();
    type Reading = ();
    type Remembered = SkillMemory;
    fn open(admission: Admission) -> Option<Self> {
        if admission.directory() != CurriculumNexus::directory() {
            return None;
        }
        let registry = SkillRegistry::from_environment()
            .map_err(|failure| report_failure(&failure))
            .ok()?;
        // Interim, until Curriculum has an observer surface: each declaration
        // that put no module in the registry is written to stderr at start,
        // so it reaches the journal.
        for report in registry.reports() {
            eprintln!("{report}");
        }
        let roles_option = crate::roles::read_declared()
            .map_err(|failure| report_failure(&failure))
            .ok()?;
        Some(Self { roles_option })
    }
    fn change(&mut self, _: ()) -> Changed {
        Changed::Failed
    }
    fn read(&self, _: ()) -> SkillMemory {
        self.clone()
    }
}

/// What answers one input: the registry as its sources stand when the input
/// arrives, and the memory.
pub struct Curriculum {
    registry: SkillRegistry,
    memory: SkillMemory,
}

impl Curriculum {
    fn resolve_references(
        &self,
        requested: &[ModuleReference],
    ) -> Result<Vec<ResolvedSkill>, Refusal> {
        for reference in requested {
            reference
                .reference_text()
                .map_err(Refusal::InvalidRequest)?;
        }
        let selected = requested
            .iter()
            .map(|reference| self.registry.resolve_held(reference))
            .collect::<Result<Vec<_>, _>>()?;
        self.registry
            .expand_bindings(selected)
            .map_err(Refusal::SourceIntegrity)
    }
}

impl Answering for Curriculum {
    fn modules(&self) -> Result<Vec<Module>, Output> {
        self.registry
            .listed_modules()
            .map_err(|failure| Output::Rejected(Refusal::SourceIntegrity(failure)))
    }

    fn modules_verbose(&self) -> Result<Vec<ModuleDescription>, Output> {
        self.registry
            .listed_modules_verbose()
            .map_err(|failure| Output::Rejected(Refusal::SourceIntegrity(failure)))
    }

    fn resolve_skills(
        &self,
        module_reference_vector: &Vec<ModuleReference>,
    ) -> Result<Vec<ModuleIdentity>, Output> {
        Ok(self
            .resolve_references(module_reference_vector)
            .map_err(Output::Rejected)?
            .into_iter()
            .map(|skill| skill.identity)
            .collect())
    }

    fn resolve_sources(
        &self,
        module_reference_vector: &Vec<ModuleReference>,
    ) -> Result<Vec<ResolvedModule>, Output> {
        self.resolve_references(module_reference_vector)
            .map_err(Output::Rejected)?
            .into_iter()
            .map(|skill| self.registry.describe(&skill))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|failure| Output::Rejected(Refusal::SourceIntegrity(failure)))
    }

    fn compose_startup(
        &self,
        startup_selection: &StartupSelection,
    ) -> Result<StartupComposition, Output> {
        let records_root = records_directory()
            .map_err(|failure| Output::Rejected(Refusal::RegistryUnavailable(failure)))?;
        crate::startup::compose(&self.registry, &records_root, startup_selection)
            .map_err(Output::Rejected)
    }

    fn compose_role(&self, role_selection: &RoleSelection) -> Result<RoleComposition, Output> {
        let roles = self.memory.roles_option.as_ref().ok_or(Output::Rejected(
            Refusal::RegistryUnavailable(RegistryFailure::Unset(Setting::Roles)),
        ))?;
        crate::roles::compose(&self.registry, roles, role_selection).map_err(Output::Rejected)
    }

    /// The typed startup on the ordinary wire: the one matched composition,
    /// refused through `Rejected` with the refusal that matches its own.
    fn compose_matched_startup(
        &self,
        matched_startup_selection: &MatchedStartupSelection,
    ) -> Result<MatchedStartupComposition, Output> {
        let records_root = records_directory()
            .map_err(|failure| Output::Rejected(Refusal::RegistryUnavailable(failure)))?;
        crate::compose_matched_startup(
            &self.registry,
            &records_root,
            matched_startup_selection.clone(),
        )
        .map_err(|refusal| Output::Rejected(refusal.ordinary()))
    }
}

/// A refused matched startup, as the refusal the ordinary wire answers.
trait RefusesOrdinarily {
    fn ordinary(self) -> Refusal;
}

impl RefusesOrdinarily for StartupRefusal {
    fn ordinary(self) -> Refusal {
        match self {
            StartupRefusal::InvalidSelection(fault) => Refusal::InvalidRequest(fault),
            // The selector was read as a reference for it to be found unheld.
            StartupRefusal::Unheld(selector) => match selector.0.as_str().module_reference() {
                Ok(reference) => Refusal::UnknownModule(reference),
                Err(fault) => Refusal::InvalidRequest(fault),
            },
            StartupRefusal::RecordMissing(failure) => Refusal::RecordMissing(failure),
            StartupRefusal::RegistryUnavailable(failure) => Refusal::RegistryUnavailable(failure),
            StartupRefusal::SourceIntegrity(failure) => Refusal::SourceIntegrity(failure),
        }
    }
}

pub struct CurriculumOperation;
impl Operating<SkillMemory> for CurriculumOperation {
    type Operation = Input;
    type Outcome = Output;
    async fn perform(&mut self, input: Input, memory: &MemoryHandle<SkillMemory>) -> Output {
        let Some(memory) = memory.read(()).await else {
            return Output::Rejected(Refusal::MemoryUnavailable);
        };
        let registry = match SkillRegistry::from_environment() {
            Ok(registry) => registry,
            Err(failure) => return Output::Rejected(Refusal::RegistryUnavailable(failure)),
        };
        input.answer(&Curriculum { registry, memory })
    }
}

pub struct CurriculumSignal;

impl Signaling for CurriculumSignal {
    type Query = Input;
    type Response = Output;
    type Operation = Input;
    type Outcome = Output;

    fn decode(&self, frame: &[u8]) -> Option<Self::Query> {
        rkyv::from_bytes::<Input, rkyv::rancor::Error>(frame).ok()
    }

    fn encode(&self, response: Self::Response) -> Vec<u8> {
        rkyv::to_bytes::<rkyv::rancor::Error>(&response)
            .map(|frame| frame.to_vec())
            .unwrap_or_default()
    }

    fn intend(&self, input: Self::Query) -> Self::Operation {
        input
    }

    fn answer(&self, output: Self::Outcome) -> Self::Response {
        output
    }

    fn undecodable(&self) -> Self::Response {
        Output::Rejected(Refusal::Undecodable)
    }
}

pub struct CurriculumNexus;

impl Nexus for CurriculumNexus {
    type Memory = SkillMemory;
    type Operation = CurriculumOperation;
    type Signal = CurriculumSignal;

    fn signal() -> Self::Signal {
        CurriculumSignal
    }

    fn operation() -> Self::Operation {
        CurriculumOperation
    }

    fn directory() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/run"))
            .join("curriculum")
    }

    fn socket_path() -> PathBuf {
        Self::directory().join("curriculum.sock")
    }
}

#[cfg(test)]
mod tests {
    use signal_curriculum_nexus::{
        Input, ModuleIdentity, ModuleKind, ModuleReference, ModuleSubject, Number, Output,
        ReferenceVersion, Refusal, Revision, Subversion, Version,
    };

    use super::CurriculumSignal;
    use nexus::Signaling;

    #[test]
    fn a_frame_that_does_not_decode_is_answered_undecodable() {
        assert_eq!(
            CurriculumSignal.undecodable(),
            Output::Rejected(Refusal::Undecodable)
        );
    }

    fn identity(kind: ModuleKind, subject: &str) -> ModuleIdentity {
        ModuleIdentity {
            module_kind: kind,
            module_subject: ModuleSubject(subject.into()),
            number: Number {
                version: Version(0),
                subversion: Subversion(0),
                revision: Revision(0),
            },
        }
    }

    #[test]
    fn signal_decodes_and_answers_only_archived_types() {
        let input = Input::ResolveSkills(vec![ModuleReference {
            module_kind: ModuleKind::Knowledge,
            module_subject: ModuleSubject("main-flow".into()),
            reference_version: ReferenceVersion::Single(Version(0)),
        }]);
        let encoded = rkyv::to_bytes::<rkyv::rancor::Error>(&input).expect("archive input");
        assert_eq!(CurriculumSignal.decode(&encoded), Some(input));
        assert_eq!(
            CurriculumSignal.answer(Output::SkillsResolved(vec![identity(
                ModuleKind::Spirit,
                "core"
            )])),
            Output::SkillsResolved(vec![identity(ModuleKind::Spirit, "core")])
        );
    }
}

/// Each refusal the Nexus answers is the contract's own, built from a fault of the request,
/// of the sources or of a held module.
#[cfg(all(test, feature = "datom"))]
mod refusals {
    use super::*;
    use crate::registry::{ModuleIdentityConversion, ModuleReferenceConversion};
    use signal_curriculum_nexus::{
        CallerFaculty, DeclaredSelector, FacultyDomain, FacultyRole, Flow_Data, FlowId,
        HeldModule_Data, IntegrityFailure, ModuleFault, ModuleSelector, RecordFailure, RecordFault,
        ReferenceVersion, RequestFault, RoleName, SourceFailure, StartupRefusal, Surface, Version,
    };
    use std::fs;

    fn reference(text: &str) -> ModuleReference {
        text.module_reference().unwrap()
    }

    /// A registry holding one vision module that names a dependency, and the directory it is read from.
    fn curriculum(roles: bool) -> (tempfile::TempDir, Curriculum) {
        let tmp = tempfile::tempdir().unwrap();
        let roots = ["psyche", "mind", "field"].map(|name| tmp.path().join(name));
        for root in &roots {
            fs::create_dir(root).unwrap();
            fs::write(root.join("modules.datom"), "[]").unwrap();
        }
        fs::write(
            roots[0].join("modules.datom"),
            "[ { { Vision base Single.0 } vision/base/0.md } { { Vision top Single.0 } vision/top/0.md } ]",
        )
        .unwrap();
        fs::create_dir_all(roots[0].join("vision/base")).unwrap();
        fs::create_dir_all(roots[0].join("vision/top")).unwrap();
        fs::write(roots[0].join("vision/base/0.md"), "Base.\n").unwrap();
        fs::write(
            roots[0].join("vision/top/0.md"),
            "---\ndependencies: [vision:base:0]\n---\nTop.\n",
        )
        .unwrap();
        let registry = SkillRegistry::from_context_repositories(
            &roots,
            &["a".repeat(40), "b".repeat(40), "c".repeat(40)],
        )
        .unwrap();
        let memory = SkillMemory {
            roles_option: roles.then(|| crate::generated::Roles {
                role_definition_vector: vec![],
            }),
        };
        (tmp, Curriculum { registry, memory })
    }

    fn refused<T: std::fmt::Debug>(answer: Result<T, Output>) -> Refusal {
        match answer {
            Err(Output::Rejected(refusal)) => refusal,
            other => panic!("expected a refusal, found {other:?}"),
        }
    }

    #[test]
    fn a_reference_that_cannot_be_spelled_is_an_invalid_request_and_an_absent_one_an_unknown_module()
     {
        let (_tmp, curriculum) = curriculum(false);
        let negative = ModuleReference {
            reference_version: ReferenceVersion::Single(Version(-1)),
            ..reference("vision:base:0")
        };
        for answer in [
            refused(curriculum.resolve_skills(&vec![negative.clone()])),
            refused(curriculum.resolve_sources(&vec![negative.clone()])),
        ] {
            assert_eq!(
                answer,
                Refusal::InvalidRequest(RequestFault::InvalidReference(negative.clone()))
            );
        }
        let absent = reference("vision:absent:0");
        assert_eq!(
            refused(curriculum.resolve_skills(&vec![absent.clone()])),
            Refusal::UnknownModule(absent)
        );
        assert_eq!(
            curriculum
                .resolve_skills(&vec![reference("vision:top:0")])
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_dependency_no_longer_held_refuses_the_closure_and_a_cycle_does_too() {
        let (_tmp, mut curriculum) = curriculum(false);
        let top = "vision:top:0".module_identity().unwrap();
        curriculum.registry.drop_entry("vision:base:0");
        assert_eq!(
            refused(curriculum.resolve_skills(&vec![reference("vision:top:0")])),
            Refusal::SourceIntegrity(IntegrityFailure::Closure(SourceFailure::UnheldDependency(
                signal_curriculum_nexus::UnheldDependency_Data {
                    module_identity: top.clone(),
                    module_selector: ModuleSelector("vision:base:0".into()),
                }
            )))
        );
        let (_tmp, mut curriculum) = self::curriculum(false);
        curriculum.registry.depend("vision:base:0", "vision:top:0");
        assert_eq!(
            refused(curriculum.resolve_skills(&vec![reference("vision:top:0")])),
            Refusal::SourceIntegrity(IntegrityFailure::Closure(SourceFailure::DependencyCycle(
                top
            )))
        );
    }

    #[test]
    fn a_source_changed_since_admission_refuses_as_the_held_module() {
        let (tmp, curriculum) = curriculum(false);
        fs::write(tmp.path().join("psyche/vision/base/0.md"), "Changed.\n").unwrap();
        let held = Refusal::SourceIntegrity(IntegrityFailure::HeldModule(HeldModule_Data {
            module_identity: "vision:base:0".module_identity().unwrap(),
            module_fault: ModuleFault::SourceChanged,
        }));
        assert_eq!(
            Refusal::SourceIntegrity(curriculum.registry.listed_modules().unwrap_err()),
            held
        );
        assert_eq!(refused(curriculum.modules()), held);
        assert_eq!(refused(curriculum.modules_verbose()), held);
        assert_eq!(
            refused(curriculum.resolve_sources(&vec![reference("vision:base:0")])),
            held
        );
    }

    #[test]
    fn a_role_is_unknown_or_the_roles_are_unset() {
        let selection = RoleSelection {
            role_name: RoleName("worker".into()),
            surface: Surface::PiAgent,
        };
        let (_tmp, curriculum) = curriculum(false);
        assert_eq!(
            refused(curriculum.compose_role(&selection)),
            Refusal::RegistryUnavailable(RegistryFailure::Unset(Setting::Roles))
        );
        let (_tmp, curriculum) = self::curriculum(true);
        assert_eq!(
            refused(curriculum.compose_role(&selection)),
            Refusal::UnknownRole(selection)
        );
    }

    #[test]
    fn a_refused_matched_startup_is_the_ordinary_refusal_of_the_same_kind() {
        let held = IntegrityFailure::TooManyModules;
        let flow = RecordFailure::Flow(Flow_Data {
            flow_id: FlowId("absent".into()),
            record_fault: RecordFault::NoFlowDirectory,
        });
        let registry = RegistryFailure::Unset(Setting::RecordsDirectory);
        assert_eq!(
            StartupRefusal::InvalidSelection(RequestFault::NothingSelected).ordinary(),
            Refusal::InvalidRequest(RequestFault::NothingSelected)
        );
        assert_eq!(
            StartupRefusal::Unheld(ModuleSelector("vision:absent:2.3".into())).ordinary(),
            Refusal::UnknownModule(reference("vision:absent:2.3"))
        );
        assert_eq!(
            StartupRefusal::RecordMissing(flow.clone()).ordinary(),
            Refusal::RecordMissing(flow)
        );
        assert_eq!(
            StartupRefusal::RegistryUnavailable(registry.clone()).ordinary(),
            Refusal::RegistryUnavailable(registry)
        );
        assert_eq!(
            StartupRefusal::SourceIntegrity(held.clone()).ordinary(),
            Refusal::SourceIntegrity(held)
        );
    }

    #[test]
    fn a_matched_startup_refused_on_the_ordinary_wire_names_what_was_wrong() {
        let (tmp, curriculum) = curriculum(false);
        let selection = MatchedStartupSelection {
            caller_faculty: CallerFaculty {
                faculty_role: FacultyRole("Code".into()),
                faculty_domain: FacultyDomain("Testing".into()),
            },
            target: signal_curriculum_nexus::Target::Codex,
            declared_selector_vector: vec![DeclaredSelector {
                module_selector: ModuleSelector("vision:absent:0".into()),
                startup_placement: signal_curriculum_nexus::StartupPlacement::User,
            }],
            flow_id_vector: vec![],
        };
        let refusal = crate::compose_matched_startup(&curriculum.registry, tmp.path(), selection)
            .unwrap_err()
            .ordinary();
        assert_eq!(
            refusal,
            Refusal::UnknownModule(reference("vision:absent:0"))
        );
    }
}
