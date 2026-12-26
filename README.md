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
contract is kept if it is set, and nothing runs it. A declared module that
cannot be given, by what is wrong with it, is left out of `Modules`, and each
read writes it to standard error with its fault. An answer that needs it is
refused with that fault.

Configure the module kinds with the `Kinds` setting. Each row names the
kind and its startup placement (`System` or `Prompt`); the supplied table is
`reference/kinds.datom`. The third word of a row, and the
`LegacyHarnessVisibility` setting, are of the meta contract alone: they are
kept as they are set, and nothing uses them.

A concrete module is identified by `kind:topic:V.S.R`. In `modules.datom`,
declare its source at `kind/topic/V.S.R.md`, with one directory per topic
inside its kind. A legacy `Single.N` declaration names exact `N.0.0`;
its filename can be `N.md` or `N.0.0.md`. Existing root
`kind:topic:V.S.R.md`, `kind/topic_V.S.R.md`, and historical version-only
basenames still read. Use the nested form for new landings.
Requests and dependencies with fewer than three
numbers select the highest numeric point under that prefix. An exact
request never moves to a different point, and a point that cannot be given is
refused: no older one is given for it.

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

## Role packet projection

`curriculum-project` takes one Datom request:
`{ /path/to/curriculum.sock 10000 /path/to/workspace [ { { read-trivial CodexAgent } .codex/agents/read-trivial.toml } ] }`:
the public socket, the exchange timeout in milliseconds, the workspace and
the projections.
It requests each `ComposeRole` over the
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

## Role packet models

A packet's model comes from the model-role table when it names a work role,
`WorkRole.Tester`, and is the model it names otherwise, `ModelName.Haiku`. The table
is the one `datom` fence of the module the roles file names,
`{ Vision model-roles Single.0 }`, so it is held in that module alone. Each
model's id is read from the Models list Flow is configured from, the file the
roles file names with the variants its list sits under,
`{ /path/to/models.datom [ Configure Models ] }`. The roles file names the
models each surface runs, by name; Pi runs none, so its packets are refused.
The roles file, the table and the list are read for each composition of a
role. The table is the content of the one fenced code block whose info
string is `datom`, as a CommonMark reader finds the blocks; a datom fence
shown inside another block or an HTML comment is not one. A work role no
model holds, or two do, is refused `Unheld`; a model the surface does not
run, or that has no one id, `Unrunnable`; a file that cannot be read is
refused with its path. No packet is given another model.
