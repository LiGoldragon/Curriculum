# Deployment

The deployable is one package built with the `text` feature: the Nexus
`curriculum-nexus`, its translator `curriculum-translator`, the pair
launcher `curriculum-pair` that starts the two together, the CLIs
`curriculum` and `curriculum-meta`, the deployment compiler
`curriculum-compile-deployment`, and the offline tools `curriculum-project`,
`curriculum-publication` and `curriculum-context-export`. The pair reads
nothing from the environment: the place and the admission are the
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
`FieldContext`, `RefreshProgram`, `RecordsDirectory`, `FrontMatter`, `Kinds`,
`LegacyHarnessVisibility`, and `EditionMainBranch`,
which make the configuration Ready, and the optional `RolesFile`.

The CLIs read their place from `$XDG_CONFIG_HOME/nexus/curriculum.datom`,
`{ <name> }`, resolved to `$XDG_RUNTIME_DIR/nexus/<name>`.

## 0.6.8: cover held reply and reference refusals

Tests cover a non-Observe reply, a missing held read, and a missing or
wrong reference setting. The ikue preflight behavior is unchanged.

## 0.6.7: prove derived settings are present before landing ikue

Run the 0.6.6 preflight with the candidate Home generation's compiled
deployment. That generation provides the only usable seed for this
proof: neither the incumbent's compiled file nor a separately compiled
stand-in qualifies. Home's candidate template must carry `Kinds`,
`LegacyHarnessVisibility`, and `EditionMainBranch` before the comparer
can pass. Build the generation without activating it.

The following exit rule supersedes the 0.6.6 exit rule. If a derived
setting is held but the candidate seed lacks it, the comparer reports
`MissingDerived.<SettingName>` and exits 1, as for an authored difference.
This applies to both the required `RefreshProgram` and the optional
`RolesFile`. Fix the candidate Home template or closure and rerun the
proof; do not copy an old store path. If the setting is only in the seed
or its value changes, it is listed as `Derived.<SettingName>` and does not
block. Exit 2 still means the inputs could not be compared. The matched
switch, separate state and Ready check are unchanged. Ikue remains
outside the 63em cut.

## 0.6.6: compare Home's compiled seed before landing ikue

This step refines the 0.6.5 preflight; ikue remains after 63em, not in the
cut. Save the incumbent's Meta `Observe` reply and build the candidate Home
generation without activating it. Use the **actual compiled deployment**
that its seed helper points to, without running the helper. Run the comparer
from the candidate's text-enabled package, with the matching source's
reference setting:

```sh
"$candidate_package/bin/curriculum-compare-deployment" \
  held-observe.datom "$compiled_home_seed" \
  "$candidate_source/reference/edition-main-branch.datom"
```

The comparer adds the reference Main-branch setting where the incumbent
does not hold it. It compares typed settings by name: top-level order,
Datom quoting and the Observe wrapper do not count. Each differing setting
is listed as `Authored.<SettingName>` or `Derived.<SettingName>`. An
authored difference exits 1; a difference in only derived settings exits
0. Exit 2 means the inputs could not be compared.

The held values win **only for authored settings**. Correct Home's authored
settings first in the same rollout, then rebuild Home's seed and rerun the
comparer. `RefreshProgram` and `RolesFile` are derived: keep the paths
from Home's current closure, never old store paths copied into the seed.
Differences in those values are listed but do not block the switch.

Use Home's seed helper in fresh, separate state as in 0.6.5, switch with
the matching Flow caller, and still observe `Ready` before using the
public socket. Keep the incumbent package and Matrix untouched for
rollback. The comparer does not start a pair or open a Matrix.

## 0.6.5: bootstrap ikue from Home's verified seed

This supersedes the hand-compiled deployment step in 0.6.4. Integrate ikue
after 63em, not in the cut. Preserve Curriculum main's 0.5.3/0.5.4 watcher
changes and Meta main's 0.2.8 changes.

1. Observe the incumbent's held settings over its Meta socket. Before the
   switch, compare the settings that Home's
   `flow-agent-stack-curriculum.nix` compiles into the candidate seed.
   Prove that they are exactly the held settings plus
   `EditionMainBranch.Main` from `reference/edition-main-branch.datom`.
   If they differ, the held values win: correct Home's authored settings
   in the same rollout, rebuild its seed, and verify equality before
   proceeding.
2. Select a separate candidate state directory with no Matrix and no
   hand-placed `curriculum.deployment`. The candidate unit's
   `seed-curriculum-main-deployment` helper places its own symlink to
   Home's compiled deployment there. The seed and store-root helpers
   must use the same state selection as the candidate, which boots a
   fresh Matrix from that seed.
3. Switch Curriculum's package and state selection with the Flow caller
   repinned to ordinary Curriculum Signal 0.20.0 in the same matched
   switch. Observe `Ready` over matching Meta 0.2.10 before relying on
   the public socket. Leave the incumbent package and Matrix untouched;
   rollback reselects them and their matching Flow caller. Do not
   Configure the kept live Matrix in place.

## 0.6.4: land ikue by selecting a fresh Matrix

This procedure supersedes the in-place Configure instructions in 0.6.2
and 0.6.3. Integrate ikue after 63em, not in the cut. Preserve Curriculum
main's 0.5.3/0.5.4 watcher changes and Meta main's 0.2.8 changes.

1. Read the incumbent's held settings. Carry them into a new deployment
   with `EditionMainBranch.Main` from
   `reference/edition-main-branch.datom`. Compile it with the matching
   `curriculum-compile-deployment` into a separate state directory with no
   Matrix, so the candidate boots a fresh Matrix from that deployment.
   Add the same setting to CriomOS-home's Curriculum seed for fresh
   places.
2. As in 63em, switch Curriculum's package and **state selection** to that
   candidate. In the same matched switch, select the Flow caller repinned
   to ordinary Curriculum Signal 0.20.0. Observe the candidate over
   matching Meta 0.2.10 and confirm `Ready` before relying on the public
   socket.
3. Keep the incumbent package and its Matrix untouched. Do not Configure
   the kept live Matrix in place. For rollback, reselect the incumbent
   package, its original Matrix, and its matching Flow caller.

## 0.6.3: land ikue by configuring the kept live Matrix

Use ordinary Signal 0.20.0 and Meta 0.2.10 together. The ordinary greeting
changes: the public Main-branch refusal is gone, since a registry requires
the branch. The Matrix format is unchanged. On a start with missing
settings, Curriculum reports the awaited settings once on stderr and
serves Meta without publishing the public socket.

Integrate ikue after 63em, not in the cut. Preserve Curriculum main's
0.5.3/0.5.4 watcher changes and Meta main's 0.2.8 changes. In that rollout,
add the `EditionMainBranch.Main` setting from
`reference/edition-main-branch.datom` to CriomOS-home's
`flow-agent-stack-curriculum.nix` deployment seed for new places.

The step that lands ikue on the live place is to set the same value in
its **kept Matrix**, following 63em's treatment of Kinds and
LegacyHarnessVisibility. Over matching Meta, Observe
the revision and apply
`Configure.{ Some.<observed-revision> EditionMainBranch.Main }`.
Observe the setting and `Ready` before relying on the public socket. A
kept Matrix ignores the seed; this step does not reseed or replace it.

## 0.6.2: Main branch required for public readiness

Use ordinary Signal 0.19.0 and Meta Signal 0.2.9, unchanged from
0.6.1. The Matrix format has not changed. In a decoded deployment,
Curriculum reports and skips each invalid setting and keeps the valid
settings together. If the resulting configuration lacks
`EditionMainBranch`, Meta still serves while the public socket stays
unpublished. A model-role table lookup reports the resolver's typed
refusal; only an unknown module is reported as not held.

Integrate ikue only after the live cut (63em); do not add this setting to
the cut. When integrating ikue, preserve Curriculum main's 0.5.3/0.5.4
watcher changes and Meta main's 0.2.8 changes. In the same rollout, add
the `EditionMainBranch.Main` setting from
`reference/edition-main-branch.datom` to the Curriculum deployment seed in
CriomOS-home's `flow-agent-stack-curriculum.nix`. An existing Matrix ignores
that seed: apply
`EditionMainBranch.Main` explicitly via Configure over the matching Meta
before expecting the public socket to publish.

## 0.6.1: configured admission and edition selection refusals

Use ordinary Signal 0.19.0 and Meta Signal 0.2.9 together. The
configured front-matter row naming `Edition` determines the identity key
at admission. `EditionMainBranch` accepts the same bare names as that
row. Seed it from `reference/edition-main-branch.datom` with the pair;
the Matrix format and prior settings remain unchanged.

An editionless caller sees Main edition modules and no non-Main edition
modules. When two distinct Main editions satisfy its reference, selection
refuses rather than ranking those editions by version or source order.
An editioned startup that would have to use an uneditioned module also
refuses, separately. The same rules apply through dependencies.

The watcher takes the Main-branch setting file after the FrontMatter
file. It reports conflicting edition outputs and projects the rest.
Both context-export modes require FrontMatter and Main-branch files
after the kinds and visibility files. Editioned inventory rows append
the edition Datom; uneditioned rows are unchanged.

## 0.6.0: edition identity and startup lookup

Use ordinary Signal 0.18.0 and Meta Signal 0.2.7. An optional typed edition
now travels with each concrete module identity and at the end of both
startup requests. Existing selector spellings do not change. A request
without an edition uses unscoped lookup; a request with an edition selects
within that project and ordinal, preferring its branch to the configured
Main branch for roots and dependencies.

Add the supplied `EditionMainBranch.Main` setting to new deployments.
For an existing place, open the old Matrix and configure the setting over
Meta. The variant is appended to the existing matrix configuration
record; all prior setting encodings and the readiness requirements stay
as they are. A startup naming an edition reports
`RegistryUnavailable.EditionMainBranchUnavailable` until it is configured.
After saving the new setting, rollback uses the prior binary with its
untouched Matrix, not the Matrix with the appended setting.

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
and the updated `reference/front-matter.datom` in the deployment. A
place with an existing Matrix keeps its settings and awaits Kinds and
LegacyHarnessVisibility. Apply three Configures over the meta surface,
each at the revision then observed: the new FrontMatter table (with
topic and legacy-harness), then Kinds, then LegacyHarnessVisibility. The
last required setting publishes the public socket. Later replacements
apply on the next request without restarting. No kind table or
visibility word is compiled into the server.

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
