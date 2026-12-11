# Curriculum: authored context registry and in-memory composition

Curriculum owns one registry over the configured psyche-belief, mind-belief
and field-belief roots. A declaration in `modules.datom` gives one concrete
`Number.{ Version Subversion Revision }` to one declared source path.
`Single.N` declares exact `N.0.0` and retains a short declared name.
The source filename must agree with the declaration; the path and title
do not supply the identity. Duplicate concrete points and shared source
paths refuse admission. Requests and dependencies use a full triple for
exact selection, or select the highest numeric point under a major or
major/minor prefix. Composition deduplicates concrete points without
losing their written selection, source revision, path or digest.
The datom-enabled offline export admits the same declaration format from
three supplied snapshots; Inspect reports inventory and Resolve echoes
each written selection beside its concrete identity and source locator.

The declared environment names are CURRICULUM_CONTEXT_LAYOUT=2 and the three repository directories and origin URLs. CriomOS-home fetches each origin/main before starting curriculum-nexus; Curriculum reads the checked-out commit from each Git root for provenance, then rechecks source bytes and canonical addresses before composition. A failed fetch or non-main checkout prevents the service from starting.

The socket is $XDG_RUNTIME_DIR/curriculum/curriculum.sock. The big-endian length-prefixed rkyv transport carries the Input and Output of signal-curriculum-nexus, the wire contract Flow and curriculum-deploy also depend on; the Nexus answers an Input with `input.answer(&curriculum)`, through the contract's generated Answering, one capability per input. Curriculum's own file formats (module declarations, roles, the workspace projection) are curriculum.ethos, over the contract's types, its Memory, the roles declared when it opened, is memory.ethos; nothing is stored. Its one external call, the refresh program (CURRICULUM_CONTEXT_REFRESH_PROGRAM) that brings the three checkouts to their origin mains before the registry is read, is emission.ethos: the registry emits RefreshContexts through ProcessLauncher, which runs the program as a child process, and acts on its RefreshOutcome, Refreshed, Failed or Unstarted. src/generated.rs, src/memory.rs and src/emission.rs are their generation, made by ethos-zero (the revision Cargo.toml names as the build-dependency) with `ethos-zero 'Generate.{ <repo>/curriculum.ethos <repo>/out }'` and committed; build.rs generates all three again at every build and fails when a committed file differs. The Datom CLI reads the contract's Input whole: ResolveSkills, ResolveSources, ComposeStartup, ComposeRole and ComposeMatchedStartup. The former edit/rebuild/check/file-projection protocol is removed. Restart with the new immutable cohort to update registry contents; a changed source under an admitted registry refuses rather than silently changing a prompt. Every refusal Curriculum answers is built from the vocabulary of signal-curriculum-nexus: the ordinary wire's `Rejected` carries a `Refusal`, the CST1 socket's `StartupRefusal` and `SelectorRefusal` carry the same typed failures, and a matched startup refused on the ordinary wire maps into `Refusal` by type (`InvalidSelection` to `InvalidRequest`, `Unheld` to `UnknownModule`). Internally the registry's failures are the contract's own types: `SourceFailure` for a source that cannot be read as a registry, `IntegrityFailure` for a module held and then found changed or malformed, `RecordFailure` for a remembered flow's records, `RequestFault` for a request, and `Diagnostic` text only for what an operating system, the refresh program or the Datom reader reports. The curriculum CLI and the offline context export print a typed failure as its Datom text.

`ComposeStartup` accepts a faculty name, target harness and explicit
SYSTEM/USER references. `ComposeMatchedStartup` uses the same registry and
renderer and additionally echoes the selectors, maps them to placed parts,
and returns those parts and provenance. A module title spells all three
numbers; the prelude retains the declared name. Spirit and intent must be
SYSTEM, and startup requires both kinds. Both producers concatenate
per-flow words and notion records in the supplied flow order and exclude
vision-stage and archived records. Records have their own payload digest.

Target conditionals and raw blocks use the existing renderer syntax. Malformed or unknown directives and unresolved {{variables}} refuse. A variable placeholder is a matched `{{` and `}}` enclosing an ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`) with optional surrounding whitespace; other brace text, including fenced JSON and incomplete delimiters, is literal; shell ${...} examples remain literal. No caller inline-variable map exists. SourceSha256 covers complete authored bytes, BodySha256 covers the original instruction slice, RenderedSha256 covers target-rendered instruction bytes, and each complete output text has its own SHA-256. No composed prompt, skill, manifest or subagent file is written by the service.

Role metadata is server-declared CURRICULUM_ROLES_FILE: Roles contains explicit RoleDefinition records with name, surface, model, effort, permission, description module ID, authored module references, tools and caller policy. No prompt body or prose description is stored in that declaration. ComposeRole selects only by role name and surface and resolves every text from the same registry. It shares the startup module renderer and records rendered hashes and source provenance. It does not expand dependencies, standing context or workspace files. The reply returns text, policy and hashes, not a native subagent file. Native caller authentication and tool-dispatch enforcement remain the consumer's responsibility; returned caller policy does not authenticate a request. Role data requires a package built with the existing datom feature.

The canonical environment, role metadata and frozen source revisions are deployment authority. A metaflow tuple in a query is context addressing, not authenticated caller identity. This source does not claim an adversarial authorization boundary beyond refusing external prompt sources.
