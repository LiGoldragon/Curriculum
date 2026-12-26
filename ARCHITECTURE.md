# Curriculum: authored context registry and in-memory composition

Curriculum owns one registry over the configured psyche-belief, mind-belief
and field-belief roots. A declaration in `modules.datom` gives one concrete
`Number.{ Version Subversion Revision }` to one declared source path.
`Single.N` declares exact `N.0.0` and retains a short declared name.
The canonical source path is `kind/topic/V.S.R.md`. Legacy root
`kind:topic:V.S.R.md`, `kind/topic_V.S.R.md`, and historical version-only
basenames still read. The name must agree with the declaration; the path
and title do not supply the identity.
Duplicate concrete points and shared source
paths refuse admission. A module whose own declaration, source or front
matter fails, or whose dependencies do not close, is reported `Refused`
and left out, and the registry holds the rest. Requests and dependencies use a full triple for
exact selection, or select the highest numeric point under a major or
major/minor prefix. Composition deduplicates concrete points without
losing their written selection, source revision, path or digest.

Curriculum is a Nexus on nexus-serving, started beside its translator by
`curriculum-pair` in one place. Its configuration is set over its meta socket
by meta-signal-curriculum-nexus: the three repository directories, the
records directory and the front matter and kind tables make it Ready, and
the roles file is optional. The configuration is kept in its Matrix, `curriculum.matrix` in
the place's state, as matrix.ethos declares; at a place's first use, when the
Matrix keeps none, the place's deployment, `curriculum.deployment`, is taken
whole or, when it cannot be read, reported and nothing kept. The Nexus and
its translator read nothing from the environment; the CLIs find their place
through `$XDG_CONFIG_HOME` and `$XDG_RUNTIME_DIR`. Curriculum reads the checked-out commit from each Git
root for provenance, then rechecks source bytes and canonical addresses
before composition.

The public socket, `curriculum.sock` in the place's runtime directory, is
published once the configuration is Ready. A connection is greeted with the
digest of signal-curriculum-nexus, the wire contract Flow also depends on,
then carries one Input and its answer; the Nexus answers an Input with
`input.answer(&curriculum)`, through the contract's generated Answering, one
capability per input. The translator serves both sockets as text to the CLIs
`curriculum` and `curriculum-meta`. Curriculum's own file formats (module
declarations and roles) are curriculum.ethos, over the
contract's types. Curriculum calls nothing outside itself: each public input
is answered from the checkouts as they stand, with no lock and no wait, and
bringing them to their origin mains is the work of whoever lands a module.
src/generated.rs and src/matrix.rs are their generation, made by ethos-zero (the revision Cargo.toml names as
the build-dependency) and committed; build.rs generates them again at every
build and fails when a committed file differs. The CLI reads the contract's
Input whole: Modules, ModulesVerbose, ResolveSkills, ResolveSources, ComposeStartup,
ComposeRole and ComposeMatchedStartup. The former edit/rebuild/check/file-projection protocol is removed. A changed source under an admitted registry refuses rather than silently changing a prompt. Every refusal Curriculum answers is built from the vocabulary of signal-curriculum-nexus: `Rejected` carries a `Refusal`, and a matched startup refused answers with a typed `Refusal`, such as `RequestFault` for an invalid selection or `UnknownModule` for a missing module. Internally the registry's failures are the contract's own types: `SourceFailure` for a source that cannot be read as a registry, `IntegrityFailure` for a module held and then found changed or malformed, `RecordFailure` for a remembered flow's records, `RequestFault` for a request, and `Diagnostic` text only for what an operating system or the Datom reader reports. The curriculum CLI prints a typed failure as its Datom text.

`ComposeStartup` accepts a faculty name, target harness and explicit
SYSTEM/USER references. `ComposeMatchedStartup` uses the same registry and
renderer and additionally echoes the selectors, maps them to placed parts,
and returns those parts and provenance. A module title spells all three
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
System and Prompt place modules in SYSTEM and USER respectively.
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
placement still follow the registry and consumer request. The `exists` key
accepts a single line without interpreting it as a dependency or resolving
a reference. The header is not rendered into the body.

Target conditionals and raw blocks use the existing renderer syntax. Malformed or unknown directives and unresolved {{variables}} refuse. A variable placeholder is a matched `{{` and `}}` enclosing an ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`) with optional surrounding whitespace; other brace text, including fenced JSON and incomplete delimiters, is literal; shell ${...} examples remain literal. No caller inline-variable map exists. SourceSha256 covers complete authored bytes, BodySha256 covers the original instruction slice, RenderedSha256 covers target-rendered instruction bytes, and each complete output text has its own SHA-256. No composed prompt, skill, manifest or subagent file is written by the service.

The roles file the configuration's RolesFile names is a Roles: the module whose one datom fence is the model-role table (vision:model-roles:0), the Models list Flow is configured from with the variants that lead to it, the models each surface runs by name, and a RoleDefinition for each packet: name, surface, model, effort, permission, description module, context modules, tools and callers. A RoleDefinition's model is `WorkRole.<work role>`, the model the table gives that role, or `ModelName.<model>`; no model id is written in the roles file. ComposeRole reads the roles file, the table and the list as they stand (src/roles.rs, src/model_table.rs) and selects by role name and surface alone; a role defined twice is refused, and what a packet says of tools and callers is answered as it is written. The description is the text of the description module, without its front matter; the context is the modules the packet names, in that order, through the renderer startups use, and none of their dependencies. The reply returns text, policy and hashes, not a native subagent file; caller authentication and tool enforcement are the consumer's.

The configuration, role metadata and frozen source revisions are deployment authority. A metaflow tuple in a query is context addressing, not authenticated caller identity. This source does not claim an adversarial authorization boundary beyond refusing external prompt sources.
