# Deployment

The deployable is one package built with the `text` feature: the Nexus
`curriculum-nexus`, its translator `curriculum-translator`, the pair
launcher `curriculum-pair` that starts the two together, the CLIs
`curriculum` and `curriculum-meta`, the deployment compiler
`curriculum-compile-deployment`, and the offline tool
`curriculum-project`. The pair reads nothing from the environment: the place and the admission are the
launcher's arguments, and every setting is the configuration's.

The service runs `curriculum-pair '<Place>' <nexus-executable>
<translator-executable> <frame-deadline-ms> <frame-capacity-bytes>
<retry-delay-ms> <text-node-limit> <text-depth-limit>`, the place written as
`{ <name> <runtime> <state> }`. The four sockets are in the place's runtime
directory: `curriculum.sock` and `curriculum-meta.sock` the Nexus's,
`curriculum-translator.sock` and `curriculum-meta-translator.sock` the
translator's. The state directory holds the Matrix, `curriculum.matrix`,
and the deployment, `curriculum.deployment`.

The deployer writes the place's settings as a datom vector of
meta-signal-curriculum-nexus `Set`s, compiles it with
`curriculum-compile-deployment < settings.datom > <state>/curriculum.deployment`,
and starts the pair. The settings are `PsycheRepository`, `MindContext`,
`FieldContext`, `RecordsDirectory` and `Kinds`, which make the configuration Ready, and the optional `RolesFile`.

The CLIs read their place from `$XDG_CONFIG_HOME/nexus/curriculum.datom`,
`{ <name> }`, resolved to `$XDG_RUNTIME_DIR/nexus/<name>`.

## 0.8.10: the language Ethos is named Logos

The language Ethos is named Logos. The generation is checked with Logos
Zero 55.0.0 (`750804a`), and `curriculum.ethos`, `matrix.ethos` and
`projection.ethos` are now `curriculum.logos`, `matrix.logos` and
`projection.logos`. No public Rust name, generated Rust, archive layout,
greeting or digest changes, and the Matrix and the deployment are read as
before. The wire contracts stay at their pins.

## 0.8.7: what was done behind the scenes is taken out

The `FrontMatter` setting is kept if it is set, and nothing uses it: a
deployment need not give it, and a module is refused for no key.
`reference/front-matter.datom` stays for the deployers that read it, until the
setting leaves the meta contract. A module's file is `kind/topic/V.S.R.md` or
`kind/topic_V.S.R.md`; `N.md` and `kind:topic:V.S.R.md` are refused
`MisnamedFile`. A startup without a SYSTEM module is composed; before, it was
refused `NoSystemModule`. An archived record is given like any other.
`curriculum-project` writes no `skills/generated-role-provenance.datom`, and
leaves the one that is there; it writes each role in place, with no `.new`
beside it. `RenderedSha256` is the digest `BodySha256` is. The wire does not
change.

## 0.8.6: every module begins with its front matter

A module whose file does not begin with `---` and its front matter is refused
`Unterminated`; before, a header after an empty line or a byte order mark was
given as text. A module of a kind that is in no row is refused
`DeclarationsUnsupported`, where it was `UnknownModule`. In the files for
Claude and Pi the role's name is quoted. No setting and no wire changes.

## 0.5.4: watcher ref-directory recovery

The watcher follows the parent directories of each selected loose ref.
When a removed directory returns, it rearms those watches and reads the
cohort even if the ref had already been written inside it. No change to
the watcher command, its events, either Signal, or the Matrix format.

## 0.5.3: durable watcher candidates

Supply the checkout triple as three checkout/ref pairs in Psyche, Mind,
Field order (without the old union tags), and an explicit sibling staging
directory beside the candidate parent. The watcher reports leftovers at
startup, publishes only after syncing, and emits typed role/skill output
faults. Update consumers of the watcher configuration and events
together. The ordinary and Meta contracts and Matrix format do not change.

## 0.5.2: edition upgrade compatibility coverage

Tests cover control characters in edition names, opening the 0.4.24 Matrix
with Meta 0.2.6, and retaining a newly configured edition rule on restart.
No change to either Signal, the Matrix format, or edition admission.

## 0.5.1: complete, cohort-named watcher candidates

`curriculum-watch` now takes a Git executable and the tagged `Psyche`, `Mind`
and `Field` checkouts; remove the tar executable and positional checkout
vector from its command. The watcher reads Git objects and completes a
candidate in staging before publishing the cohort-named directory.
`Projected` includes the three revisions, and `ReprojectionRefused` carries
a typed cause. Update consumers of those two watcher events together.
The Nexus Signal, Meta contract, Matrix and live workspace writer are
unchanged.

## 0.5.0: typed edition metadata

The optional edition front-matter field is a quoted Datom
`{ Project Ordinal BranchName }`. Project and branch are names. Ordinal
is First through Ninth. Omit the field where there is no edition; any
other value is refused. The configured row is `{ edition SingleLine Edition }`.
Edition is not used for module selection, dependency selection or identity
in this release.

Use Meta Signal 0.2.6 with the pair. The ordinary Signal remains 0.16.0.
The added archive variant extends the configuration format; existing
0.4.24 rows retain their encodings. When opening a 0.4.24 Matrix the old
settings stand until FrontMatter is replaced over Meta. Once a rule with
the `Edition` variant has been stored, 0.4.24 cannot reopen that Matrix;
roll back to the old binary with its untouched pre-upgrade Matrix.

A direct open of a Matrix written by 0.4.8 was tested and refused by 0.5.0
with `MatrixUnread`/`RkyvDecode`; the 0.4.24 compatibility does not cover
0.4.8. To replace that incumbent without modifying its state, seed a
separate place from the three current reference tables and the deployment's
path and role settings. Keep the old executable and state selection for rollback.

## 0.4.24: workspace candidate watcher

The optional `curriculum-watch` binary projects role packets and skills
from the same archived belief commits when a configured local ref changes.
It creates candidates only; it does not change a deployed service, workspace,
or the corpus. See the README for the watcher configuration and event outputs.
No wire or Matrix format changes.

## 0.4.23: edition front matter

The reference FrontMatter table accepts the optional single-line
`edition: "{ Nexus First Main }"` metadata from edition 0.2.0 and
representation 0.16.0. This does not change module selection or identity,
and the edition header is not included in prompt text. On an existing
place, deploy this row by adding it to that place’s FrontMatter setting
over Meta; the stored setting takes precedence over the deployment file.
No wire or Matrix format changes in this release.

## 0.4.21: the fixtures' reference reader refuses what it cannot read

0.4.20 is taken on the unmerged branch `notion-emission-digest`, so main goes
from 0.4.19 to 0.4.21.

Since 0.4.19 the fixture helpers read `reference/kinds.datom` and
`reference/legacy-harness-visibility.datom` as plain text under every feature
set, and `support::kinds()` dropped any row it could not read: a placement or
projection it did not know, a kind name in guillemets, or a row hung over
lines. The fixtures would then name modules of that kind as unknown kinds and
declare every registry fixture without it, and the tests would pass or fail
far from the cause. Now each row inside `Kinds.[ … ]` is read or the test that
asked for the table fails, naming the row; the visibility must hold exactly a
key and a word.

Under `datom`, the new test file `reference_tables` holds both plain readings
to the crate's own readers, `registry::offline::read_kinds` and
`read_legacy_harness_visibility`, over the same reference files, so the
fixtures' copy of the tables cannot drift from what the crate reads. The
`Cargo.toml` comment on the split test files now says what their names mean.

No source under `src/` changes; the tests under default features are the
same 18, and under `datom,text` there are two more, 132.

## 0.4.19: needs-datom is said once

0.4.18 is taken on the unmerged branch `notion-emission-digest`, so main goes
from 0.4.17 to 0.4.19.

The 0.4.17 gate wrote "this test needs `datom`" in 52 places, with
`#![cfg_attr(not(feature = "datom"), allow(unused_imports, dead_code))]` in
four files to keep the default build quiet. It is now said once, in
`Cargo.toml`, as `required-features = ["datom"]` on each test file whose every
test needs it: `current_authored_corpus`, `explicit_role_policy`,
`state_modules`, `roles_file`, `prefix_selection` and `offline_kinds`.

Files that held both kinds are split, the tests that need `datom` moved whole
into a file of their own with the same `[[test]]` entry, the others left in
place: `declarations` into `declarations_read`, `layout_v2` into
`layout_v2_read`, `notion_modules` into `notion_modules_read`,
`startup_bundle` into `startup_bundle_read`, `module_versions` into
`module_versions_declared` and `source_read` into `source_read_declared`. No
`#[cfg(feature = "datom")]` and no lint allow for it remain in `tests/`; each
file imports only what it uses. The fixture helpers are split to match:
`tests/support/mod.rs` reads the reference tables as plain text and holds
what no feature is needed for, `support/datom.rs` adds the front matter read
as datom, `support/registry.rs` adds the registry read from declared
fixtures, and `support/sources.rs` holds the refresh-program sources the two
`source_read` files share. A test file takes the one it needs.

The same tests run: the sets listed by `cargo test -- --list` are identical to
0.4.17's, 18 under default features and 130 under `datom,text`. One test,
`a_build_without_the_datom_feature_cannot_read_declarations`, asserts what a
build without `datom` does, so it stays `#[cfg(not(feature = "datom"))]` in
`source_read`; Cargo has no way to require the absence of a feature.

The 0.4.17 account above is corrected: 53 tests left the default run, not 52.

Nothing breaks: no source, wire, store format, configuration or greeting
changes.

## 0.4.17: default-feature tests and the flake gate

0.4.16 is the repin on the unmerged branch `notion-emission-digest` (`3643dbf`), so main goes from 0.4.15 to 0.4.17.

Cause: a build without the `datom` feature cannot read a source's
`modules.datom` (`DeclarationsUnsupported`), and the fixture registries every
registry test builds are read from declarations. Fifty-two tests, among them
`current_authored_corpus`, were not gated on the feature they need, so
`cargo test` under default features failed. Each, or its whole file, now
carries `#[cfg(feature = "datom")]`, as `roles_file`, `prefix_selection` and
`offline_kinds` already did. No assertion changed, but 53 tests left the
default run, not 52: the 52 that failed there, and one that passed there
vacuously, `literal_flat_current_manifests_remain_an_explicit_compatibility_boundary`,
which asserts only `is_err()`, and every declaration read is
`DeclarationsUnsupported` without `datom`. One bare URL in
`src/description_block.rs` made `RUSTDOCFLAGS='-D warnings' cargo doc` fail;
it is now an autolink.

The flake's `checks.default` also runs `test-default` (the tests under the
default feature set alone), `fmt` (rustfmt over the library, binaries and
tests) and `doc` (rustdoc with `-D warnings`).

Nothing breaks: no wire, store format, configuration or greeting changes.

## 0.4.15: a flow with no folder has no records

A remembered flow with no folder under the records directory contributes no
records, as a missing `words/` or `notion/` folder already did, instead of
refusing the startup `RecordMissing` `NoFlowDirectory`. A path there that is
not a plain directory still refuses. No wire or configuration change.

## 0.4.14: one bad module no longer refuses the registry

A module whose own declaration, source or front matter fails is reported
(`Refused`, in the journal and in offline findings) and left out, as an
unknown kind already was; the registry serves the rest. A module whose
dependencies do not close, unheld or cyclic, directly or through another
module, is reported and left out the same way. Only an unreadable or
unparsable `modules.datom`, a duplicate concrete module, a shared source
file, a negative version or an invalid root still refuses the whole
registry. No wire or configuration change. `curriculum-context-export`
still refuses its directory export on any finding.

## 0.4.13: grouped source paths

The registry and renderers also accept declared `kind/topic_V.S.R.md`
paths, without changing selectors or the wire. Existing source layouts still
read; do not move registered files until this reader and any separate Home
skill reader that consumes the same corpus are live. Move each file together
with its `modules.datom` path.

## 0.4.12: quoted dependency Datoms

This release also reads dependencies written as quoted Datoms in an inline
YAML list, e.g. `dependencies: [ "{ Intent context-kinds 1 }" ]`.
Existing inline selector lists still read. No wire or configuration
change is needed for the new spelling. Update authored modules only after
this reader is live.

## 0.4.11: module kinds as configuration

Deploy the pair and binary clients together with Signal 0.16.0 and Meta
0.2.5. A kind now travels as its name rather than an archived enum, and
the kind table's rows name it with the same `ModuleKind` the ordinary
contract carries. Authored declarations and role packets keep their
existing Datom spelling. A declaration whose kind is in no row is
reported, `UnknownKind` (offline, `Unadmitted` with `UnknownKind`), and
skipped; the registry stands. A startup with no module placed System is
refused `NoSystemModule`, which replaces `NoSpiritOrIntent`.

The front matter visibility `skill` is renamed `legacy-harness`, so the
word skill is left to the Skill kind. A module appears as a skill to the
legacy harnesses when its kind's row is `LegacyHarness` and its front
matter holds the word of the `LegacyHarnessVisibility` setting under that
setting's key; neither is written in the code. The reference is
`reference/legacy-harness-visibility.datom`,
`LegacyHarnessVisibility.{ visibility legacy-harness }`, and the
reference front matter table allows `visibility` only `start` or
`legacy-harness`. A module still written `visibility: skill` is refused
by that table when rendered, so the module sources move to
`legacy-harness` with this deployment and not before. A visibility word
outside the table is no longer refused when the registry is read; the
FrontMatter table refuses it when the module is rendered.

Include `reference/kinds.datom`, `reference/legacy-harness-visibility.datom`
and the updated `reference/front-matter.datom` in a new deployment.
The archived Meta `Set` grew; a Matrix written by Curriculum 0.4.8
cannot be opened by 0.4.11 to configure the missing settings. This is
not an in-place upgrade path. For a place already on a readable format,
configuration replacements apply on the next request without restarting.
No kind table or visibility word is compiled into the server.

Both modes of `curriculum-context-export` now require two leading paths,
the Kinds setting and the LegacyHarnessVisibility setting, before the
output directory or the Inspect/Resolve request.

The 0.4.9 and 0.4.10 builds of branch 3cah-0c7a93 were never released.

## 0.4.8: front matter as configuration

Use the 0.4.8 package's Meta CLI and deployment compiler. For a new place,
include the authored `FrontMatter` setting in the deployment vector. For
an existing place, the Matrix configuration takes precedence over the
deployment: after starting 0.4.8, apply
`Configure.{ Some.<observed revision> <FrontMatter setting> }` over the
meta surface. Until it is set, `Observe` reports `Awaiting.[ FrontMatter ]`
when the other required settings are present and the public socket is
not published. The ordinary Signal contract is unchanged.

The qualification baseline is `reference/front-matter.datom`. To change
admission, replace the table with another `Configure`: a key may take
`AnyValue` or only the listed `OneOf` values, and may be `SingleLine`
or `Continued`. There is no embedded baseline or restart requirement.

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

## 0.3.30: typed refusals

Every refusal Curriculum answers is typed, built from the vocabulary of
signal-curriculum-nexus 0.13.0, and none carries a message string.
`Rejected` carries a `Refusal`, not text: `Undecodable`, `MemoryUnavailable`,
`RegistryUnavailable`, `InvalidRequest`, `UnknownModule`, `UnknownRole`,
`RecordMissing` and `SourceIntegrity`. On the CST1 socket the payloads of
`StartupRefusal` and `SelectorRefusal` are typed in the same vocabulary, and
`Unheld.ModuleSelector` stays. A matched startup refused on the ordinary wire
maps into `Refusal` by type, and its `Unheld` selector becomes `UnknownModule`
with that selector's module reference. `Diagnostic` alone carries text, and
only text from outside Curriculum: an operating-system error, a refresh
program's start failure, or the Datom reader's account of a declarations file.

A held module that fails verification or description in `Modules` or
`ModulesVerbose` is `SourceIntegrity.HeldModule`, not `RegistryUnavailable`.
A client that matched "missing module" now matches `UnknownModule`, and one
that matched "record missing" now matches `RecordMissing`. The `curriculum`
CLI prints a refusal as its Datom text.

Module declarations, roles files and the registry's sources are unchanged. The
wire is not compatible with Curriculum 0.3.29: `Rejected` and the CST1
refusals changed their payloads, so the offer digest moved with the contract.
Server and clients switch together: Curriculum, Flow and every client of its
Signal contract.

## 0.4.0: the pair, its Matrix and its deployment

Curriculum is a Nexus on nexus-serving 0.10.0 (nexus 0.15.0, 2cfaf66),
served beside
its translator, the two started together by `curriculum-pair` from one
bootstrap. Its configuration is set over its meta socket,
meta-signal-curriculum-nexus 0.2.0: `Configure.{ <revision expected or None>
<Set> }` sets one setting at the next revision, refused `StaleRevision` when
the revision expected is not the one it is at, and `Observe` answers the
revision, every setting set and the readiness. The configuration is kept in
the Matrix, so a restart serves the configuration it stopped with. The
public socket is published once the configuration is Ready, and a Configure
that makes it Ready is answered with the socket already published.

The deployment is read at a place's first use alone, when its Matrix keeps
no configuration; it is applied set by set and kept in one commit. A
configuration kept in the Matrix wins over any later deployment. A
deployment that is present but cannot be read or decoded is reported on the
Nexus's standard error, nothing is kept, and the meta socket is served
alone; a later start with a readable deployment takes it. A deployment that
is a link to nothing cannot be read; only a place with no entry for one has
none.

The environment is no longer read: `CURRICULUM_PSYCHES_REPOSITORY_DIR`,
`CURRICULUM_MIND_CONTEXT_DIR`, `CURRICULUM_FIELD_CONTEXT_DIR`,
`CURRICULUM_CONTEXT_REFRESH_PROGRAM`, `CURRICULUM_ROLES_FILE`,
`CURRICULUM_RECORDS_DIR`, `CURRICULUM_CONTEXT_LAYOUT` and `XDG_RUNTIME_DIR`
become settings or the place. The refresh program is run by the translator,
which the Nexus asks on its emission lane before each public read; reads are
made one at a time. The roles are read when Curriculum starts and when
`RolesFile` is set or cleared, never by another call; `RolesFile.None`
clears them, and `ComposeRole` is then refused `RolesUndeclared`. A
declaration that places no module, its file absent or not a plain file in
its source, is written to standard error when a read first finds it, and not
again while it stands; the registry is answered without it.

The ordinary wire is signal-curriculum-nexus 0.14.0 on Signal 5864ab8: a
connection is greeted with the contract's digest, then carries one query and
its answers to the end. The bare length-prefixed rkyv frame of 0.3 is gone,
so every client of the public socket, Flow and `curriculum-project` among
them, speaks the greeted exchange. The `curriculum` CLI prints every answer,
a `Rejected` one too, on standard output and exits 0; a request the
translator cannot read exits 1, and a CLI that cannot find its place exits 2.
The CST1 socket for matched startups is gone: `ComposeMatchedStartup` is
asked on the public socket like every other input.

Curriculum's own files lose their wrappers. The roles file is
`{ [ <role> … ] }`, not `Roles.{ … }`. `curriculum-project` takes
`{ <public socket> <exchange timeout ms> <workspace> [ … ] }`, not
`ProjectRoles.{ … }`, and refuses a timeout that is not positive. The
publication announcement is the publication itself,
`{ { <repository> <reference> } <old> <new> }` and a newline; an announcement
of the 0.3 form, `PublicationReceived.{ … }`, is reported and refused
`Invalid`, and the next connection is served. `memory.ethos` is gone, and
`matrix.ethos` declares what the Matrix keeps.

Curriculum 0.4.0, Flow's client of the new wire, the publication hook's new
announcement and Home's unit for the pair go live together, in one deploy.

## 0.4.2: role packets take their model from the model-role table

Curriculum takes signal-curriculum-nexus 0.15.0 (175abd49), whose `Refusal`
gains `Unheld` and `Unrunnable`; Flow's held move takes 0.15.0 with it. The
Matrix format is unchanged.

The roles file changes shape, `Roles.{ ModelRolesModule ModelsSource
⟦ SurfaceModels ⟧ ⟦ RoleDefinition ⟧ }`:

- the module whose one `datom` fence is the model-role table,
  `{ Vision model-roles Single.0 }`;
- the Models list Flow is configured from and the variants it sits under,
  `{ /home/li/Code/goldragon-persona/models.datom [ Configure Models ] }`;
- the models each surface runs, `{ ClaudeAgent [ Fable Opus Sonnet Haiku ] }`
  and `{ CodexAgent [ Astra Sol Luna Terra ] }`; Pi runs none;
- each packet's model as `Role.<work role>` or `Model.<model>`, in place of a
  model id. `tester` is Tester's, `illustrator` Illustrator's, `book` and
  `book-page` the Publisher's; every other packet names its model.

So the Claude tester runs on Sonnet; the Codex tester is not furnished until
the table gives Tester a model Codex runs; book and book-page run on Haiku;
Codex packets run on the gpt-6 ids of the Models list; every Pi packet is
refused `Unrunnable` and reported. `curriculum-project` furnishes no file for
a packet refused `Unheld` or `Unrunnable`, retires the one it wrote before,
reports the refusal and goes on. The Pi renderer writes the model id as it
is, with no `openai-codex/` prefix of its own.

The table and the Models list are read at start, when RolesFile is set, and
with every registry read; each finding is written to standard error once
while it stands. The table is the one `datom` fenced code block of its
module as a CommonMark reader (pulldown-cmark) finds the blocks, so a datom
fence shown inside a longer fence or an HTML comment is not one, and a model
listed with an empty id is `Unrunnable`.

## 0.4.3: restart a stopped pair in the same place

Both the Nexus and its translator use nexus-serving 0.10.1 (`aaf1949`).
A new pair can bind its sockets in the same runtime directory after the
launcher is terminated or the whole pair is killed. No socket cleanup or
Matrix migration is needed.

The translator client (0.7.2), serving (0.9.6) and contract (0.2.0) come
from `86999b7`; the shared translator root stays at `834a40c`. The ordinary
contract 0.15.1 and meta contract 0.2.1 follow those dependency pins.
Neither Signal greeting changes.

## 0.4.4: flat source paths and Rationale startup

The registry also accepts `kind:topic:V.S.R.md` at the repository root when it
agrees with the declaration. Nested paths still work. The source path is
reported in provenance; moving a module without changing its declaration
does not change startup text or payload digests. Rationale is USER startup
context when selected directly or as a dependency; it cannot be selected as
SYSTEM. The Matrix and Signal schema are unchanged.

## 0.4.5: startup without Spirit

Ordinary and matched startup require SYSTEM Intent, not Spirit. Spirit is
still SYSTEM if selected, and Rationale remains USER. A missing SYSTEM
Intent uses the existing `NoSpiritOrIntent` refusal; the Signal 0.15.2
contract and the Matrix format are unchanged.

## 0.8.0: a read waits on nothing

No question runs the refresh program any more. Each is answered from the
three checkouts as they stand. Whoever lands a module runs that program
afterwards; until then Curriculum answers with the modules before. Both
Signals and the Matrix format are unchanged: `RefreshProgram` is no longer
among the settings that make the configuration Ready, and a deployment or a
Matrix that holds it is still read. The service needs no network and no
`CURRICULUM_*` variable.

## 0.8.1: no publication listener

`curriculum-publication` is gone; no unit ran it. CriomOS still has a module
and a check that name it, `git-publication` and `git-publication-delivery`:
they go when CriomOS takes this version.

## 0.8.2: no watcher, no export; roles read as they are asked for

`curriculum-watch` and `curriculum-context-export` are gone, with the
feature `watch`; nothing ran them. `LegacyHarnessVisibility` is no longer
among the settings that make the configuration Ready, and one that is set is
kept and unused. The feature `datom` is always on.

The roles file is read for each composition of a role: a change to it is in
the next answer, and it need not be set again. A role's description is the
text of its description module alone; the module's own `description`, "Role
selection description.", no longer stands before it. A roles file is not
checked as a whole: a tool's name is taken as it is written.

A caller of a startup is taken by whatever name it gives, so a word added to
a Flow address, `{ Code test }`, is taken.

## 0.8.3: one reader of modules, one composer of startups

A module that cannot be given is refused by its own fault,
`IntegrityFailure.SourceFailure`, when an answer needs it; before, an older
version was given in its place, or the answer said only that the module was
unknown. `Modules` leaves it out, and each read says on standard error which
modules it leaves out and why.

A module's text is given as it is written. `{% if claude %}` and
`{{ name }}` are no longer filled in, and `HeldModule`, `TemplateFault` and
`SourceChanged` are answered no more. The prelude of a role names each module
with all three numbers, `role:drawing:0.0.0`, as that of a startup does.

`visibility: skill` is in `reference/front-matter.datom`: 28 modules have it,
and by the table before they could not be given.

One module asked for twice in a matched startup is given once and mapped
twice; before, it was refused.

## 0.8.4: a deployment that cannot be taken fails the start

At a place's first use a deployment that is there and cannot be read, or is
no Signal of settings, ends the pair with that fault. Before, it was written
to standard error and Curriculum ran with no settings and no public socket.
A place with no deployment still starts, and awaits its settings.

## 0.8.5: a role file is written, or the answer says why not

`curriculum-project` answers a role that is refused, `Unheld` and
`Unrunnable` too, with `ProjectionRejected`, and touches no file. Before, it
answered `RolesProjected`, took the file of that role away, and said so on
standard error alone. Leave a role that no model runs out of the request; the
next run then takes away the file written for it.

The strings of a role file are written as TOML and YAML both read them, so a
description or a context may hold any character. The files are written where
the request says and are not read back.

## 0.7.0 — prepared for Flow turnover

Use only with the matched new ordinary and meta Curriculum contracts and the
turnover Flow. The Number declaration's spelling changes, not the value it
keeps. In role files, `Role.` and `Model.` are now `WorkRole.` and
`ModelName.`. The watcher's `Projected` and `ReprojectionRefused` heads
are `CandidateWritten` and `WatchRefusal`. Git publication must move to
the paired CriomOS consumer, because the admission head `Refused.` is now
`Refusal.`. The refresh program's unstarted failure carries the exact
typed outcome. Deployment strings that can stand bare are refused in
guillemets.

The running 0.4.8 Matrix is not this format's predecessor. Seed a separate
place from the deployment settings and reference tables, and keep the
running store for return. Keep the old roles file separately too: it is
not readable by the new release, and the old release cannot read the new
one. Configure the old instance with its retained roles file when going
back. Do not point this version at the old state.
