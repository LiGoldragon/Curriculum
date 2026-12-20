//! The model each role packet runs. A packet that names a work role takes
//! the model the model-role table gives it: the one datom fence of the
//! module the roles file names, so the table is held in that module alone.
//! A packet that names a model takes that one. Each model's id is read from
//! the Models list Flow is configured from, through the variants the roles
//! file names, and the roles file says which models each surface runs.
//!
//! The table and the list are read at start and when the roles file is set,
//! from the sources as they stand, and with every registry read after its
//! refresh, so an edit to either reaches the next composition. What keeps a packet from its model
//! is a finding, and the packet is refused, never given another model.

use std::collections::BTreeMap;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

use signal_curriculum_nexus::{
    ModelId, ModelName, Refusal, RoleSelection, Unheld_Data, Unrunnable_Data, WorkRole,
};

use crate::{
    generated::{
        ConfiguredModels, HeldTwice_Data, ModelFinding, ModelRolesModule, ModelRolesTable,
        ModelsSource, PacketModel, RoleDefinition, Roles,
    },
    registry::SkillRegistry,
    roles::HeldRoles,
};

/// The models as one registry read found them: which model holds each work
/// role, each model's id, and what kept any packet from its model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelTable {
    holders: BTreeMap<WorkRole, ModelName>,
    ids: BTreeMap<ModelName, ModelId>,
    findings: Vec<ModelFinding>,
}

impl ModelTable {
    /// The models for the roles held, read from the registry and the
    /// models file; none, and nothing found, when no roles are declared.
    pub fn read(registry: &SkillRegistry, roles: &HeldRoles) -> Self {
        match roles.declared() {
            Ok(roles) => Self::assembled(
                roles.model_roles_module.table(registry),
                roles.models_source.configured_models(),
                roles,
            ),
            Err(_) => Self::default(),
        }
    }

    /// The models from the table and the list as read, or what kept each
    /// from being read; every packet of `roles` the result cannot give a
    /// model is a finding.
    pub fn assembled(
        table: Result<ModelRolesTable, ModelFinding>,
        models: Result<ConfiguredModels, ModelFinding>,
        roles: &Roles,
    ) -> Self {
        let mut findings = Vec::new();
        let holders = match table {
            Ok(table) => table.holders(&mut findings),
            Err(finding) => {
                findings.push(finding);
                BTreeMap::new()
            }
        };
        // A model listed with an empty id has no id, and is held as one
        // that is not listed.
        let ids = match models {
            Ok(models) => models
                .0
                .into_iter()
                .filter(|model| !model.model_id.0.is_empty())
                .map(|model| (model.model_name, model.model_id))
                .collect(),
            Err(finding) => {
                findings.push(finding);
                BTreeMap::new()
            }
        };
        let mut table = Self {
            holders,
            ids,
            findings,
        };
        let unfurnished: Vec<ModelFinding> = roles
            .role_definition_vector
            .iter()
            .filter_map(|packet| table.model_id(roles, packet).err())
            .map(ModelFinding::Unfurnished)
            .collect();
        table.findings.extend(unfurnished);
        table
    }

    /// The id of the model `packet` runs: the one holding its work role, or
    /// the one it names. Refused `Unheld` when no model holds the role, and
    /// `Unrunnable` when its surface does not run the model or the model
    /// has no id.
    pub fn model_id(&self, roles: &Roles, packet: &RoleDefinition) -> Result<ModelId, Refusal> {
        let selection = RoleSelection {
            role_name: packet.role_name.clone(),
            surface: packet.surface.clone(),
        };
        let model = match &packet.packet_model {
            PacketModel::Model(model) => model.clone(),
            PacketModel::Role(work_role) => {
                self.holders.get(work_role).cloned().ok_or_else(|| {
                    Refusal::Unheld(Unheld_Data {
                        role_selection: selection.clone(),
                        work_role: work_role.clone(),
                    })
                })?
            }
        };
        let runs = roles.surface_models_vector.iter().any(|surface| {
            surface.surface == packet.surface && surface.model_name_vector.contains(&model)
        });
        self.ids
            .get(&model)
            .filter(|_| runs)
            .cloned()
            .ok_or(Refusal::Unrunnable(Unrunnable_Data {
                role_selection: selection,
                model_name: model,
            }))
    }

    /// What kept the table, the list or a packet from its model.
    pub fn findings(&self) -> &[ModelFinding] {
        &self.findings
    }
}

/// Which model holds each work role. A role named under two models is held
/// by neither, and found.
trait HoldsWorkRoles {
    fn holders(self, findings: &mut Vec<ModelFinding>) -> BTreeMap<WorkRole, ModelName>;
}

impl HoldsWorkRoles for ModelRolesTable {
    fn holders(self, findings: &mut Vec<ModelFinding>) -> BTreeMap<WorkRole, ModelName> {
        let mut named: BTreeMap<WorkRole, Vec<ModelName>> = BTreeMap::new();
        for model in self.0 {
            for work_role in model.work_role_vector {
                named
                    .entry(work_role)
                    .or_default()
                    .push(model.model_name.clone());
            }
        }
        named
            .into_iter()
            .filter_map(|(work_role, mut models)| match models.len() {
                1 => models.pop().map(|model| (work_role, model)),
                _ => {
                    findings.push(ModelFinding::HeldTwice(HeldTwice_Data {
                        work_role,
                        model_name_vector: models,
                    }));
                    None
                }
            })
            .collect()
    }
}

/// The model-role table, read from the one datom fence of the module that
/// holds it.
trait ReadsModelRoles {
    fn table(&self, registry: &SkillRegistry) -> Result<ModelRolesTable, ModelFinding>;
}

impl ReadsModelRoles for ModelRolesModule {
    fn table(&self, registry: &SkillRegistry) -> Result<ModelRolesTable, ModelFinding> {
        let module = registry
            .resolve_held(&self.0)
            .map_err(|refusal| match refusal {
                Refusal::UnknownModule(_) => ModelFinding::TableNotHeld(self.clone()),
                refusal => ModelFinding::TableUnresolved(refusal),
            })?;
        match DatomFences::from(module.body.as_str()).0.as_slice() {
            [fence] => decoding::decoded::<ModelRolesTable>(fence).map_err(|diagnostic| {
                ModelFinding::TableUndecodable(crate::generated::TableUndecodable_Data {
                    model_roles_module: self.clone(),
                    diagnostic,
                })
            }),
            fences => Err(ModelFinding::TableFences(
                crate::generated::TableFences_Data {
                    model_roles_module: self.clone(),
                    fence_count: crate::generated::FenceCount(
                        i64::try_from(fences.len()).expect("a module's fences fit in i64"),
                    ),
                },
            )),
        }
    }
}

/// The datom fences of a Markdown text: the content of each fenced code
/// block whose info string is `datom`, as a CommonMark reader finds the
/// blocks, so a fence shown inside another block or an HTML comment is not
/// one.
struct DatomFences(Vec<String>);

impl From<&str> for DatomFences {
    fn from(text: &str) -> Self {
        let mut fences = Vec::new();
        let mut open: Option<String> = None;
        for event in Parser::new(text) {
            match event {
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                    if info.trim() == "datom" =>
                {
                    open = Some(String::new());
                }
                Event::Text(content) => {
                    if let Some(fence) = open.as_mut() {
                        fence.push_str(&content);
                    }
                }
                Event::End(TagEnd::CodeBlock) => fences.extend(open.take()),
                _ => {}
            }
        }
        Self(fences)
    }
}

/// The Models list, read from its file through the variants that lead to it.
trait ReadsConfiguredModels {
    fn configured_models(&self) -> Result<ConfiguredModels, ModelFinding>;
}

impl ReadsConfiguredModels for ModelsSource {
    fn configured_models(&self) -> Result<ConfiguredModels, ModelFinding> {
        let unreadable = |diagnostic| {
            ModelFinding::ModelsUnreadable(crate::generated::ModelsUnreadable_Data {
                models_file: self.models_file.clone(),
                diagnostic,
            })
        };
        let text = std::fs::read_to_string(&self.models_file.0)
            .map_err(|error| unreadable(signal_curriculum_nexus::Diagnostic(error.to_string())))?;
        decoding::reached::<ConfiguredModels>(&text, &self.models_variant_vector)
            .map_err(unreadable)
    }
}

/// A finding is written as its datom, on one line.
impl std::fmt::Display for ModelFinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", decoding::written(self))
    }
}

#[cfg(feature = "datom")]
mod decoding {
    use crate::{client::PresentsOutput, generated::ModelsVariant, roles::FileBudget};
    use datom_codec::{
        Actualizing, Branchable, Budget, Composable, Composing, DatomForming, Datomizable, Error,
        ErrorKind, ErrorLayer, Form, Path, Potential,
    };
    use protos::{BoundedProtosizable, Compactable, Protosizable, Symbol};
    use signal_curriculum_nexus::Diagnostic;

    /// The value a datom text holds.
    pub fn decoded<T: Composing>(text: &str) -> Result<T, Diagnostic> {
        Potential::<T>::from(text)
            .actualize(&mut Budget::file())
            .map_err(|error| Diagnostic(error.datom_text()))
    }

    /// The value inside a datom text's variants, each named in turn.
    pub fn reached<T: Composing>(text: &str, variants: &[ModelsVariant]) -> Result<T, Diagnostic> {
        let mut budget = Budget::file();
        let diagnostic = |error: Error| Diagnostic(error.datom_text());
        let protos = text
            .to_owned()
            .protosize_with(&mut budget.reader)
            .map_err(|error| {
                diagnostic(Error {
                    layer: ErrorLayer::Protos,
                    path: Path::root(),
                    kind: ErrorKind::Structural(error),
                })
            })?;
        let whole = protos.datom_form(Path::root()).map_err(diagnostic)?;
        let mut datom = &whole;
        for variant in variants {
            datom = match &datom.form {
                Form::Variant(Symbol(name), inner) if *name == variant.0 => inner.as_ref(),
                _ => return Err(Diagnostic(variant.datom_text())),
            };
        }
        datom.compose(&mut budget).map_err(diagnostic)
    }

    /// A value written as its datom, on one line, so the journal takes it
    /// as one entry.
    pub fn written<T: Datomizable>(value: &T) -> String {
        value.datomize(Path::root()).protosize().compact()
    }
}

#[cfg(not(feature = "datom"))]
mod decoding {
    use crate::generated::ModelsVariant;
    use signal_curriculum_nexus::{Diagnostic, SourceFault};

    /// Without the datom feature no datom is read, as no source's
    /// declarations can be.
    pub fn decoded<T>(_text: &str) -> Result<T, Diagnostic> {
        Err(Diagnostic(format!(
            "{:?}",
            SourceFault::DeclarationsUnsupported
        )))
    }

    pub fn reached<T>(_text: &str, _variants: &[ModelsVariant]) -> Result<T, Diagnostic> {
        Err(Diagnostic(format!(
            "{:?}",
            SourceFault::DeclarationsUnsupported
        )))
    }

    pub fn written<T: std::fmt::Debug>(value: &T) -> String {
        format!("{value:?}")
    }
}

#[cfg(all(test, feature = "datom"))]
mod tests {
    use super::*;
    use crate::generated::{
        ConfigureModel, ContextModules, DescriptionModule, ModelsFile, ModelsVariant, SurfaceModels,
    };
    use crate::registry::ModuleReferenceConversion;
    use signal_curriculum_nexus::{Effort, Permission, RoleCallers, RoleName, RoleTools, Surface};

    /// The table as vision:model-roles:0 writes it, with the fences beside it.
    const MODULE: &str = "---\ndescription: A model role.\n---\n\n```mermaid\nflowchart TB\n```\n\n```ethos sketch\nTypes\n[ ModelRoles.{ Model ⟦ Role ⟧ } ]\n```\n\n```datom\n[ { Fable\n    [ Hearer Crystallizer Designer ] }\n  { Opus\n    [ Coordinator Lander Investigator ] }\n  { Sol\n    [ Implementer ] }\n  { Sonnet\n    [ Tester Researcher Gatherer ] }\n  { Haiku\n    [ Publisher Illustrator CommentWatcher ] }\n  { Astra [] }\n  { Luna [] }\n  { Terra [] } ]\n```\n\nAstra holds no role.\n";

    /// The Models list as Flow's authored record holds it.
    const MODELS: &str = "Configure.Models.[ { Astra gpt-6.2-astra } { Fable claude-fable-5-2 } { Haiku claude-haiku-5-5 } { Luna gpt-6-luna } { Opus claude-opus-5-5 } { Sol gpt-6.2-sol } { Sonnet claude-sonnet-5-5 } { Terra gpt-6.1-terra } ]\n";

    fn packet(name: &str, surface: Surface, packet_model: PacketModel) -> RoleDefinition {
        RoleDefinition {
            role_name: RoleName(name.into()),
            surface,
            packet_model,
            effort: Effort::High,
            permission: Permission::Restricted,
            description_module: DescriptionModule(
                "role:description:0"
                    .module_reference(&crate::registry::test_kinds())
                    .unwrap(),
            ),
            context_modules: ContextModules(vec![]),
            role_tools: RoleTools::Inherit,
            role_callers: RoleCallers::Any,
        }
    }

    fn work_role(name: &str) -> PacketModel {
        PacketModel::Role(WorkRole(name.into()))
    }

    fn named(name: &str) -> PacketModel {
        PacketModel::Model(ModelName(name.into()))
    }

    fn roles(packets: Vec<RoleDefinition>) -> Roles {
        let runs = |surface, models: &[&str]| SurfaceModels {
            surface,
            model_name_vector: models
                .iter()
                .map(|model| ModelName((*model).into()))
                .collect(),
        };
        Roles {
            model_roles_module: ModelRolesModule(
                "vision:model-roles:0"
                    .module_reference(&crate::registry::test_kinds())
                    .unwrap(),
            ),
            models_source: ModelsSource {
                models_file: ModelsFile("models.datom".into()),
                models_variant_vector: vec![
                    ModelsVariant("Configure".into()),
                    ModelsVariant("Models".into()),
                ],
            },
            surface_models_vector: vec![
                runs(Surface::ClaudeAgent, &["Fable", "Opus", "Sonnet", "Haiku"]),
                runs(Surface::CodexAgent, &["Astra", "Sol", "Luna", "Terra"]),
            ],
            role_definition_vector: packets,
        }
    }

    fn fenced(module: &str) -> Result<ModelRolesTable, ModelFinding> {
        match DatomFences::from(module).0.as_slice() {
            [fence] => decoding::decoded::<ModelRolesTable>(fence).map_err(|diagnostic| {
                ModelFinding::TableUndecodable(crate::generated::TableUndecodable_Data {
                    model_roles_module: ModelRolesModule(
                        "vision:model-roles:0"
                            .module_reference(&crate::registry::test_kinds())
                            .unwrap(),
                    ),
                    diagnostic,
                })
            }),
            fences => panic!("one datom fence, found {}", fences.len()),
        }
    }

    fn listed(text: &str, roles: &Roles) -> Result<ConfiguredModels, ModelFinding> {
        decoding::reached::<ConfiguredModels>(text, &roles.models_source.models_variant_vector)
            .map_err(|diagnostic| {
                ModelFinding::ModelsUnreadable(crate::generated::ModelsUnreadable_Data {
                    models_file: roles.models_source.models_file.clone(),
                    diagnostic,
                })
            })
    }

    #[test]
    fn the_one_datom_fence_is_the_table_and_its_empty_lists_are_read() {
        let table = fenced(MODULE).expect("the table decodes");
        assert_eq!(table.0.len(), 8);
        assert_eq!(table.0[5].model_name, ModelName("Astra".into()));
        assert!(table.0[5].work_role_vector.is_empty());
        assert_eq!(DatomFences::from("no fence\n").0.len(), 0);
        assert_eq!(
            DatomFences::from("```datom\n[]\n```\n```datom\n[]\n```\n")
                .0
                .len(),
            2
        );
    }

    #[test]
    fn a_datom_fence_shown_inside_another_block_or_a_comment_is_not_one() {
        let shown = "````markdown\n```datom\n[ { Beta [ Tester ] } ]\n```\n````\n";
        let commented = "<!--\n```datom\n[ { Beta [ Tester ] } ]\n```\n-->\n";
        for example in [
            shown,
            commented,
            "~~~\n```datom\n[]\n```\n~~~\n",
            "    ```datom\n    []\n    ```\n",
        ] {
            assert_eq!(DatomFences::from(example).0.len(), 0, "{example}");
        }
        for example in [shown, commented] {
            let beside = format!("{example}\n{MODULE}\n{example}");
            assert_eq!(DatomFences::from(beside.as_str()).0.len(), 1, "{beside}");
            assert_eq!(fenced(&beside), fenced(MODULE));
        }
    }

    #[test]
    fn a_packet_takes_the_model_its_work_role_is_held_by_or_the_one_it_names() {
        let roles = roles(vec![
            packet("tester", Surface::ClaudeAgent, work_role("Tester")),
            packet("book", Surface::ClaudeAgent, work_role("Publisher")),
            packet("read-trivial", Surface::CodexAgent, named("Luna")),
        ]);
        let models = ModelTable::assembled(fenced(MODULE), listed(MODELS, &roles), &roles);
        assert_eq!(models.findings(), &[]);
        let id = |index: usize| {
            models
                .model_id(&roles, &roles.role_definition_vector[index])
                .unwrap()
        };
        assert_eq!(id(0), ModelId("claude-sonnet-5-5".into()));
        assert_eq!(id(1), ModelId("claude-haiku-5-5".into()));
        assert_eq!(id(2), ModelId("gpt-6-luna".into()));
    }

    #[test]
    fn a_packet_its_surface_cannot_run_is_unrunnable_and_found() {
        let roles = roles(vec![
            packet("tester", Surface::CodexAgent, work_role("Tester")),
            packet("read-trivial", Surface::PiAgent, named("Luna")),
            packet("unlisted", Surface::ClaudeAgent, named("Mercury")),
        ]);
        let models = ModelTable::assembled(fenced(MODULE), listed(MODELS, &roles), &roles);
        let unrunnable = |index: usize, model: &str| {
            let packet = &roles.role_definition_vector[index];
            Refusal::Unrunnable(Unrunnable_Data {
                role_selection: RoleSelection {
                    role_name: packet.role_name.clone(),
                    surface: packet.surface.clone(),
                },
                model_name: ModelName(model.into()),
            })
        };
        let refusals = [
            unrunnable(0, "Sonnet"),
            unrunnable(1, "Luna"),
            unrunnable(2, "Mercury"),
        ];
        for (index, refusal) in refusals.iter().enumerate() {
            assert_eq!(
                models.model_id(&roles, &roles.role_definition_vector[index]),
                Err(refusal.clone())
            );
        }
        assert_eq!(
            models.findings(),
            refusals.map(ModelFinding::Unfurnished).as_slice()
        );
    }

    #[test]
    fn a_model_listed_with_an_empty_id_is_unrunnable() {
        let roles = roles(vec![
            packet("statebook", Surface::ClaudeAgent, named("Sonnet")),
            packet("tester", Surface::ClaudeAgent, work_role("Tester")),
        ]);
        let emptied = MODELS.replace("claude-sonnet-5-5", "«»");
        let list = listed(&emptied, &roles).expect("the list is reached");
        assert!(list.0.contains(&ConfigureModel {
            model_name: ModelName("Sonnet".into()),
            model_id: ModelId(String::new()),
        }));
        let models = ModelTable::assembled(fenced(MODULE), Ok(list), &roles);
        let unrunnable = |index: usize| {
            let packet = &roles.role_definition_vector[index];
            Refusal::Unrunnable(Unrunnable_Data {
                role_selection: RoleSelection {
                    role_name: packet.role_name.clone(),
                    surface: packet.surface.clone(),
                },
                model_name: ModelName("Sonnet".into()),
            })
        };
        let refusals = [unrunnable(0), unrunnable(1)];
        for (index, refusal) in refusals.iter().enumerate() {
            assert_eq!(
                models.model_id(&roles, &roles.role_definition_vector[index]),
                Err(refusal.clone())
            );
        }
        assert_eq!(
            models.findings(),
            refusals.map(ModelFinding::Unfurnished).as_slice()
        );
    }

    #[test]
    fn a_role_two_models_claim_or_an_unreadable_table_holds_no_packet() {
        let roles = roles(vec![
            packet("book", Surface::ClaudeAgent, work_role("Publisher")),
            packet("statebook", Surface::ClaudeAgent, named("Sonnet")),
        ]);
        let claimed = MODULE.replace("[ Tester Researcher Gatherer ]", "[ Publisher ]");
        let models = ModelTable::assembled(fenced(&claimed), listed(MODELS, &roles), &roles);
        let unheld = Refusal::Unheld(Unheld_Data {
            role_selection: RoleSelection {
                role_name: RoleName("book".into()),
                surface: Surface::ClaudeAgent,
            },
            work_role: WorkRole("Publisher".into()),
        });
        assert_eq!(
            models.findings(),
            &[
                ModelFinding::HeldTwice(HeldTwice_Data {
                    work_role: WorkRole("Publisher".into()),
                    model_name_vector: vec![ModelName("Sonnet".into()), ModelName("Haiku".into())],
                }),
                ModelFinding::Unfurnished(unheld.clone()),
            ]
        );
        let undecodable = fenced("```datom\n[ { Sonnet Tester } ]\n```\n");
        assert!(matches!(
            undecodable,
            Err(ModelFinding::TableUndecodable(_))
        ));
        let models = ModelTable::assembled(undecodable, listed(MODELS, &roles), &roles);
        assert_eq!(
            models.model_id(&roles, &roles.role_definition_vector[0]),
            Err(unheld)
        );
        assert_eq!(
            models.model_id(&roles, &roles.role_definition_vector[1]),
            Ok(ModelId("claude-sonnet-5-5".into()))
        );
    }

    #[test]
    fn the_models_list_is_reached_through_its_variants_or_found_unreadable() {
        let roles = roles(vec![packet(
            "statebook",
            Surface::ClaudeAgent,
            named("Sonnet"),
        )]);
        let list = listed(MODELS, &roles).expect("the list is reached");
        assert!(list.0.contains(&ConfigureModel {
            model_name: ModelName("Terra".into()),
            model_id: ModelId("gpt-6.1-terra".into()),
        }));
        let elsewhere = listed(
            &MODELS.replace("Configure.Models.", "Configure.Thresholds."),
            &roles,
        );
        assert!(matches!(elsewhere, Err(ModelFinding::ModelsUnreadable(_))));
        let models = ModelTable::assembled(fenced(MODULE), elsewhere, &roles);
        assert_eq!(
            models.model_id(&roles, &roles.role_definition_vector[0]),
            Err(Refusal::Unrunnable(Unrunnable_Data {
                role_selection: RoleSelection {
                    role_name: RoleName("statebook".into()),
                    surface: Surface::ClaudeAgent,
                },
                model_name: ModelName("Sonnet".into()),
            }))
        );
        assert_eq!(models.findings().len(), 2);
        assert!(
            models.findings()[0]
                .to_string()
                .starts_with("ModelsUnreadable.")
        );
    }
}
