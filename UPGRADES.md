# Curriculum 0.3.8

This revision does not change the Signal schema or the Matrix format. It keeps
authored examples distinct from invocation policy in generated skills and does
not retire the previous skills when rendering their replacement fails. The CLI
now uses the Nexus's socket location even when `XDG_RUNTIME_DIR` is unset.
The Nix graph and Cargo package identify the same version.

## Running the published contract

Build Curriculum with the `datom` feature: the daemon speaks binary Signal
but reads the repository declarations as Datom. Use its pinned ordinary
contract rather than substituting the head of the Signal repository.

Set `CURRICULUM_CONTEXT_LAYOUT=2`. Point `CURRICULUM_PSYCHES_REPOSITORY_DIR`,
`CURRICULUM_MIND_CONTEXT_DIR` and `CURRICULUM_FIELD_CONTEXT_DIR` at the
three repository roots containing `modules.datom`, not at skill directories.
Supply the refresh executable in `CURRICULUM_CONTEXT_REFRESH_PROGRAM`. It
runs during admission and before the registry is read for each request.
`CURRICULUM_ROLES_FILE` names the optional role declarations loaded at
startup; `ComposeStartup` requires `CURRICULUM_RECORDS_DIR`.

Provision the daemon's runtime directory before starting it. The CLI and
daemon use `curriculum/curriculum.sock` beneath `XDG_RUNTIME_DIR`, or beneath
`/run` if that variable is unset. Restart to pick up new process settings or
role declarations. Do not send the retired `RebuildSkills`, `EditSkills` or
`CheckSkills` requests. To project role packets, use the separate
`curriculum-project` client described in README.md.
