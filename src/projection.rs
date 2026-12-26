//! The role files of a workspace. Each role asked for is composed by a served
//! Curriculum and written where it is asked for, and the files written before
//! and asked for no more are taken away. A role that is refused is the answer,
//! and then no file is touched.

use crate::{
    datom,
    kinds::Selector,
    projection_types::{
        GeneratedRoleOutputs, GeneratedRoleProvenance, ModuleIdentityText, ProjectionOutput,
        RoleOutputPath, RoleOutputProvenance, RoleOutputSha256, RoleProjectionConfiguration,
        RoleSourceProvenance,
    },
    registry::sha256,
};
use nexus_exchange::ExchangeError;
use nexus_querying::{ExchangeFollowing as _, Patience, Querying as _, QueryingConnection};
use signal::FrameCapacity;
use signal_curriculum_nexus::{
    Diagnostic, Effort, Input, Output, Permission, Refusal, RoleComposition, RoleSelection,
    RoleTools, Surface,
};
use std::{
    fs, io,
    num::TryFromIntError,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

/// The files written, and what each was made from.
const INVENTORY: &str = "skills/generated-role-outputs.datom";
const PROVENANCE: &str = "skills/generated-role-provenance.datom";

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("one datom is expected, a RoleProjectionConfiguration")]
    Arguments,
    #[error("the RoleProjectionConfiguration cannot be read: {}", .0.0)]
    Request(Diagnostic),
    #[error("the exchange timeout is no number of milliseconds: {0}")]
    Timeout(#[from] TryFromIntError),
    #[error("cannot connect to Curriculum at {0}: {1}")]
    Connect(String, io::Error),
    #[error("the exchange with Curriculum failed: {0:?}")]
    Exchange(ExchangeError),
    #[error("role composition was refused: {}", datom::written(.0))]
    Refused(Refusal),
    #[error("Curriculum answered with no role: {0}")]
    NoRole(String),
    #[error("{0}: {1}")]
    File(PathBuf, io::Error),
    #[error("the list of generated roles cannot be read: {}", .0.0)]
    Inventory(Diagnostic),
}

impl From<ExchangeError> for Error {
    fn from(error: ExchangeError) -> Self {
        Self::Exchange(error)
    }
}

pub fn run(arguments: impl IntoIterator<Item = String>) -> (ExitCode, String) {
    let arguments: Vec<_> = arguments.into_iter().collect();
    let projected = match arguments.as_slice() {
        [argument] => datom::read(argument)
            .map_err(Error::Request)
            .and_then(project),
        _ => Err(Error::Arguments),
    };
    let (status, output) = match projected {
        Ok(count) => (ExitCode::SUCCESS, ProjectionOutput::RolesProjected(count)),
        Err(error) => (
            ExitCode::FAILURE,
            ProjectionOutput::ProjectionRejected(error.to_string()),
        ),
    };
    (status, datom::written(&output))
}

fn project(configuration: RoleProjectionConfiguration) -> Result<i64, Error> {
    let patience = Duration::from_millis(configuration.exchange_timeout_milliseconds.0.try_into()?);
    let roles = configuration
        .role_projection_vector
        .iter()
        .map(|projection| {
            let socket = &configuration.curriculum_socket.0;
            let role = composed(socket, patience, &projection.role_selection)?;
            Ok((projection.role_output_path.clone(), role))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    furnish(Path::new(&configuration.workspace_root.0), &roles)
}

/// The role a served Curriculum composes.
fn composed(
    socket: &str,
    patience: Duration,
    selection: &RoleSelection,
) -> Result<RoleComposition, Error> {
    let stream =
        UnixStream::connect(socket).map_err(|error| Error::Connect(socket.to_owned(), error))?;
    let mut connection = QueryingConnection::<Input, Output>::greeted(
        stream,
        Patience::Progress(patience),
        FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
    )?;
    connection.open(Input::ComposeRole(selection.clone()))?;
    let mut answer = None;
    connection.follow::<Error>(|output| {
        answer = Some(output);
        Ok(())
    })?;
    match answer {
        Some(Output::RoleComposed(role)) => Ok(role),
        Some(Output::Rejected(refusal)) => Err(Error::Refused(refusal)),
        other => Err(Error::NoRole(format!("{other:?}"))),
    }
}

/// Writes the file of each role, takes away the files written before that are
/// not among them, and writes down what it wrote.
fn furnish(workspace: &Path, roles: &[(RoleOutputPath, RoleComposition)]) -> Result<i64, Error> {
    let before = inventory(workspace)?;
    let mut provenance = Vec::new();
    for (path, role) in roles {
        let text = render(role);
        write(&workspace.join(&path.0), &text)?;
        provenance.push(RoleOutputProvenance {
            role_output_path: path.clone(),
            role_name: role.role_name.clone(),
            surface: role.surface.clone(),
            role_output_sha256: RoleOutputSha256(sha256(&text)),
            description_payload_sha256: role.description_payload_sha256.clone(),
            context_payload_sha256: role.context_payload_sha256.clone(),
            role_source_provenance_vector: role
                .context_provenance_vector
                .iter()
                .map(|source| RoleSourceProvenance {
                    module_identity_text: ModuleIdentityText(source.module_identity.selector().0),
                    repository_name: source.repository_name.clone(),
                    source_revision: source.source_revision.clone(),
                    source_relative_path: source.source_relative_path.clone(),
                    source_sha256: source.source_sha256.clone(),
                    body_sha256: source.body_sha256.clone(),
                    rendered_sha256: source.rendered_sha256.clone(),
                })
                .collect(),
        });
    }
    for path in before {
        if roles.iter().any(|(current, _)| *current == path) {
            continue;
        }
        let path = workspace.join(&path.0);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(Error::File(path, error));
            }
            _ => {}
        }
    }
    let inventory = GeneratedRoleOutputs {
        role_output_path_vector: roles.iter().map(|(path, _)| path.clone()).collect(),
    };
    write(&workspace.join(INVENTORY), &datom::written(&inventory))?;
    let provenance = GeneratedRoleProvenance {
        role_output_provenance_vector: provenance,
    };
    write(&workspace.join(PROVENANCE), &datom::written(&provenance))?;
    Ok(roles.len() as i64)
}

/// The files written before.
fn inventory(workspace: &Path) -> Result<Vec<RoleOutputPath>, Error> {
    let path = workspace.join(INVENTORY);
    match fs::read_to_string(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(Error::File(path, error)),
        Ok(text) => datom::read::<GeneratedRoleOutputs>(&text)
            .map(|inventory| inventory.role_output_path_vector)
            .map_err(Error::Inventory),
    }
}

/// Puts a whole file in the place of the one before: who reads it finds one or
/// the other.
fn write(path: &Path, text: &str) -> Result<(), Error> {
    let new = path.with_extension("new");
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&new, text))
        .and_then(|()| fs::rename(&new, path))
        .map_err(|error| Error::File(path.to_owned(), error))
}

/// A role as the file its harness reads.
fn render(role: &RoleComposition) -> String {
    let name = &role.role_name.0;
    let model = &role.model_id.0;
    let description = quoted(&role.description_text.0);
    let context = &role.context_text.0;
    let effort = match role.effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::Xhigh => "xhigh",
    };
    match role.surface {
        Surface::ClaudeAgent => {
            let tools = match &role.role_tools {
                RoleTools::Inherit => String::new(),
                RoleTools::Explicit(tools) => format!("tools: [{}]\n", tools.join(", ")),
            };
            format!(
                "---\nname: {name}\ndescription: {description}\nmodel: {}\neffort: {effort}\n{tools}---\n\n{context}",
                quoted(model)
            )
        }
        Surface::CodexAgent => format!(
            "name = {}\ndescription = {description}\nmodel = {}\nmodel_reasoning_effort = {}\ndeveloper_instructions = {}\n",
            quoted(name),
            quoted(model),
            quoted(effort),
            quoted(context.trim_end())
        ),
        Surface::PiAgent => {
            let restriction = match role.permission {
                Permission::Restricted => "disallowed_tools: 'edit, write'\n",
                Permission::Unrestricted => "",
            };
            format!(
                "---\nname: {name}\ndescription: {description}\nmodel: '{model}'\nthinking: {effort}\nprojectRoleIdentity: {name}\nprojectRoleDispatchKind: leaf\n{restriction}---\n\n{context}"
            )
        }
    }
}

/// A text as a string of TOML and of YAML, which both read it as it was.
fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\n' => quoted += "\\n",
            '\t' => quoted += "\\t",
            control if control.is_control() => quoted += &format!("\\u{:04x}", control as u32),
            _ => quoted.push(character),
        }
    }
    quoted + "\""
}

#[cfg(test)]
mod tests {
    use super::*;
    use signal_curriculum_nexus::{
        ContextPayloadSha256, ContextText, DescriptionPayloadSha256, DescriptionText, ModelId,
        RoleCallers, RoleName,
    };

    fn role(name: &str, surface: Surface) -> (RoleOutputPath, RoleComposition) {
        let role = RoleComposition {
            role_name: RoleName(name.into()),
            surface,
            model_id: ModelId("model".into()),
            effort: Effort::Medium,
            permission: Permission::Restricted,
            description_text: DescriptionText("reads \"one\" file\nand \\ no\u{7}\u{200b}".into()),
            context_text: ContextText("context\n".into()),
            role_tools: RoleTools::Explicit(vec!["Read".into(), "Grep".into()]),
            role_callers: RoleCallers::Any,
            context_provenance_vector: vec![],
            description_payload_sha256: DescriptionPayloadSha256("description".into()),
            context_payload_sha256: ContextPayloadSha256("context".into()),
        };
        (RoleOutputPath(format!("agents/{name}")), role)
    }

    #[test]
    fn a_role_is_the_file_its_harness_reads() {
        let text = |surface| render(&role("reader", surface).1);
        let description = r#""reads \"one\" file\nand \\ no\u0007"#.to_owned() + "\u{200b}\"";
        assert_eq!(
            text(Surface::ClaudeAgent),
            format!(
                "---\nname: reader\ndescription: {description}\nmodel: \"model\"\neffort: medium\ntools: [Read, Grep]\n---\n\ncontext\n"
            )
        );
        assert_eq!(
            text(Surface::CodexAgent),
            format!(
                "name = \"reader\"\ndescription = {description}\nmodel = \"model\"\nmodel_reasoning_effort = \"medium\"\ndeveloper_instructions = \"context\"\n"
            )
        );
        assert_eq!(
            text(Surface::PiAgent),
            format!(
                "---\nname: reader\ndescription: {description}\nmodel: 'model'\nthinking: medium\nprojectRoleIdentity: reader\nprojectRoleDispatchKind: leaf\ndisallowed_tools: 'edit, write'\n---\n\ncontext\n"
            )
        );
    }

    #[test]
    fn the_files_of_the_roles_asked_for_stand_and_those_written_before_are_taken_away() {
        let workspace = tempfile::tempdir().unwrap();
        let workspace = workspace.path();
        let there = |file: &str| workspace.join("agents").join(file).exists();
        let roles = ["first", "second"].map(|name| role(name, Surface::CodexAgent));
        assert_eq!(furnish(workspace, &roles).unwrap(), 2);
        fs::write(workspace.join("agents/another"), "not a role's").unwrap();
        assert_eq!(furnish(workspace, &roles[1..]).unwrap(), 1);
        assert!(!there("first") && there("second") && there("another"));
        assert_eq!(inventory(workspace).unwrap(), [roles[1].0.clone()]);
        let written = fs::read_to_string(workspace.join("agents/second")).unwrap();
        let provenance = fs::read_to_string(workspace.join(PROVENANCE)).unwrap();
        assert!(provenance.contains(&sha256(&written)));
    }
}
