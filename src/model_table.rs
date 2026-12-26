//! The model each role packet runs. A packet that names a work role takes
//! the model the model-role table gives it: the datom fence of the module
//! the roles file names, so the table is held in that module alone. A packet
//! that names a model takes that one. Each model's id is read from the
//! Models list Flow is configured from, through the variants the roles file
//! names, and the roles file says which models each surface runs.
//!
//! The table and the list are read for each composition. What keeps a packet
//! from its model is the composition's refusal; it is never given another
//! model.

use std::path::Path;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

use signal_curriculum_nexus::{
    ModelId, ModelName, Refusal, RegistryFailure, RoleSelection, SourceFailure, Unheld_Data,
    Unrunnable_Data, WorkRole,
};

use crate::{
    datom,
    generated::{
        ConfiguredModels, ModelRolesTable, ModelsSource, PacketModel, RoleDefinition, Roles,
    },
    registry::SkillRegistry,
};

impl RoleDefinition {
    /// The id of the model this packet runs: the one holding its work role,
    /// or the one it names. Refused `Unheld` when no one model holds the
    /// role, and `Unrunnable` when its surface does not run the model or the
    /// model has no one id.
    pub fn model_id(&self, roles: &Roles, registry: &SkillRegistry) -> Result<ModelId, Refusal> {
        let role_selection = RoleSelection {
            role_name: self.role_name.clone(),
            surface: self.surface.clone(),
        };
        let model_name = match &self.packet_model {
            PacketModel::ModelName(model) => model.clone(),
            PacketModel::WorkRole(work_role) => {
                roles.table(registry)?.holder(work_role).ok_or_else(|| {
                    Refusal::Unheld(Unheld_Data {
                        role_selection: role_selection.clone(),
                        work_role: work_role.clone(),
                    })
                })?
            }
        };
        let runs = roles.surface_models_vector.iter().any(|surface| {
            surface.surface == self.surface && surface.model_name_vector.contains(&model_name)
        });
        let model_id = roles
            .models_source
            .configured_models()
            .map_err(|failure| Refusal::RegistryFailure(RegistryFailure::SourceFailure(failure)))?
            .id(&model_name);
        model_id
            .filter(|_| runs)
            .ok_or(Refusal::Unrunnable(Unrunnable_Data {
                role_selection,
                model_name,
            }))
    }
}

/// The one value that all of these are; none when there is none or two
/// differ.
fn one<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

impl ModelRolesTable {
    /// The one model that holds a work role.
    fn holder(&self, work_role: &WorkRole) -> Option<ModelName> {
        one(self
            .0
            .iter()
            .filter(|model| model.work_role_vector.contains(work_role))
            .map(|model| model.model_name.clone()))
    }
}

impl ConfiguredModels {
    /// The one id a model is listed with; an empty one is none.
    fn id(&self, model_name: &ModelName) -> Option<ModelId> {
        one(self
            .0
            .iter()
            .filter(|model| model.model_name == *model_name)
            .map(|model| model.model_id.clone()))
        .filter(|id| !id.0.is_empty())
    }
}

impl Roles {
    /// The model-role table, read from the datom fence of the module that
    /// holds it. A module with no such fence, or with more than one, is no
    /// table, and the reader says so.
    fn table(&self, registry: &SkillRegistry) -> Result<ModelRolesTable, Refusal> {
        let module = registry.resolve_held(&self.model_roles_module.0)?;
        datom::read(&datom_fences(&module.body))
            .map_err(datom::unparsable(&module.path))
            .map_err(|failure| Refusal::RegistryFailure(RegistryFailure::SourceFailure(failure)))
    }
}

/// The content of the fenced code blocks of a Markdown text whose info
/// string is `datom`, as a CommonMark reader finds the blocks, so a fence
/// shown inside another block or an HTML comment is not one.
fn datom_fences(text: &str) -> String {
    let mut fences = String::new();
    let mut inside = false;
    for event in Parser::new(text) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                inside = info.trim() == "datom";
            }
            Event::Text(content) if inside => fences.push_str(&content),
            Event::End(TagEnd::CodeBlock) => inside = false,
            _ => {}
        }
    }
    fences
}

impl ModelsSource {
    /// The Models list, read from its file through the variants that lead to
    /// it.
    fn configured_models(&self) -> Result<ConfiguredModels, SourceFailure> {
        datom::read_file_within(
            Path::new(&self.models_file.0),
            self.models_variant_vector
                .iter()
                .map(|variant| variant.0.as_str()),
        )
    }
}
