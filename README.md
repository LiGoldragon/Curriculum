# Curriculum

A versioned context registry and Nexus for psyche-belief, mind-belief and field-belief. It resolves module IDs and composes startup and role prompts in memory. See ARCHITECTURE.md for the declared roots, wire contract, placement, hashes and guard boundaries; signal-curriculum-nexus is the wire contract, meta-signal-curriculum-nexus the meta contract its configuration is set by, and curriculum.ethos and matrix.ethos the authoritative schema of Curriculum's own files and what its Matrix keeps.

## Running it

`curriculum-pair` starts the Nexus and its translator in one place. The
place's first configuration is its deployment, the settings compiled by
`curriculum-compile-deployment` into `<state>/curriculum.deployment`; after
that the configuration is the one its Matrix keeps, changed by
`curriculum-meta 'Configure.{ <revision or None> <Set> }'` and read by
`curriculum-meta 'Observe'`. `curriculum '<Input>'` asks the public socket,
published once the configuration is Ready. UPGRADES.md has the launcher's
arguments and the files of a place.

Curriculum answers from the three checkouts as they stand when it is asked.
It never moves them: whoever lands a module brings the checkouts up to date
with a program of their own, and sees there how it ended. Until then an
answer is of the modules before. The `RefreshProgram` setting of the meta
contract is kept if it is set, and nothing runs it. A declaration that puts
no module in the registry is written to standard error by each read.

Configure the module kinds with the `Kinds` setting. Each row names the
kind, its startup placement (`System` or `Prompt`) and whether its modules
may appear as skills to the legacy harnesses (`LegacyHarness` or `Never`).
The `LegacyHarnessVisibility` setting names the front matter key and word
that make such a module appear: `{ visibility legacy-harness }`. Replace
either through `curriculum-meta` while running. The supplied settings are
`reference/kinds.datom` and `reference/legacy-harness-visibility.datom`;
pass both paths first, in that order, to `curriculum-context-export` for
both directory export and offline requests.

A concrete module is identified by `kind:topic:V.S.R`. In `modules.datom`,
declare its source at `kind/topic/V.S.R.md`, with one directory per topic
inside its kind. A legacy `Single.N` declaration names exact `N.0.0`;
its filename can be `N.md` or `N.0.0.md`. Existing root
`kind:topic:V.S.R.md`, `kind/topic_V.S.R.md`, and historical version-only
basenames still read. Use the nested form for new landings.
Requests and dependencies with fewer than three
numbers select the highest numeric point under that prefix. An exact
request never moves to a different point.

Write dependencies as quoted Datoms in a single-line YAML list, separated by
commas. Each Datom gives the configured kind in its authored spelling,
the module name, and the version or version prefix:

```yaml
dependencies: [ "{ Intent context-kinds 1 }", "{ Vision loom 0.1.0 }" ]
```

Omit the key or write `dependencies: []` when there are none. The old
inline list of selectors (e.g. `[intent:context-kinds:1]`) still reads
while existing modules are migrated.

A module in an edition writes `edition: "{ Nexus First Main }"`: a project
name, an ordinal from First through Ninth, and a branch name. Omit the
field for a module with no edition. Curriculum validates the field but
does not use it to select modules.

Every refusal is typed: `Rejected` carries the contract's `Refusal`, built
from the vocabulary of signal-curriculum-nexus and carrying no message
string. The `curriculum` CLI prints a refusal as its Datom text, an answer
like any other.
The Nexus accepts no caller-selected context file or inline prompt, and performs no legacy skills-directory lookup or file projection. There is no implicit context source. Flow requests startup composition; launcher adapters do not implement another composer. Consumers must deploy the schema, generated code, immutable source cohort and ID-only role declarations together. Existing live cohorts remain pinned until the replacement is checked.

## Publication admission

The optional `curriculum-publication` binary accepts a local Git publication
announcement, `{ { <repository> <reference> } <old> <new> }` and a
newline. Build it with the `datom` feature. Its one inline configuration
Datom is `{ /path/to/socket /path/to/admissions 1001 5000 None }`: the socket,
private admission directory, authorized receiver UID, and exchange timeout in
milliseconds, and an optional readiness marker (`Some./path/to/ready`).
The listener creates the marker only after successfully binding the socket.
The deployment supplies the directories and owns socket
lifecycle. The binary acknowledges an exact publication by digest after
durable admission. Replaying the same announcement returns the same receipt.
Admission is the handoff only; it does not project skills or role packets.

## Role packet projection

`curriculum-project` takes one Datom request:
`{ /path/to/curriculum.sock 10000 /path/to/workspace [ { { read-trivial CodexAgent } .codex/agents/read-trivial.toml } ] }`:
the public socket, the exchange timeout in milliseconds, the workspace and
the projections.
Build it with the `datom` feature. It requests each `ComposeRole` over the
Nexus's public socket, greeted with the contract's digest, then writes the configured role
packets and their inventory and provenance under `skills/`. The request
provides the full set of destinations owned by the projector; omitted
previously owned outputs are retired. A packet refused `Unheld` or
`Unrunnable`, one its model table cannot place, is not furnished: the refusal
is reported on standard error, no file is written for it, the one written
for it before is retired, and the projection goes on. Any other composition
refusal leaves the workspace untouched and is reported in the
`ProjectionRejected` text, which is this CLI's own output and not a Nexus
reply. A successful run returns `RolesProjected.<count>`, the packets
furnished.

## Workspace candidates from belief changes

Build `curriculum-watch` with the `watch` feature on Linux. It takes one
Datom: the Git executable, the typed Psyche/Mind/Field checkout triple,
the kinds, visibility, front-matter and roles files, an existing candidate
parent and an existing sibling staging directory on the same filesystem,
and the same role destinations as `curriculum-project`. Destinations are
checked against each other and against the output layout at startup.

```datom
{ /path/to/git
  { { { /path/to/psyche refs/heads/main } }
    { { /path/to/mind refs/heads/main } }
    { { /path/to/field refs/heads/main } } }
  /path/to/kinds.datom /path/to/legacy-harness-visibility.datom
  /path/to/front-matter.datom /path/to/roles.datom /path/to/candidates /path/to/staging
  [ { { read-trivial CodexAgent } .codex/agents/read-trivial.toml } ] }
```

`Watching` reports that the refs are watched and the baseline is known.
Git supplies the layout for normal and linked checkouts; only Git's files
ref storage is watched. Unsupported layouts are reported, not treated as
ready. Startup, working-tree edits, and changes to other branches cause no
projection. Native rename summaries do not repeat the wake from their
component notices. Ready notices are coalesced before reading a cohort;
moving a ref backward is a change too. A missing ref or checkout is reported. The
watcher can attach again when a replaced checkout returns.

The watcher reads the committed blobs, without worktree or Git archive
filters, and uses one registry for both the role packets and the skills.
It writes both under the declared staging directory, syncs the files and
directories, and renames the staged tree under the candidate parent with a
name led by the three revisions. It syncs both parents before announcing
`CandidateWritten.{ <directory> { <psyche-revision> <mind-revision> <field-revision> } <role-count> }`.
A stopped watcher's leftover staging entries are reported as
`StagingLeftover.<path>` at startup and left for the operator. They are
never candidates. `WatchRefusal` carries a typed reason. A cohort
already written or refused by its committed inputs is not attempted again
on duplicate notices. Settled causes include invalid declarations and
conflicting output paths; I/O failures leave the attempt
unsettled; another native ref notification can retry that cohort.
The process neither refreshes the checkouts nor polls.

The watcher does not promote candidates or write a live workspace. The
operator owns the candidate parent and the retention of completed
candidates. Stop the watcher through its process supervisor.

## Role packet models

A packet's model comes from the model-role table when it names a work role,
`WorkRole.Tester`, and is the model it names otherwise, `ModelName.Haiku`. The table
is the one `datom` fence of the module the roles file names,
`{ Vision model-roles Single.0 }`, so it is held in that module alone. Each
model's id is read from the Models list Flow is configured from, the file the
roles file names with the variants its list sits under,
`{ /path/to/models.datom [ Configure Models ] }`. The roles file names the
models each surface runs, by name; Pi runs none, so its packets are refused.
The table and the list are read with every registry read. The table is the content of the one fenced code block whose info
string is `datom`, as a CommonMark reader finds the blocks; a datom fence
shown inside another block or an HTML comment is not one. A model listed
with an empty id has no id. What keeps a packet from its model is written
to standard error by each composition of a role, as its `ModelFinding`
datom, and the packet is refused `Unheld` or `Unrunnable`; it is never given another model. A module file the registry
cannot read is the registry's own failure, and refuses every input as before.
