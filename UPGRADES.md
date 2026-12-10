# Deployment

The deployable consists of the `curriculum` CLI, the `curriculum-nexus`
service, the `roles.datom` file, the consumer workspace, and the three authored
skill repositories. Set `CURRICULUM_PSYCHES_REPOSITORY_DIR` to the Psyche
repository root. Set `CURRICULUM_MIND_SKILLS_DIR` and
`CURRICULUM_FIELD_SKILLS_DIR` to the Mind and Field `skills/` directories. Set
`CURRICULUM_ROLES_FILE` to `roles.datom`, `CURRICULUM_WORKSPACE` to the
consumer workspace, and `XDG_RUNTIME_DIR` to the runtime root containing
`curriculum/curriculum.sock`.

Build the CLI with the `datom` feature. The Nexus binary uses typed archived
signals and does not need Datom. Send `RebuildSkills` when the workspace needs
its current skill and role projections. Use path-only `EditSkills` signals for
source changes within the currently configured roots. `CheckSkills` rereads
the authored roots and checks every generated skill tree and role packet
without writing.

Changing a configured repository root is a service configuration change, not
a path edit. Restart the Nexus after changing the root; `SkillMemory::open`
loads the registry from the configured roots. Then send `RebuildSkills` to
project that registry and role data. Do not send `EditSkills` paths from the
previous root after switching roots.

## 0.3.27: Signal main's wire, typed module numbers and an offline reader

A legacy `Single.N` declaration still names exact `N.0.0` and keeps its
declared name. A one- or two-component request selects the numeric maximum
under that prefix; a three-component request binds one exact identity.
Dependencies resolve the same way. Declarations and source pins are distinct.
The datom-enabled `curriculum-context-export` reads exact repository snapshots
and offers offline Inspect and Resolve without starting a Nexus.

Ordinary and matched startup share the registry and preserve word and
notion records; vision-stage records remain excluded. A startup module opens
with its Markdown title, `# { Kind subject V.S.R }`, and its description as
the heading under it; a Rationale module is still placed in no startup.
Callers are faculty names, `{ Design System }`.

This release uses Signal 0.12.4 from signal-curriculum-nexus main, Meta
0.1.1, datom-codec 8c83c8e and protos 88d3cdb, on build-base main. The
ordinary wire is not compatible with Signal 0.3.x: module identities carry
`Number.{ V S R }`, requests carry module references, provenance carries its
rendering, and `Rejected` moves to the eighth output. Switch Curriculum and
Flow's Signal pin together.
