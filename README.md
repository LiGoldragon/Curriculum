# Curriculum

A versioned context registry and Nexus for psyche-belief, mind-belief and field-belief. It resolves module IDs and composes startup and role prompts in memory. See ARCHITECTURE.md for the declared roots, wire contract, placement, hashes and guard boundaries; signal-curriculum-nexus is the wire contract, meta-signal-curriculum-nexus the meta contract its configuration is set by, and curriculum.ethos, matrix.ethos and emission.ethos the authoritative schema of Curriculum's own files, what its Matrix keeps and its one external call.

## Running it

`curriculum-pair` starts the Nexus and its translator in one place. The
place's first configuration is its deployment, the settings compiled by
`curriculum-compile-deployment` into `<state>/curriculum.deployment`; after
that the configuration is the one its Matrix keeps, changed by
`curriculum-meta 'Configure.{ <revision or None> <Set> }'` and read by
`curriculum-meta 'Observe'`. `curriculum '<Input>'` asks the public socket,
published once the configuration is Ready. UPGRADES.md has the launcher's
arguments and the files of a place.


A concrete module is identified by `kind:topic:V.S.R`. Its `Number.{ V S R }`
declaration names `V.S.R.md`. A legacy `Single.N` declaration still names
exact `N.0.0` and keeps the declared name `kind:topic:N`, whether its source
is `N.md` or `N.0.0.md`. Requests and dependencies with fewer than three
numbers select the highest numeric point under that prefix. An exact
request never moves to a different point.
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
previously owned outputs are retired. A composition refusal leaves the
workspace untouched and is reported in the `ProjectionRejected` text, which is
this CLI's own output and not a Nexus reply. A successful run returns `RolesProjected.<count>`.
