//! What answers one ordinary input: the registry as its sources stand when
//! the input arrives, the roles held, the models read with the registry, and
//! the directory the remembered flows' records are read from.

use crate::{
    model_table::ModelTable,
    registry::{ReferenceText, ResolvedSkill, SkillRegistry},
    roles::HeldRoles,
};
use signal_curriculum_nexus::{
    Answering, MatchedStartupComposition, MatchedStartupSelection, Module, ModuleDescription,
    ModuleIdentity, ModuleReference, Output, Refusal, ResolvedModule, RoleComposition,
    RoleSelection, StartupComposition, StartupSelection,
};
use std::{path::PathBuf, sync::Arc};

/// What answers one input: the registry read for it, the roles held when it
/// arrived, the models read with the registry, and the records directory
/// configured then.
pub struct Curriculum {
    pub registry: SkillRegistry,
    pub roles: Arc<HeldRoles>,
    pub models: ModelTable,
    pub records_root: PathBuf,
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
        crate::startup::compose(&self.registry, &self.records_root, startup_selection)
            .map_err(Output::Rejected)
    }

    fn compose_role(&self, role_selection: &RoleSelection) -> Result<RoleComposition, Output> {
        let roles = self
            .roles
            .declared()
            .map_err(|failure| Output::Rejected(Refusal::RegistryUnavailable(failure)))?;
        crate::roles::compose(&self.registry, roles, &self.models, role_selection)
            .map_err(Output::Rejected)
    }

    /// The typed startup on the ordinary wire, refused through `Rejected`.
    fn compose_matched_startup(
        &self,
        matched_startup_selection: &MatchedStartupSelection,
    ) -> Result<MatchedStartupComposition, Output> {
        crate::compose_matched_startup(
            &self.registry,
            &self.records_root,
            matched_startup_selection.clone(),
        )
        .map_err(Output::Rejected)
    }
}

/// Each refusal the Nexus answers is the contract's own, built from a fault of the request,
/// of the sources or of a held module.
#[cfg(all(test, feature = "datom"))]
mod refusals {
    use super::*;
    use crate::registry::{ModuleIdentityConversion, ModuleReferenceConversion};
    use signal_curriculum_nexus::{
        CallerFaculty, DeclaredSelector, FacultyDomain, FacultyRole, HeldModule_Data,
        IntegrityFailure, ModuleFault, ModuleSelector, ReferenceVersion, RegistryFailure,
        RequestFault, RoleName, SourceFailure, Surface, Version,
    };
    use std::fs;

    fn reference(text: &str) -> ModuleReference {
        text.module_reference(&crate::registry::test_kinds())
            .unwrap()
    }

    /// A registry holding one vision module that names a dependency, and the directory it is read from.
    fn curriculum(roles: HeldRoles) -> (tempfile::TempDir, Curriculum) {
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
            &crate::registry::test_kind_configuration(),
        )
        .unwrap();
        let records_root = tmp.path().to_owned();
        (
            tmp,
            Curriculum {
                registry,
                roles: Arc::new(roles),
                models: ModelTable::default(),
                records_root,
            },
        )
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
        let (_tmp, curriculum) = curriculum(HeldRoles::Undeclared);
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
        let (_tmp, mut curriculum) = curriculum(HeldRoles::Undeclared);
        let top = "vision:top:0"
            .module_identity(&crate::registry::test_kinds())
            .unwrap();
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
        let (_tmp, mut curriculum) = self::curriculum(HeldRoles::Undeclared);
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
        let (tmp, curriculum) = curriculum(HeldRoles::Undeclared);
        fs::write(tmp.path().join("psyche/vision/base/0.md"), "Changed.\n").unwrap();
        let held = Refusal::SourceIntegrity(IntegrityFailure::HeldModule(HeldModule_Data {
            module_identity: "vision:base:0"
                .module_identity(&crate::registry::test_kinds())
                .unwrap(),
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
    fn a_role_is_unknown_or_the_roles_are_undeclared_or_unloadable() {
        let selection = RoleSelection {
            role_name: RoleName("worker".into()),
            surface: Surface::PiAgent,
        };
        let (_tmp, curriculum) = curriculum(HeldRoles::Undeclared);
        assert_eq!(
            refused(curriculum.compose_role(&selection)),
            Refusal::RegistryUnavailable(RegistryFailure::RolesUndeclared)
        );
        let unloadable =
            RegistryFailure::InvalidRoles(signal_curriculum_nexus::RoleFault::EmptyContext);
        let (_tmp, curriculum) = self::curriculum(HeldRoles::Unloadable(unloadable.clone()));
        assert_eq!(
            refused(curriculum.compose_role(&selection)),
            Refusal::RegistryUnavailable(unloadable)
        );
        let (_tmp, curriculum) = self::curriculum(HeldRoles::Declared(crate::generated::Roles {
            model_roles_module: crate::generated::ModelRolesModule(reference("vision:base:0")),
            models_source: crate::generated::ModelsSource {
                models_file: crate::generated::ModelsFile("models.datom".into()),
                models_variant_vector: vec![],
            },
            surface_models_vector: vec![],
            role_definition_vector: vec![],
        }));
        assert_eq!(
            refused(curriculum.compose_role(&selection)),
            Refusal::UnknownRole(selection)
        );
    }

    #[test]
    fn a_matched_startup_refused_on_the_ordinary_wire_names_what_was_wrong() {
        let (tmp, curriculum) = curriculum(HeldRoles::Undeclared);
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
            edition_option: None,
        };
        let refusal = crate::compose_matched_startup(&curriculum.registry, tmp.path(), selection)
            .unwrap_err();
        assert_eq!(
            refusal,
            Refusal::UnknownModule(reference("vision:absent:0"))
        );
    }
}
