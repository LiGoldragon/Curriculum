# Curriculum: authored context registry and in-memory composition

Curriculum owns one registry over the configured psyche-belief, mind-belief
and field-belief roots. A declaration in `modules.datom` gives one concrete
`Number.{ Version Subversion Revision }` to one declared source path.
`Single.N` declares exact `N.0.0` and retains a short declared name.
The canonical source path is `kind/topic_V.S.R.md`, one directory per kind.
Legacy root `kind:topic:V.S.R.md` and historical version-only basenames still
read. The name must agree with the declaration; the path and title do not
supply the identity. The optional typed edition in the source header
completes the identity before indexing; a missing edition is not a
default branch. The same numeric point can occur in distinct editions.
Duplicate complete identities and shared source
paths refuse admission. A module whose own declaration, source or front
matter fails is reported `Refused` and left out. Uneditioned entries also
have their dependency closure checked at admission. Editioned closure is
checked in the requesting scope, since a Main module can be reached from
any branch. Requests and dependencies use a full triple for
exact selection, or select the highest numeric point under a major or
major/minor prefix. Composition deduplicates concrete points without
losing their written selection, source revision, path or digest.
The datom-enabled offline export admits the same declaration format from
three supplied snapshots; Inspect reports inventory and Resolve echoes
each written selection beside its concrete identity and source locator.

Curriculum is a Nexus on nexus-serving, started beside its translator by
`curriculum-pair` in one place. Its configuration is set over its meta socket
by meta-signal-curriculum-nexus: the three repository directories, the
refresh program, the records directory, the FrontMatter and Kinds tables,
LegacyHarnessVisibility and EditionMainBranch make it Ready. The roles file
is optional. The configuration is kept in its Matrix, `curriculum.matrix` in
the place's state, as matrix.ethos declares; at a place's first use, when the
Matrix keeps none, the place's deployment, `curriculum.deployment`, seeds
the configuration. Invalid settings in a decoded seed are reported and
skipped; the accepted ones are kept together. An unreadable or undecodable
deployment is reported and nothing kept. The Nexus and
its translator read nothing from the environment; the CLIs find their place
through `$XDG_CONFIG_HOME` and `$XDG_RUNTIME_DIR`. Curriculum reads the checked-out commit from each Git
root for provenance, then rechecks source bytes and canonical addresses
before composition.

The public socket, `curriculum.sock` in the place's runtime directory, is
published once the configuration is Ready. A start that is not Ready
reports the awaited settings once and still serves Meta. A public connection
is greeted with the digest of signal-curriculum-nexus, the wire contract Flow
also depends on,
then carries one Input and its answer; the Nexus answers an Input with
`input.answer(&curriculum)`, through the contract's generated Answering, one
capability per input. The translator serves both sockets as text to the CLIs
`curriculum` and `curriculum-meta`. Curriculum's own file formats (module
declarations, roles, the workspace projection) are curriculum.ethos, over the
contract's types. Its one external call, the refresh program that brings the
three checkouts to their origin mains before the registry is read, is
emission.ethos: before each public read the Nexus emits RefreshContexts on
its emission lane to the translator, which runs the program as a child
process and answers its RefreshOutcome, Refreshed, Failed or Unstarted; one
read is made at a time. src/generated.rs, src/matrix.rs and src/emission.rs
are their generation, made by ethos-zero (the revision Cargo.toml names as
the build-dependency) and committed; build.rs generates them again at every
build and fails when a committed file differs. The CLI reads the contract's
Input whole: Modules, ModulesVerbose, ResolveSkills, ResolveSources, ComposeStartup,
ComposeRole and ComposeMatchedStartup. The former edit/rebuild/check/file-projection protocol is removed. A changed source under an admitted registry refuses rather than silently changing a prompt. Every refusal Curriculum answers is built from the vocabulary of signal-curriculum-nexus: `Rejected` carries a `Refusal`, and a matched startup refused maps into `Refusal` by type (`InvalidSelection` to `InvalidRequest`, `Unheld` to `UnknownModule`). Internally the registry's failures are the contract's own types: `SourceFailure` for a source that cannot be read as a registry, `IntegrityFailure` for a module held and then found changed or malformed, `RecordFailure` for a remembered flow's records, `RequestFault` for a request, and `Diagnostic` text only for what an operating system, the refresh program or the Datom reader reports. The curriculum CLI and the offline context export print a typed failure as its Datom text.

`ComposeStartup` accepts a faculty name, target harness and explicit
SYSTEM/USER references. `ComposeMatchedStartup` uses the same registry and
renderer and additionally echoes the selectors, maps them to placed parts,
and returns those parts and provenance. A named edition scopes lookup to
its project and ordinal. For each matching reference, prefer its branch,
then the configured `EditionMainBranch`; within the chosen branch the
newest matching number wins. Falling back to Main does not change the
scope of any dependency. If only an uneditioned module matches, an
editioned startup reports `EditionSelection.UneditionedModule`.
Without a thread edition, non-Main branches are invisible. A reference
satisfied by two distinct Main editions reports
`EditionSelection.ConflictingEditions`, regardless of their numbers; a
workspace projection reports the conflict and omits only that output.
Admission reads edition identity under the configured `Edition` value
rule before indexing the module, using the same table as the renderer.
A module title spells all three
numbers; the prelude retains the declared name. Startup requires at least one
SYSTEM module after dependency expansion, else it is refused `NoSystemModule`. Both producers concatenate
per-flow words and notion records in the supplied flow order and exclude
vision-stage and archived records. A flow with no folder, or with no
`words/` or `notion/` folder, has no records. Records have their own payload digest.

The required Meta Signal setting `Kinds` gives each authored kind its
name, placement and projection. The registry checks the name before
checking the declaration's file or reserving its identity. A declaration of a kind
in no row is reported `UnknownKind` and skipped; the registry stands. Selectors spell the configured name in
lowercase; wire references and Markdown titles use its authored case.
System and Prompt place modules in SYSTEM and USER respectively. A module appears as a skill to the legacy
harnesses only when its row is `LegacyHarness` and its front matter holds
the word of the required setting `LegacyHarnessVisibility` under its key,
`{ visibility legacy-harness }` in `reference/legacy-harness-visibility.datom`.
The baseline is `reference/kinds.datom`. The daemon reads the table in
the same configuration snapshot as the sources and front matter.

The required Meta Signal setting `FrontMatter` is the table of keys, allowed
values and continuation rules used when resolving bodies for source reads
and composing startup or roles. Each request reads the table from its
configuration snapshot. The operator replaces it with `Configure`; the
initial deployment can supply the same setting. The baseline is authored
data in `reference/front-matter.datom`, not a binary default. Unknown keys
and inadmissible values still refuse. The representation fields `type`,
`name`, `version` and `roles` are descriptive: identity, selection and
placement still follow the registry and consumer request. The header is
not rendered into the body.

Target conditionals and raw blocks use the existing renderer syntax. Malformed or unknown directives and unresolved {{variables}} refuse. A variable placeholder is a matched `{{` and `}}` enclosing an ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`) with optional surrounding whitespace; other brace text, including fenced JSON and incomplete delimiters, is literal; shell ${...} examples remain literal. No caller inline-variable map exists. SourceSha256 covers complete authored bytes, BodySha256 covers the original instruction slice, RenderedSha256 covers target-rendered instruction bytes, and each complete output text has its own SHA-256. No composed prompt, skill, manifest or subagent file is written by the service.

Role metadata is the roles file the configuration's RolesFile names, read when Curriculum starts and when RolesFile is set or cleared: Roles names the module whose one datom fence is the model-role table (vision:model-roles:0), the Models list Flow is configured from with the variants that lead to it, the models each surface runs by name, and explicit RoleDefinition records with name, surface, model, effort, permission, description module ID, authored module references, tools and caller policy. A RoleDefinition's model is `Role.<work role>`, the model the table gives that role, or `Model.<model>`; no model id is written in the roles file. The table and the Models list are read at start and when RolesFile is set, from the sources as they stand with no refresh, and with every registry read after its refresh, so each answer sees them as they stand (src/model_table.rs, src/serving.rs). The table is the content of the one fenced code block whose info string is `datom`, the blocks read by a CommonMark reader (pulldown-cmark), so a datom fence shown inside a longer fence or an HTML comment is not a block. A work role no model holds, or one two models claim, refuses its packets `Unheld`; a model the packet's surface does not run, or one with no id or an empty one, refuses it `Unrunnable`. A table module the registry cannot read is the registry's failure, answered `RegistryUnavailable` as for any module. Each such finding is written to standard error once, as its `ModelFinding` datom on one line, while it stands. No prompt body or prose description is stored in that declaration. ComposeRole selects only by role name and surface and resolves every text from the same registry. It shares the startup module renderer and records rendered hashes and source provenance. It does not expand dependencies, standing context or workspace files. The reply returns text, policy and hashes, not a native subagent file. Native caller authentication and tool-dispatch enforcement remain the consumer's responsibility; returned caller policy does not authenticate a request. Role data requires a package built with the existing datom feature.

The configuration, role metadata and frozen source revisions are deployment authority. A metaflow tuple in a query is context addressing, not authenticated caller identity. This source does not claim an adversarial authorization boundary beyond refusing external prompt sources.
