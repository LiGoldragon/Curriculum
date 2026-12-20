//! Curriculum as it is deployed: its pair launcher starts the Nexus and its
//! translator in a scratch place whose runtime and state are the test's own,
//! the place's deployment configures it at first use, and every request goes
//! through the two CLIs, `curriculum` and `curriculum-meta`, each given its
//! datom alone and reading its place from the configuration file the shared
//! client names under the scratch configuration home. The role projection
//! and one typed refusal are read from the Nexus's public socket itself.
//!
//! Every wait is on an event: a socket appearing, an answer, a process
//! ending, each within a deadline past which the test fails. Requests are
//! made one at a time, each answered before the next.

#[path = "support/datom.rs"]
mod support;

use std::fs::{self, OpenOptions};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use curriculum::generated::ModelFinding;
use curriculum::naming::CurriculumNexus;
use curriculum::registry::{IdentityText as _, SkillRegistry};
use curriculum::roles::HeldRoles;
use curriculum::service::Curriculum;
use meta_signal_curriculum_nexus as meta;
use nexus_exchange::{ExchangeError, SocketPaths};
use nexus_querying::{ExchangeFollowing as _, Patience, Querying as _, QueryingConnection};
use nix::sys::signal::{Signal as ProcessSignal, kill};
use nix::unistd::Pid;
use notify::{RecursiveMode, Watcher as _};
use sha2::{Digest, Sha256};
use shared_translator::{Place, PlaceName, Runtime, State};
use signal::FrameCapacity;
use signal_curriculum_nexus::{
    Answerable as _, BranchName, EditionSelectionFailure, Input, IntegrityFailure, ModuleFault,
    ModuleSelector, Output, Refusal, RegistryFailure, RequestFault, TemplateFault,
};
use translator_client::{ClientConfiguration, ConfigurationFile, ConfigurationLocating as _};
use translator_serving::{Budgeting as _, ValidTextBudget};

/// The name of the scratch place, as the CLIs' configuration names it.
const PLACE_NAME: &str = "alpha";
/// The longest any one event is waited for.
const DEADLINE: Duration = Duration::from_secs(60);
/// What the launcher hands both processes after the place and the two
/// executables: a frame's deadline in milliseconds, its largest size in
/// bytes, the delay before an accept is retried, and the text's node and
/// depth limits.
const LAUNCH_LIMITS: [&str; 5] = ["10000", "8388608", "25", "1048576", "64"];
const PUBLIC_CLI: &str = env!("CARGO_BIN_EXE_curriculum");
const META_CLI: &str = env!("CARGO_BIN_EXE_curriculum-meta");
/// The four State modules of the field source, each with its exact body.
const STATE_MODULES: [(&str, &str); 4] = [
    ("astra-staffing", "EXACT_ASTRA_STAFFING_STATE"),
    ("hosts", "EXACT_HOSTS_STATE"),
    ("openai-abundance", "EXACT_OPENAI_ABUNDANCE_STATE"),
    ("timeline", "EXACT_TIMELINE_STATE"),
];
/// The roles file: the model-role table in vision:model-roles:0, the model
/// ids in the scratch's Models list, Claude running Sonnet and Haiku and
/// Codex running Luna; the book takes the Publisher's model, the state book
/// names Sonnet, and the tester takes the Tester's model.
const ROLES: &str = "{ { Vision model-roles Single.0 } { MODELS [ Configure Models ] } [ { ClaudeAgent [ Sonnet Haiku ] } { CodexAgent [ Luna ] } ] [ { book ClaudeAgent Role.Publisher Medium Unrestricted { Role book-description Single.0 } [ { Spirit core Single.0 } { Intent seat Single.0 } { Compensation illustration Single.0 } { Notion role-witness Single.0 } ] Explicit.[ Read Bash Agent Artifact ArtifactComments ] Only.[ { Operation Book } ] } { statebook ClaudeAgent Model.Sonnet Medium Unrestricted { Role book-description Single.0 } [ { Spirit core Single.0 } { Intent seat Single.0 } { State hosts Single.0 } ] Explicit.[ Read ] Any } { tester CodexAgent Role.Tester Low Unrestricted { Role book-description Single.0 } [ { Spirit core Single.0 } { Intent seat Single.0 } ] Inherit Any } ] }";
/// The Models list Flow is configured from, as its file holds it.
const MODELS: &str = "Configure.Models.[ { Haiku claude-haiku-5-5 } { Luna gpt-6-luna } { Sonnet claude-sonnet-5-5 } ]\n";
/// The model-role table's module: the table is its one datom fence.
const MODEL_ROLES: &str = "---\ndescription: model roles\n---\n\n```ethos sketch\nModelRoles.{ Model ⟦ Role ⟧ }\n```\n\n```datom\n[ { Sonnet [ Tester ] }\n  { Haiku [ Publisher ] }\n  { Luna [] } ]\n```\n";
const COMPOSE_TESTER: &str = "ComposeRole.{ tester CodexAgent }";
const COMPOSE_BOOK: &str = "ComposeRole.{ book ClaudeAgent }";
const COMPOSE_STATEBOOK: &str = "ComposeRole.{ statebook ClaudeAgent }";

/// A value read back from a CLI's text.
fn decoded<T>(text: &str) -> T
where
    T: datom_codec::Composing,
{
    shared_translator::decode(text.trim(), &mut ValidTextBudget::MAXIMUM.budget())
        .unwrap_or_else(|error| panic!("{text} reads back: {error:?}"))
}

/// The test's own directory: the place's runtime and state, the private home
/// the processes see, the configuration home whose file names the place to
/// the CLIs, the three belief sources, the records, the refresh program and
/// the roles file.
struct Scratch {
    directory: tempfile::TempDir,
}

impl Scratch {
    fn made() -> Self {
        let scratch = Self {
            directory: tempfile::tempdir().expect("scratch directory"),
        };
        let place = scratch.place();
        for directory in [
            place.runtime.0.as_str(),
            place.state.0.as_str(),
            &scratch.text("home"),
            &scratch.text("flows"),
        ] {
            fs::create_dir_all(directory).expect("scratch subdirectory");
        }
        let configuration = ConfigurationFile::under::<CurriculumNexus>(
            Some(scratch.path("config").as_os_str()),
            None,
        )
        .expect("the scratch configuration home is absolute");
        written(
            &configuration.path,
            shared_translator::encode(&ClientConfiguration {
                place_name: PlaceName(PLACE_NAME.into()),
            }),
        );
        let refresh = scratch.path("refresh-contexts");
        written(&refresh, "#!/bin/sh\nexit 0\n");
        fs::set_permissions(&refresh, fs::Permissions::from_mode(0o700))
            .expect("the refresh program is executable");
        written(scratch.path("models.datom"), MODELS);
        written(scratch.path("roles.datom"), scratch.roles());
        scratch.sourced();
        scratch
    }

    /// The three belief sources, each a checkout at its own revision, with
    /// its modules declared.
    fn sourced(&self) {
        let [psyche, mind, field] = self.roots();
        for (root, revision) in [(&psyche, "a"), (&mind, "b"), (&field, "c")] {
            written(root.join(".git/HEAD"), format!("{}\n", revision.repeat(40)));
        }
        written(mind.join("notion/role-witness/0.md"), "NOTION_WIRE_BODY");
        written(
            mind.join("role/book-description/0.md"),
            "Publish a current book.",
        );
        written(psyche.join("spirit/core/0.md"), "SPIRIT_BODY");
        written(psyche.join("intent/seat/0.md"), "INTENT_BODY");
        written(psyche.join("vision/model-roles/0.md"), MODEL_ROLES);
        written(
            psyche.join("rationale/representation/0.md"),
            "---\nmodule: rationale:representation:0\n---\n\nRATIONALE_SOURCE_BODY\n",
        );
        written(
            field.join("compensation/illustration/0.md"),
            "---\ndescription: instruction\ndependencies: [rationale:representation:0]\nplacement: user\n---\nEXACT_USER_BODY\n{\"message\":{\"usage\":{\"input_tokens\":2}}}\n",
        );
        for (subject, body) in STATE_MODULES {
            written(field.join(format!("state/{subject}/0.md")), body);
        }
        for root in [&psyche, &mind, &field] {
            support::declare(root);
        }
        written(
            psyche.join("vision/wire/0.3.1.md"),
            "Earlier wire fixture.\n",
        );
        written(psyche.join("vision/wire/0.3.2.md"), WIRE_SELECTED);
        self.declared("{ { Vision wire Number.{ 0 3 1 } } «vision/wire/0.3.1.md» }");
        self.declared("{ { Vision wire Number.{ 0 3 2 } } «vision/wire/0.3.2.md» }");
    }

    /// The roles file, its Models list being the scratch's.
    fn roles(&self) -> String {
        ROLES.replace("MODELS", &self.text("models.datom"))
    }

    /// One more declaration in the psyche source's declarations.
    fn declared(&self, declaration: &str) {
        let [psyche, _, _] = self.roots();
        let declarations = psyche.join("modules.datom");
        let original = fs::read_to_string(&declarations).expect("psyche declarations");
        written(
            &declarations,
            format!(
                "{} {declaration} ]",
                original
                    .trim_end()
                    .strip_suffix(']')
                    .expect("a declarations vector"),
            ),
        );
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.directory.path().join(relative)
    }

    fn text(&self, relative: &str) -> String {
        self.path(relative).to_string_lossy().into_owned()
    }

    fn roots(&self) -> [PathBuf; 3] {
        ["psyche-belief", "mind-belief", "field-belief"].map(|name| self.path(name))
    }

    fn place(&self) -> Place {
        Place {
            place_name: PlaceName(PLACE_NAME.into()),
            runtime: Runtime(self.text(&format!("run/nexus/{PLACE_NAME}"))),
            state: State(self.text(&format!("state/nexus/{PLACE_NAME}"))),
        }
    }

    fn sockets(&self) -> SocketPaths<CurriculumNexus> {
        SocketPaths::<CurriculumNexus>::from(&self.place())
    }

    fn deployment(&self) -> PathBuf {
        Path::new(&self.place().state.0).join("curriculum.deployment")
    }

    fn matrix(&self) -> PathBuf {
        Path::new(&self.place().state.0).join("curriculum.matrix")
    }

    /// The variables every process of the pair and every CLI runs with, so
    /// the place's name resolves inside the scratch directory.
    fn environment(&self) -> [(&'static str, PathBuf); 4] {
        [
            ("XDG_CONFIG_HOME", self.path("config")),
            ("XDG_RUNTIME_DIR", self.path("run")),
            ("XDG_STATE_HOME", self.path("state")),
            ("HOME", self.path("home")),
        ]
    }

    /// The settings that make the configuration Ready, in the order
    /// they are set.
    fn required(&self) -> Vec<meta::Set> {
        let [psyche, mind, field] = self.roots().map(|root| meta::Path(text(&root)));
        vec![
            meta::Set::PsycheRepository(psyche),
            meta::Set::MindContext(mind),
            meta::Set::FieldContext(field),
            meta::Set::RefreshProgram(meta::Path(self.text("refresh-contexts"))),
            meta::Set::RecordsDirectory(meta::Path(self.text("flows"))),
            meta::Set::FrontMatter(support::front_matter()),
            meta::Set::Kinds(support::kinds()),
            meta::Set::LegacyHarnessVisibility(support::legacy_harness_visibility()),
            decoded(include_str!("../reference/edition-main-branch.datom")),
        ]
    }

    fn roles_file(&self) -> meta::Set {
        meta::Set::RolesFile(Some(meta::Path(self.text("roles.datom"))))
    }

    /// Every setting the place is deployed with, in `SettingName` order.
    fn settings(&self) -> Vec<meta::Set> {
        let mut settings = self.required();
        let front_matter = settings
            .iter()
            .position(|set| matches!(set, meta::Set::FrontMatter(_)))
            .expect("required settings include FrontMatter");
        settings.insert(front_matter, self.roles_file());
        settings
    }

    /// The place's deployment, compiled from `sets` as the deployer compiles
    /// it, written whole to the place's state.
    fn deployed(&self, sets: &[meta::Set]) {
        let mut compiler = Command::new(env!("CARGO_BIN_EXE_curriculum-compile-deployment"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the deployment compiler starts");
        std::io::Write::write_all(
            &mut compiler.stdin.take().expect("the compiler's input"),
            shared_translator::encode(&sets.to_vec()).as_bytes(),
        )
        .expect("the settings are written to the compiler");
        let compiled = compiler
            .wait_with_output()
            .expect("the deployment compiler ends");
        assert!(
            compiled.status.success(),
            "the deployment compiles: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        fs::write(self.deployment(), compiled.stdout).expect("the deployment is written");
    }

    /// What the pair wrote on its standard error, the Nexus's and the
    /// translator's reports among it.
    fn reported(&self) -> String {
        fs::read_to_string(self.path("pair.stderr")).unwrap_or_default()
    }

    /// A CLI run on its one datom, in the scratch place.
    fn run(&self, executable: &str, datom: &str) -> std::process::Output {
        Command::new(executable)
            .arg(datom)
            .envs(self.environment())
            .output()
            .expect("the CLI runs")
    }

    /// The public CLI's answer to `request`, as it printed it.
    fn answered(&self, request: &str) -> String {
        let output = self.run(PUBLIC_CLI, request);
        assert!(
            output.status.success(),
            "{request} is answered: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("the answer is text")
    }

    /// The public CLI's answer to `request`, read back as the contract's.
    fn typed(&self, request: &str) -> Output {
        decoded(&self.answered(request))
    }

    /// The refusal Curriculum answers `request` with.
    fn rejected(&self, request: &str) -> Refusal {
        match self.typed(request) {
            Output::Rejected(refusal) => refusal,
            other => panic!("{request} is refused, not answered {other:?}"),
        }
    }

    /// The meta CLI's answer to `input`.
    fn meta(&self, input: &meta::Input) -> meta::Output {
        let output = self.run(META_CLI, &shared_translator::encode(input));
        assert!(
            output.status.success(),
            "{input:?} is answered: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        decoded(&String::from_utf8_lossy(&output.stdout))
    }

    fn observed(&self) -> meta::CurrentConfiguration {
        match self.meta(&meta::Input::Observe) {
            meta::Output::Observed(current) => current,
            other => panic!("the configuration is observed, not {other:?}"),
        }
    }

    fn configured(&self, expected: Option<i64>, set: meta::Set) -> meta::Output {
        self.meta(&meta::Input::Configure(meta::ConfigureRequest {
            configuration_revision_option: expected.map(meta::ConfigurationRevision),
            set,
        }))
    }
}

/// The pair as its launcher runs it, in a scratch place: the launcher and
/// the two processes it started.
struct Pair<'scratch> {
    scratch: &'scratch Scratch,
    launcher: Child,
    members: Vec<Pid>,
    ended: bool,
}

impl<'scratch> Pair<'scratch> {
    /// Starts the pair in the place's runtime directory, made as the service
    /// manager makes it, and waits for each socket of `awaited` to be bound.
    fn started(scratch: &'scratch Scratch, awaited: &[&Path]) -> Self {
        let place = scratch.place();
        fs::create_dir_all(&place.runtime.0).expect("the runtime directory");
        let (appeared, appearances) = channel();
        let mut watcher = notify::recommended_watcher(move |event| {
            let _ = appeared.send(event);
        })
        .expect("a watch on the runtime directory");
        watcher
            .watch(Path::new(&place.runtime.0), RecursiveMode::NonRecursive)
            .expect("the runtime directory is watched");
        let reports = OpenOptions::new()
            .create(true)
            .append(true)
            .open(scratch.path("pair.stderr"))
            .expect("the pair's report file");
        let launcher = Command::new(env!("CARGO_BIN_EXE_curriculum-pair"))
            .arg(shared_translator::encode(&place))
            .arg(env!("CARGO_BIN_EXE_curriculum-nexus"))
            .arg(env!("CARGO_BIN_EXE_curriculum-translator"))
            .args(LAUNCH_LIMITS)
            .envs(scratch.environment())
            .stdin(Stdio::null())
            .stderr(Stdio::from(reports))
            .spawn()
            .expect("the pair launcher starts");
        let mut pending: Vec<&Path> = awaited.to_vec();
        while !pending.is_empty() {
            let event = appearances
                .recv_timeout(DEADLINE)
                .unwrap_or_else(|_| {
                    panic!(
                        "{pending:?} are bound; the pair reported:\n{}",
                        scratch.reported()
                    )
                })
                .expect("the runtime directory's watch reports");
            pending.retain(|socket| {
                !(event.paths.iter().any(|path| path == socket) && socket.exists())
            });
        }
        let children = fs::read_to_string(format!("/proc/{0}/task/{0}/children", launcher.id()))
            .expect("the launcher's children");
        let members = children
            .split_whitespace()
            .map(|child| Pid::from_raw(child.parse().expect("a process id")))
            .collect::<Vec<_>>();
        assert_eq!(
            members.len(),
            2,
            "the launcher started the Nexus and its translator"
        );
        Self {
            scratch,
            launcher,
            members,
            ended: false,
        }
    }

    /// Ends the pair as its service manager ends it, the launcher signalled
    /// to end, and waits for it: it ends both processes, and neither is left.
    /// The runtime directory is then removed, as a unit's is when it stops,
    /// and with it the sockets of the processes the signal ended.
    fn stopped(mut self) {
        kill(
            Pid::from_raw(i32::try_from(self.launcher.id()).expect("a process id")),
            ProcessSignal::SIGTERM,
        )
        .expect("the launcher is signalled");
        self.launcher.wait().expect("the launcher ends");
        self.ended = true;
        for member in &self.members {
            assert!(
                !Path::new(&format!("/proc/{member}")).exists(),
                "the pair's process {member} is ended and reaped; the pair reported:\n{}",
                self.scratch.reported()
            );
        }
        fs::remove_dir_all(&self.scratch.place().runtime.0)
            .expect("the runtime directory is removed");
    }
}

/// Whatever a failed test left running is killed.
impl Drop for Pair<'_> {
    fn drop(&mut self) {
        if self.ended {
            return;
        }
        for member in &self.members {
            let _ = kill(*member, ProcessSignal::SIGKILL);
        }
        let _ = self.launcher.kill();
        let _ = self.launcher.wait();
    }
}

const WIRE_SELECTED: &str = "Selected wire fixture.\n";

#[test]
fn deployed_curriculum_composes_by_ids_and_refuses_retired_paths_and_inline_prose() {
    let scratch = Scratch::made();
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let _pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    assert_eq!(
        scratch.observed(),
        meta::CurrentConfiguration {
            configuration_revision: meta::ConfigurationRevision(10),
            set_vector: scratch.settings(),
            readiness: meta::Readiness::Ready,
        },
        "the deployment is the first configuration, one revision a setting"
    );

    let text = scratch.answered(
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] None }",
    );
    assert!(text.starts_with("StartupComposed."));
    assert!(text.contains("EXACT_USER_BODY"));
    assert!(text.contains(r#"{"message":{"usage":{"input_tokens":2}}}"#));
    assert!(text.contains("field-belief"));
    assert!(text.contains("rationale:representation:0"));
    assert!(text.contains("RATIONALE_SOURCE_BODY"));

    let rationale = scratch.answered("ResolveSources.[ { Rationale representation Single.0 } ]");
    assert!(rationale.starts_with("SourcesResolved."));
    assert!(rationale.contains("rationale/representation/0.md"));
    assert!(rationale.contains("RATIONALE_SOURCE_BODY"));
    assert_eq!(
        scratch.rejected(
            "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } { Rationale representation Single.0 } ] [] [] None }"
        ),
        Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(
            "rationale:representation:0".into()
        )))
    );
    let Output::StartupComposed(explicit) = scratch.typed(
        "ComposeStartup.{ { Operation Book } Claude [ { Intent seat Single.0 } ] [ { Rationale representation Single.0 } ] [] None }",
    ) else {
        panic!("ordinary startup accepts Intent without Spirit");
    };
    assert!(!explicit.system_text.0.contains("RATIONALE_SOURCE_BODY"));
    assert!(explicit.user_text.0.contains("RATIONALE_SOURCE_BODY"));
    let Output::MatchedStartupComposed(matched) = scratch.typed(
        "ComposeMatchedStartup.{ { Operation Book } Claude [ { intent:seat:0 System } { rationale:representation:0 User } ] [] None }",
    ) else {
        panic!("matched startup accepts Intent without Spirit");
    };
    assert_eq!(
        matched.system_payload_sha256,
        explicit.system_payload_sha256
    );
    assert_eq!(matched.user_payload_sha256, explicit.user_payload_sha256);
    assert_eq!(matched.user_parts.0.len(), 1);
    assert!(
        matched.user_parts.0[0]
            .native_part_text
            .0
            .contains("RATIONALE_SOURCE_BODY")
    );
    for request in [
        "ComposeStartup.{ { Operation Book } Claude [] [ { Rationale representation Single.0 } ] [] None }",
        "ComposeMatchedStartup.{ { Operation Book } Claude [ { rationale:representation:0 User } ] [] None }",
    ] {
        assert_eq!(
            scratch.rejected(request),
            Refusal::InvalidRequest(RequestFault::NoSystemModule)
        );
    }
    let ordinary = scratch.answered(
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [] [] None }",
    );
    assert!(ordinary.starts_with("StartupComposed."));
    assert!(!ordinary.contains("Rationale"));
    assert!(!ordinary.contains("RATIONALE_SOURCE_BODY"));

    for (_, body) in STATE_MODULES {
        assert!(!text.contains(body), "State entered startup composition");
    }
    let state_user = scratch.answered(
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { State hosts Single.0 } ] [] None }",
    );
    assert!(state_user.contains("EXACT_HOSTS_STATE"));
    assert!(state_user.contains("field-belief"));
    assert!(state_user.contains("state/hosts/0.md"));
    assert_eq!(
        scratch.rejected(
            "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } { State hosts Single.0 } ] [] [] None }",
        ),
        Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(
            "state:hosts:0".into()
        )))
    );
    let modules = scratch.answered("ModulesVerbose");
    assert!(modules.starts_with("ModulesVerbose."));
    assert_eq!(modules.matches("State").count(), STATE_MODULES.len());
    for (subject, _) in STATE_MODULES {
        assert!(modules.contains(subject));
    }
    for (subject, body) in STATE_MODULES {
        let state = scratch.answered(&format!(
            "ResolveSources.[ {{ State {subject} Single.0 }} ]"
        ));
        assert!(state.contains(body));
    }
    assert!(matches!(
        scratch.rejected("ResolveSources.[ { State absent Single.0 } ]"),
        Refusal::UnknownModule(_)
    ));
    let sources = scratch.answered("ResolveSources.[ { Compensation illustration Single.0 } ]");
    assert!(sources.contains("compensation/illustration/0.md"));
    assert!(sources.contains("rationale/representation/0.md"));
    let current_psyche_revision = "a".repeat(40);
    assert!(
        scratch
            .answered("ResolveSources.[ { Intent seat Single.0 } ]")
            .contains(&current_psyche_revision)
    );
    let Output::SourcesResolved(rows) =
        scratch.typed("ResolveSources.[ { Vision wire Pair.{ 0 3 } } ]")
    else {
        panic!("expected a typed sources reply");
    };
    let [row] = rows.as_slice() else {
        panic!("expected exactly one resolved source");
    };
    assert_eq!(
        row.module_identity.identity_text().unwrap(),
        "vision:wire:0.3.2"
    );
    assert_eq!(row.source_revision.0, current_psyche_revision);
    assert_eq!(row.source_relative_path.0, "vision/wire/0.3.2.md");
    assert_eq!(
        row.source_sha256.0,
        format!("{:x}", Sha256::digest(WIRE_SELECTED))
    );
    let role = scratch.answered(COMPOSE_BOOK);
    assert!(role.contains("Only."));
    assert!(role.contains("EXACT_USER_BODY"));
    assert!(role.contains(r#"{"message":{"usage":{"input_tokens":2}}}"#));
    for (_, body) in STATE_MODULES {
        assert!(!role.contains(body), "State entered role composition");
    }
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("EXACT_HOSTS_STATE")
    );
    the_model_role_table_gives_each_packet_its_model(&scratch);

    let stage = scratch.path("role-projection");
    let packet_path = ".claude/agents/book.md";
    let project = |destinations: &str| {
        Command::new(env!("CARGO_BIN_EXE_curriculum-project"))
            .arg(format!(
                "{{ {} 10000 {} [ {destinations} ] }}",
                sockets.public.display(),
                stage.display()
            ))
            .output()
            .expect("the projection runs")
    };
    let book = format!("{{ {{ book ClaudeAgent }} {packet_path} }}");
    let projected = project(&book);
    assert!(
        projected.status.success(),
        "{}",
        String::from_utf8_lossy(&projected.stdout)
    );
    assert_eq!(projected.stdout, b"RolesProjected.1\n");
    let inventory_path = "skills/generated-role-outputs.datom";
    let provenance_path = "skills/generated-role-provenance.datom";
    let packet = fs::read_to_string(stage.join(packet_path)).unwrap();
    let inventory = fs::read_to_string(stage.join(inventory_path)).unwrap();
    let provenance = fs::read_to_string(stage.join(provenance_path)).unwrap();
    assert!(packet.contains("NOTION_WIRE_BODY"));
    assert!(inventory.contains(packet_path));
    assert!(provenance.contains("notion:role-witness:0"));
    assert!(provenance.contains(&"b".repeat(40)));
    assert!(packet.contains("model: \"claude-haiku-5-5\""));
    let with_tester = project(&format!(
        "{book} {{ {{ tester CodexAgent }} .codex/agents/tester.toml }}"
    ));
    assert_eq!(with_tester.stdout, b"RolesProjected.1\n");
    assert!(String::from_utf8_lossy(&with_tester.stderr).contains("Unrunnable"));
    assert!(!stage.join(".codex/agents/tester.toml").exists());
    assert_eq!(
        fs::read_to_string(stage.join(inventory_path)).unwrap(),
        inventory
    );

    for old in [
        "ResolveSources.[ { Vision wire Span.{ 0 1 } } ]",
        "ResolveSkills.[ { Vision wire All } ]",
        "RebuildSkills",
        "CheckSkills",
        "EditSkills.{ [] [] [] }",
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ «/tmp/arbitrary.md» ] [] None }",
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ «inline prompt text» ] [] None }",
    ] {
        assert!(
            !scratch.run(PUBLIC_CLI, old).status.success(),
            "accepted {old}"
        );
    }
    assert!(!scratch.path("tools").exists());
    assert!(!scratch.path(".claude").exists());

    let [_, _, field] = scratch.roots();
    written(
        field.join("compensation/illustration/0.md"),
        "CHANGED_SOURCE",
    );
    let changed = scratch.answered(
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] None }",
    );
    assert!(changed.starts_with("StartupComposed."));
    assert!(changed.contains("CHANGED_SOURCE"));
    assert!(!changed.contains("EXACT_USER_BODY"));
    let changed_role = scratch.answered(COMPOSE_BOOK);
    assert!(changed_role.contains("CHANGED_SOURCE"));
    assert!(!changed_role.contains("EXACT_USER_BODY"));
    let refused_batch = project(&format!(
        "{book} {{ {{ missing ClaudeAgent }} .claude/agents/missing.md }}"
    ));
    assert!(!refused_batch.status.success());
    assert!(String::from_utf8_lossy(&refused_batch.stdout).starts_with("ProjectionRejected."));
    assert_eq!(fs::read_to_string(stage.join(packet_path)).unwrap(), packet);
    assert_eq!(
        fs::read_to_string(stage.join(inventory_path)).unwrap(),
        inventory
    );
    assert_eq!(
        fs::read_to_string(stage.join(provenance_path)).unwrap(),
        provenance
    );
    assert!(!stage.join(".claude/agents/missing.md").exists());
    assert!(project(&book).status.success());
    assert!(
        fs::read_to_string(stage.join(packet_path))
            .unwrap()
            .contains("CHANGED_SOURCE")
    );

    written(
        field.join("compensation/illustration/0.md"),
        "{{ missing_variable }}",
    );
    for request in [
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] None }",
        COMPOSE_BOOK,
    ] {
        assert_eq!(
            module_fault(scratch.rejected(request)),
            ModuleFault::Template(TemplateFault::UnresolvedVariable)
        );
        // The same refusal read from the Nexus's own socket, apart from the
        // translator's text.
        let Output::Rejected(refusal) = public_answer(&sockets.public, decoded(request)) else {
            panic!("expected a refusal on the wire");
        };
        assert_eq!(
            module_fault(refusal),
            ModuleFault::Template(TemplateFault::UnresolvedVariable)
        );
    }
}

#[test]
fn a_place_with_no_deployment_awaits_its_settings_and_is_published_by_the_last() {
    let scratch = Scratch::made();
    let sockets = scratch.sockets();
    let pair = Pair::started(
        &scratch,
        &[&sockets.meta, &sockets.translator, &sockets.meta_translator],
    );
    let required = scratch.required();
    let names = [
        meta::SettingName::PsycheRepository,
        meta::SettingName::MindContext,
        meta::SettingName::FieldContext,
        meta::SettingName::RefreshProgram,
        meta::SettingName::RecordsDirectory,
        meta::SettingName::FrontMatter,
        meta::SettingName::Kinds,
        meta::SettingName::LegacyHarnessVisibility,
        meta::SettingName::EditionMainBranch,
    ];
    assert_eq!(
        scratch.observed(),
        meta::CurrentConfiguration {
            configuration_revision: meta::ConfigurationRevision(0),
            set_vector: vec![],
            readiness: meta::Readiness::Awaiting(names.to_vec()),
        }
    );
    assert!(scratch.matrix().exists(), "the first use is kept");
    assert!(!sockets.public.exists());
    assert!(!scratch.run(PUBLIC_CLI, "ModulesVerbose").status.success());

    for (index, set) in required.iter().enumerate() {
        assert!(!sockets.public.exists(), "published before it is Ready");
        let readiness = match names[index + 1..].to_vec() {
            awaited if awaited.is_empty() => meta::Readiness::Ready,
            awaited => meta::Readiness::Awaiting(awaited),
        };
        let revision = i64::try_from(index).expect("a small index");
        assert_eq!(
            scratch.configured(Some(revision), set.clone()),
            meta::Output::Configured(meta::ConfiguredState {
                set: set.clone(),
                configuration_revision: meta::ConfigurationRevision(revision + 1),
                readiness,
            })
        );
    }
    assert!(sockets.public.exists(), "answered Ready once published");
    assert!(
        scratch
            .answered("ModulesVerbose")
            .starts_with("ModulesVerbose.")
    );
    assert_eq!(
        scratch.rejected(COMPOSE_STATEBOOK),
        Refusal::RegistryUnavailable(RegistryFailure::RolesUndeclared)
    );

    assert!(matches!(
        scratch.configured(None, scratch.roles_file()),
        meta::Output::Configured(_)
    ));
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("EXACT_HOSTS_STATE")
    );
    // The roles are read when their file is set, and not again by a call:
    // a file changed under them changes nothing until it is set again.
    written(scratch.path("roles.datom"), "not roles");
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("EXACT_HOSTS_STATE")
    );
    assert!(matches!(
        scratch.configured(None, scratch.roles_file()),
        meta::Output::Configured(_)
    ));
    assert!(matches!(
        scratch.rejected(COMPOSE_STATEBOOK),
        Refusal::RegistryUnavailable(RegistryFailure::Unreadable(_))
    ));
    written(scratch.path("roles.datom"), scratch.roles());
    assert!(matches!(
        scratch.configured(None, scratch.roles_file()),
        meta::Output::Configured(_)
    ));
    assert!(matches!(
        scratch.configured(None, meta::Set::RolesFile(None)),
        meta::Output::Configured(_)
    ));
    assert_eq!(
        scratch.rejected(COMPOSE_STATEBOOK),
        Refusal::RegistryUnavailable(RegistryFailure::RolesUndeclared)
    );

    let current = scratch.observed();
    assert_eq!(
        current.configuration_revision,
        meta::ConfigurationRevision(13)
    );
    assert_eq!(
        scratch.configured(Some(4), scratch.roles_file()),
        meta::Output::ConfigureRefused(meta::ConfigurationRefusal::StaleRevision(
            meta::StaleRevision {
                configuration_revision_option: Some(meta::ConfigurationRevision(4)),
                configuration_revision: meta::ConfigurationRevision(13),
            }
        ))
    );
    assert_eq!(
        scratch.observed(),
        current,
        "a stale Configure changes nothing"
    );

    pair.stopped();
    let _reopened = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    assert_eq!(
        scratch.observed(),
        current,
        "the Matrix keeps the configuration"
    );
    assert_eq!(
        scratch.rejected(COMPOSE_STATEBOOK),
        Refusal::RegistryUnavailable(RegistryFailure::RolesUndeclared)
    );
}

#[test]
fn a_running_pair_reads_the_replaced_front_matter_table_on_its_next_request() {
    let scratch = Scratch::made();
    let [psyche, _, _] = scratch.roots();
    written(
        psyche.join("intent/seat/0.md"),
        "---\ntype: intent\nname: seat\nversion: 0.0.0\nroles: [Design, Assistance]\nreviewed-with: a witness\n---\nINTENT_BODY\n",
    );
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    let source = "ResolveSources.[ { Intent seat Single.0 } ]";
    let ordinary =
        "ComposeStartup.{ { Operation Book } Claude [ { Intent seat Single.0 } ] [] [] None }";
    let matched =
        "ComposeMatchedStartup.{ { Operation Book } Claude [ { intent:seat:0 System } ] [] None }";
    let refused = Refusal::SourceIntegrity(IntegrityFailure::HeldModule(
        signal_curriculum_nexus::HeldModule_Data {
            module_identity: support::identity("intent:seat:0"),
            module_fault: ModuleFault::Frontmatter(
                signal_curriculum_nexus::FrontmatterFault::UnsupportedKey(
                    signal_curriculum_nexus::FrontmatterKey("reviewed-with".into()),
                ),
            ),
        },
    ));
    for request in [source, ordinary, matched] {
        assert_eq!(scratch.rejected(request), refused);
    }
    let first = scratch.observed();
    let mut rules = support::front_matter();
    rules.push(meta::FrontMatterRule {
        front_matter_key: meta::FrontMatterKey("reviewed-with".into()),
        front_matter_lines: meta::FrontMatterLines::SingleLine,
        front_matter_value: meta::FrontMatterValue::AnyValue,
    });
    assert!(matches!(
        scratch.configured(
            Some(first.configuration_revision.0),
            meta::Set::FrontMatter(rules.clone())
        ),
        meta::Output::Configured(_)
    ));
    assert!(
        scratch
            .observed()
            .set_vector
            .contains(&meta::Set::FrontMatter(rules))
    );
    for request in [source, ordinary, matched] {
        let answer = scratch.answered(request);
        assert!(answer.contains("INTENT_BODY"), "{answer}");
        assert!(!answer.contains("reviewed-with"), "{answer}");
    }
    let mut configured_kinds = support::kinds();
    configured_kinds
        .iter_mut()
        .find(|row| row.module_kind.0 == "Intent")
        .unwrap()
        .placement = meta::Placement::Prompt;
    configured_kinds
        .iter_mut()
        .find(|row| row.module_kind.0 == "Rationale")
        .unwrap()
        .placement = meta::Placement::System;
    assert!(matches!(
        scratch.configured(None, meta::Set::Kinds(configured_kinds)),
        meta::Output::Configured(_)
    ));
    assert_eq!(
        scratch.rejected(ordinary),
        Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(
            "intent:seat:0".into()
        )))
    );
    assert!(scratch
        .answered("ComposeStartup.{ { Operation Book } Claude [ { Rationale representation Single.0 } ] [] [] None }")
        .starts_with("StartupComposed."));
    assert!(scratch
        .answered("ComposeMatchedStartup.{ { Operation Book } Claude [ { rationale:representation:0 System } ] [] None }")
        .starts_with("MatchedStartupComposed."));
    assert!(matches!(
        scratch.configured(None, meta::Set::Kinds(support::kinds())),
        meta::Output::Configured(_)
    ));
    assert!(scratch.answered(ordinary).starts_with("StartupComposed."));
    assert!(matches!(
        scratch.configured(None, meta::Set::FrontMatter(support::front_matter())),
        meta::Output::Configured(_)
    ));
    for request in [source, ordinary, matched] {
        assert_eq!(scratch.rejected(request), refused);
    }
    pair.stopped();
}

#[test]
fn edition_startup_keeps_one_scope_through_a_main_fallback_and_restart() {
    use signal_curriculum_nexus::{Edition, Ordinal, Project};

    let scratch = Scratch::made();
    let edition_key = "release-line";
    let mut settings = scratch.settings();
    settings.retain(|set| !matches!(set, meta::Set::EditionMainBranch(_)));
    let rules = settings
        .iter_mut()
        .find_map(|setting| match setting {
            meta::Set::FrontMatter(rules) => Some(rules),
            _ => None,
        })
        .expect("the fixture configures front matter");
    rules
        .iter_mut()
        .find(|rule| rule.front_matter_value == meta::FrontMatterValue::Edition)
        .expect("the fixture configures the edition row")
        .front_matter_key = meta::FrontMatterKey(edition_key.into());
    let registry_configuration = curriculum::registry::RegistryConfiguration {
        edition_main_branch: None,
        front_matter: rules.clone(),
        ..support::registry_configuration()
    };
    scratch.deployed(&settings);
    let [psyche, _, _] = scratch.roots();
    let mut declarations = String::from("[\n");
    for (kind, name, number, path, edition, dependencies) in [
        (
            "Intent",
            "thread",
            "1 0 0",
            "branch/1.0.0.md",
            Some("Ethos Second Topic"),
            "vision:bridge:1",
        ),
        (
            "Intent",
            "thread",
            "1 0 0",
            "main/1.0.0.md",
            Some("Ethos Second Trunk"),
            "vision:bridge:1",
        ),
        ("Intent", "thread", "1 0 0", "legacy/1.0.0.md", None, ""),
        (
            "Vision",
            "bridge",
            "1 0 0",
            "bridge/1.0.0.md",
            Some("Ethos Second Trunk"),
            "vision:leaf:1",
        ),
        (
            "Vision",
            "leaf",
            "1 1 0",
            "branch-leaf/1.1.0.md",
            Some("Ethos Second Topic"),
            "",
        ),
        (
            "Vision",
            "leaf",
            "1 2 0",
            "main-leaf/1.2.0.md",
            Some("Ethos Second Trunk"),
            "",
        ),
        (
            "Vision",
            "leaf",
            "1 3 0",
            "other-ordinal/1.3.0.md",
            Some("Ethos First Topic"),
            "",
        ),
        (
            "Vision",
            "leaf",
            "1 4 0",
            "other-project/1.4.0.md",
            Some("Nexus Second Topic"),
            "",
        ),
        (
            "Vision",
            "leaf",
            "1 5 0",
            "other-branch/1.5.0.md",
            Some("Ethos Second Other"),
            "",
        ),
    ] {
        declarations.push_str(&format!(
            "  {{ {{ {kind} {name} Number.{{ {number} }} }} {path} }}\n"
        ));
        let body = match edition {
            Some(edition) => format!(
                "---\n{edition_key}: \"{{ {edition} }}\"\ndependencies: [{dependencies}]\n---\n{path}\n"
            ),
            None => format!("{path}\n"),
        };
        written(psyche.join(path), body);
    }
    declarations.push_str("]\n");
    written(psyche.join("modules.datom"), declarations);
    let curriculum = Curriculum {
        registry: SkillRegistry::from_context_repositories(
            &scratch.roots(),
            &["a", "b", "c"].map(|revision| revision.repeat(40)),
            &registry_configuration,
        )
        .unwrap(),
        roles: HeldRoles::Undeclared.into(),
        models: Default::default(),
        records_root: scratch.path("flows"),
    };
    let no_main = Output::Rejected(Refusal::RegistryUnavailable(
        RegistryFailure::EditionMainBranchUnavailable,
    ));
    for request in intent_startups("thread", "None") {
        assert_eq!(
            decoded::<Input>(&request).answer(&curriculum),
            no_main,
            "{request}"
        );
    }
    let Output::Modules(inventory) = Input::Modules.answer(&curriculum) else {
        panic!("the three identities are admitted before a branch is configured");
    };
    let sockets = scratch.sockets();
    let ready = [
        &*sockets.meta,
        &*sockets.public,
        &*sockets.translator,
        &*sockets.meta_translator,
    ];
    let pair = Pair::started(
        &scratch,
        &[&sockets.meta, &sockets.translator, &sockets.meta_translator],
    );
    let matched = |branch| {
        format!(
            "ComposeMatchedStartup.{{ {{ Code Curriculum }} Codex [ {{ intent:thread:1 System }} ] [] Some.{{ Ethos Second {branch} }} }}"
        )
    };
    let matched_topic = matched("Topic");
    assert_eq!(
        decoded::<Input>(&matched_topic).answer(&curriculum),
        no_main
    );
    let identities: std::collections::HashSet<_> = inventory
        .into_iter()
        .filter(|module| module.module_identity.module_subject.0 == "thread")
        .map(|module| module.module_identity.edition_option)
        .collect();
    let edition = |branch: &str| Edition {
        project: Project("Ethos".into()),
        ordinal: Ordinal::Second,
        branch_name: BranchName(branch.into()),
    };
    assert_eq!(
        identities,
        std::collections::HashSet::from([None, Some(edition("Trunk")), Some(edition("Topic"))])
    );
    let before = scratch.observed();
    assert_eq!(
        before.readiness,
        meta::Readiness::Awaiting(vec![meta::SettingName::EditionMainBranch])
    );
    assert!(!sockets.public.exists());
    let invalid = BranchName("Project default".into());
    assert_eq!(
        scratch.configured(
            Some(before.configuration_revision.0),
            meta::Set::EditionMainBranch(invalid.clone())
        ),
        meta::Output::ConfigureRefused(meta::ConfigurationRefusal::InvalidEditionMainBranch(
            invalid
        ))
    );
    assert_eq!(scratch.observed(), before);
    assert!(!sockets.public.exists());
    assert!(matches!(
        scratch.configured(
            None,
            meta::Set::EditionMainBranch(BranchName("Trunk".into()))
        ),
        meta::Output::Configured(meta::ConfiguredState {
            readiness: meta::Readiness::Ready,
            ..
        })
    ));
    assert!(sockets.public.exists());
    pair.stopped();
    let _pair = Pair::started(&scratch, &ready);
    assert!(
        scratch
            .observed()
            .set_vector
            .contains(&meta::Set::EditionMainBranch(BranchName("Trunk".into())))
    );

    let Output::MatchedStartupComposed(topic) = scratch.typed(&matched_topic) else {
        panic!("the Topic startup composes");
    };
    assert_eq!(
        topic.matched_startup_selection.edition_option,
        Some(edition("Topic"))
    );
    let topic_paths = ["branch-leaf/1.1.0.md", "bridge/1.0.0.md", "branch/1.0.0.md"];
    let mut parts: Vec<_> = topic
        .system_parts
        .0
        .iter()
        .chain(&topic.user_parts.0)
        .collect();
    parts.sort_by_key(|part| part.composition_ordinal);
    assert_eq!(
        parts
            .iter()
            .map(|part| part.context_provenance.source_relative_path.0.as_str())
            .collect::<Vec<_>>(),
        topic_paths
    );
    let Output::StartupComposed(ordinary) = scratch.typed(
        "ComposeStartup.{ { Code Curriculum } Codex [ { Intent thread Single.1 } ] [] [] Some.{ Ethos Second Topic } }"
    ) else {
        panic!("ordinary startup uses the same lookup");
    };
    assert_eq!(
        ordinary
            .context_provenance_vector
            .iter()
            .map(|entry| entry.source_relative_path.0.as_str())
            .collect::<Vec<_>>(),
        topic_paths
    );
    let Output::MatchedStartupComposed(main) = scratch.typed(&matched("Trunk")) else {
        panic!("the Trunk startup composes");
    };
    assert_eq!(
        main.system_parts.0[0]
            .context_provenance
            .source_relative_path
            .0,
        "main/1.0.0.md"
    );
    assert_eq!(
        main.user_parts.0[0]
            .context_provenance
            .source_relative_path
            .0,
        "main-leaf/1.2.0.md"
    );

    let Output::MatchedStartupComposed(legacy) = scratch.typed(
        "ComposeMatchedStartup.{ { Code Curriculum } Codex [ { intent:thread:1 System } ] [] None }"
    ) else {
        panic!("the old identity composes without an edition");
    };
    let legacy = &legacy.system_parts.0[0].context_provenance;
    assert_eq!(legacy.source_relative_path.0, "legacy/1.0.0.md");
    assert_eq!(legacy.module_identity.edition_option, None);

    // The same numeric point is legal across editions, but not twice
    // within one project, ordinal and branch.
    let path = psyche.join("main/1.0.0.md");
    let source = fs::read_to_string(&path)
        .unwrap()
        .replace("Ethos Second Trunk", "Ethos Second Topic");
    written(path, source);
    assert!(matches!(
        scratch.rejected(&matched_topic),
        Refusal::RegistryUnavailable(RegistryFailure::Unreadable(
            signal_curriculum_nexus::SourceFailure::DuplicateModule(identity)
        )) if identity.edition_option == Some(edition("Topic"))
    ));
}

fn intent_startups(subject: &str, edition: &str) -> [String; 2] {
    [
        format!(
            "ComposeStartup.{{ {{ Code Curriculum }} Codex [ {{ Intent {subject} Single.1 }} ] [] [] {edition} }}"
        ),
        format!(
            "ComposeMatchedStartup.{{ {{ Code Curriculum }} Codex [ {{ intent:{subject}:1 System }} ] [] {edition} }}"
        ),
    ]
}

#[test]
fn edition_selection_refuses_ambiguous_main_names_and_uneditioned_dependencies() {
    let scratch = Scratch::made();
    let [psyche, _, _] = scratch.roots();
    for (subject, number, path, edition, dependency) in [
        (
            "main-only",
            "1 0 0",
            "main/1.0.0.md",
            Some("Nexus First Main"),
            "",
        ),
        (
            "main-only",
            "1 2 0",
            "other/1.2.0.md",
            Some("Nexus First Other"),
            "",
        ),
        (
            "foreign",
            "1 0 0",
            "foreign/1.0.0.md",
            Some("Nexus First Other"),
            "",
        ),
        ("legacy-only", "1 0 0", "legacy/1.0.0.md", None, ""),
        (
            "branch-context",
            "1 0 0",
            "branch-context/1.0.0.md",
            Some("Nexus First Topic"),
            "intent:legacy-only:1",
        ),
        (
            "same-point",
            "1 0 0",
            "same-first/1.0.0.md",
            Some("Nexus First Main"),
            "",
        ),
        (
            "same-point",
            "1 0 0",
            "same-second/1.0.0.md",
            Some("Nexus Second Main"),
            "",
        ),
        (
            "two-points",
            "1 0 0",
            "older/1.0.0.md",
            Some("Nexus First Main"),
            "",
        ),
        (
            "two-points",
            "1 1 0",
            "newer/1.1.0.md",
            Some("Nexus Second Main"),
            "",
        ),
        (
            "cross-project",
            "1 0 0",
            "cross-nexus/1.0.0.md",
            Some("Nexus First Main"),
            "",
        ),
        (
            "cross-project",
            "1 0 0",
            "cross-ethos/1.0.0.md",
            Some("Ethos First Main"),
            "",
        ),
        (
            "ambiguous-context",
            "1 0 0",
            "ambiguous-context/1.0.0.md",
            None,
            "intent:two-points:1",
        ),
    ] {
        let header = edition.map_or_else(String::new, |edition| {
            format!("edition: \"{{ {edition} }}\"\n")
        });
        written(
            psyche.join(path),
            format!("---\n{header}dependencies: [{dependency}]\n---\n{path}\n"),
        );
        scratch.declared(&format!(
            "{{ {{ Intent {subject} Number.{{ {number} }} }} {path} }}"
        ));
    }
    let mixed = [
        (
            "main-newer",
            ("1 0 0", "legacy/1.0.0.md"),
            ("1 1 0", "main/1.1.0.md"),
        ),
        (
            "legacy-newer",
            ("1 1 0", "legacy/1.1.0.md"),
            ("1 0 0", "main/1.0.0.md"),
        ),
        (
            "mixed-tie",
            ("1 0 0", "legacy/1.0.0.md"),
            ("1 0 0", "main/1.0.0.md"),
        ),
    ];
    for (subject, legacy, main) in mixed {
        for ((number, suffix), header) in [
            (legacy, ""),
            (main, "---\nedition: \"{ Nexus First Main }\"\n---\n"),
        ] {
            let path = format!("{subject}/{suffix}");
            written(psyche.join(&path), format!("{header}{path}\n"));
            scratch.declared(&format!(
                "{{ {{ Intent {subject} Number.{{ {number} }} }} {path} }}"
            ));
        }
    }
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let _pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );

    for (subject, expected) in [
        ("main-only", "main/1.0.0.md"),
        ("main-newer", "main-newer/main/1.1.0.md"),
        ("legacy-newer", "legacy-newer/legacy/1.1.0.md"),
        ("mixed-tie", "mixed-tie/legacy/1.0.0.md"),
    ] {
        for request in intent_startups(subject, "None") {
            let response = scratch.typed(&request);
            let provenance = match &response {
                Output::StartupComposed(value) => &value.context_provenance_vector[0],
                Output::MatchedStartupComposed(value) => {
                    &value.system_parts.0[0].context_provenance
                }
                other => panic!("{request} composes, not {other:?}"),
            };
            assert_eq!(provenance.source_relative_path.0, expected, "{request}");
        }
    }
    let topic = "Some.{ Nexus First Topic }";
    for edition in ["None", topic] {
        for request in intent_startups("foreign", edition) {
            assert_eq!(
                scratch.rejected(&request),
                Refusal::UnknownModule(support::reference("intent:foreign:1"))
            );
        }
    }
    let legacy = Refusal::EditionSelection(EditionSelectionFailure::UneditionedModule(
        support::reference("intent:legacy-only:1"),
    ));
    for subject in ["legacy-only", "branch-context"] {
        for request in intent_startups(subject, topic) {
            assert_eq!(scratch.rejected(&request), legacy, "{request}");
        }
    }
    for (subject, conflicting) in [
        ("same-point", "intent:same-point:1"),
        ("two-points", "intent:two-points:1"),
        ("cross-project", "intent:cross-project:1"),
        ("ambiguous-context", "intent:two-points:1"),
    ] {
        let refusal = Refusal::EditionSelection(EditionSelectionFailure::ConflictingEditions(
            support::reference(conflicting),
        ));
        for request in intent_startups(subject, "None") {
            assert_eq!(scratch.rejected(&request), refusal, "{request}");
        }
    }
}

#[test]
fn a_meta_0_2_5_matrix_keeps_front_matter_and_accepts_the_typed_row() {
    let scratch = Scratch::made();
    written(
        scratch.matrix(),
        include_bytes!("fixtures/meta-0.2.5/curriculum.matrix"),
    );
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let arrived = [
        &*sockets.meta,
        &*sockets.translator,
        &*sockets.meta_translator,
    ];
    let pair = Pair::started(&scratch, &arrived);
    let prior: meta::Set = decoded(
        "FrontMatter.[ { edition SingleLine AnyValue } { visibility SingleLine OneOf.[ start legacy-harness ] } ]",
    );
    let old = scratch.observed();
    assert_eq!(old.configuration_revision, meta::ConfigurationRevision(1));
    assert_eq!(old.set_vector, [prior]);
    assert_eq!(
        old.readiness,
        meta::Readiness::Awaiting(vec![
            meta::SettingName::PsycheRepository,
            meta::SettingName::MindContext,
            meta::SettingName::FieldContext,
            meta::SettingName::RefreshProgram,
            meta::SettingName::RecordsDirectory,
            meta::SettingName::Kinds,
            meta::SettingName::LegacyHarnessVisibility,
            meta::SettingName::EditionMainBranch,
        ])
    );
    let next: meta::Set = decoded(
        "FrontMatter.[ { edition SingleLine Edition } { visibility SingleLine OneOf.[ start legacy-harness ] } ]",
    );
    assert!(matches!(
        scratch.configured(Some(1), next.clone()),
        meta::Output::Configured(meta::ConfiguredState {
            configuration_revision: meta::ConfigurationRevision(2),
            ..
        })
    ));
    pair.stopped();
    let _restarted = Pair::started(&scratch, &arrived);
    let current = scratch.observed();
    assert_eq!(
        current.configuration_revision,
        meta::ConfigurationRevision(2)
    );
    assert_eq!(current.set_vector, [next]);
    assert_eq!(current.readiness, old.readiness);
    let mut required = scratch.required();
    let main = required.pop().unwrap();
    for set in required {
        if !matches!(set, meta::Set::FrontMatter(_)) {
            assert!(matches!(
                scratch.configured(None, set),
                meta::Output::Configured(_)
            ));
        }
    }
    assert_eq!(
        scratch.observed().readiness,
        meta::Readiness::Awaiting(vec![meta::SettingName::EditionMainBranch])
    );
    assert!(!sockets.public.exists());
    assert!(matches!(
        scratch.configured(None, main),
        meta::Output::Configured(meta::ConfiguredState {
            readiness: meta::Readiness::Ready,
            ..
        })
    ));
    assert!(scratch.answered("Modules").starts_with("Modules."));
}

#[test]
fn a_kept_configuration_outlasts_a_restart_and_a_changed_deployment() {
    let scratch = Scratch::made();
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let ready: [&Path; 4] = [
        &sockets.meta,
        &sockets.public,
        &sockets.translator,
        &sockets.meta_translator,
    ];
    let pair = Pair::started(&scratch, &ready);
    let kept = scratch.observed();
    assert_eq!(kept.readiness, meta::Readiness::Ready);
    pair.stopped();

    scratch.deployed(&scratch.required());
    let _reopened = Pair::started(&scratch, &ready);
    assert_eq!(
        scratch.observed(),
        kept,
        "a place's deployment is read at its first use alone"
    );
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("EXACT_HOSTS_STATE")
    );
}

#[test]
fn invalid_decoded_settings_are_reported_and_the_rest_of_the_seed_is_kept() {
    let scratch = Scratch::made();
    let mut valid = scratch.settings();
    assert!(matches!(valid.pop(), Some(meta::Set::EditionMainBranch(_))));
    let mut seed = valid.clone();
    let invalid = ["project default", "a;b"];
    for (position, branch) in invalid.into_iter().enumerate() {
        seed.insert(
            position + 1,
            meta::Set::EditionMainBranch(BranchName(branch.into())),
        );
    }
    scratch.deployed(&seed);
    let sockets = scratch.sockets();
    let meta_only = [
        &*sockets.meta,
        &*sockets.translator,
        &*sockets.meta_translator,
    ];
    let pair = Pair::started(&scratch, &meta_only);
    let kept = meta::CurrentConfiguration {
        configuration_revision: meta::ConfigurationRevision(valid.len().try_into().unwrap()),
        set_vector: valid,
        readiness: meta::Readiness::Awaiting(vec![meta::SettingName::EditionMainBranch]),
    };
    assert_eq!(scratch.observed(), kept);
    assert!(!sockets.public.exists());
    let diagnostics = scratch.reported();
    for branch in invalid {
        assert!(
            diagnostics.lines().any(|line| {
                line.contains("skips deployment setting EditionMainBranch")
                    && line.contains("InvalidEditionMainBranch")
                    && line.contains(branch)
            }),
            "{diagnostics}"
        );
    }
    pair.stopped();
    scratch.deployed(&scratch.settings());
    let _reopened = Pair::started(&scratch, &meta_only);
    assert_eq!(
        scratch.observed(),
        kept,
        "the kept settings supersede the new seed"
    );
    assert!(!sockets.public.exists());
}

#[test]
fn an_undecodable_deployment_is_reported_and_nothing_is_kept() {
    let scratch = Scratch::made();
    fs::write(scratch.deployment(), b"not a Signal of settings").expect("a broken deployment");
    let sockets = scratch.sockets();
    let pair = Pair::started(
        &scratch,
        &[&sockets.meta, &sockets.translator, &sockets.meta_translator],
    );
    let unset = scratch.observed();
    assert_eq!(unset.configuration_revision, meta::ConfigurationRevision(0));
    assert!(unset.set_vector.is_empty());
    assert!(!sockets.public.exists());
    assert!(
        scratch
            .reported()
            .contains("Curriculum keeps no configuration"),
        "the deployment's fault is reported:\n{}",
        scratch.reported()
    );
    pair.stopped();

    scratch.deployed(&scratch.settings());
    let _redeployed = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    let taken = scratch.observed();
    assert_eq!(
        taken.configuration_revision,
        meta::ConfigurationRevision(10)
    );
    assert_eq!(taken.readiness, meta::Readiness::Ready);
}

#[test]
fn a_deployment_linked_to_nothing_is_reported_and_taken_once_its_target_is_there() {
    let scratch = Scratch::made();
    let target = scratch.path("deployments/curriculum.deployment");
    fs::create_dir_all(target.parent().expect("the target's directory"))
        .expect("the deployments directory");
    std::os::unix::fs::symlink(&target, scratch.deployment()).expect("a link to nothing");
    let sockets = scratch.sockets();
    let pair = Pair::started(
        &scratch,
        &[&sockets.meta, &sockets.translator, &sockets.meta_translator],
    );
    let unset = scratch.observed();
    assert_eq!(unset.configuration_revision, meta::ConfigurationRevision(0));
    assert!(unset.set_vector.is_empty());
    assert!(!sockets.public.exists());
    assert!(
        scratch.reported().contains("could not be read"),
        "the deployment's fault is reported:\n{}",
        scratch.reported()
    );
    pair.stopped();

    scratch.deployed(&scratch.settings());
    assert!(
        target.exists(),
        "the deployment is written through its link"
    );
    let _repaired = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    let taken = scratch.observed();
    assert_eq!(
        taken.configuration_revision,
        meta::ConfigurationRevision(10)
    );
    assert_eq!(taken.readiness, meta::Readiness::Ready);
}

#[test]
fn a_declaration_that_places_no_module_is_reported_when_first_read() {
    let scratch = Scratch::made();
    scratch.declared("{ { Spirit audit Single.0 } «spirit/audit/0.md» }");
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let _pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    let finding = "spirit/audit/0.md";
    for _ in 0..2 {
        let modules = scratch.answered("ModulesVerbose");
        assert!(modules.starts_with("ModulesVerbose."));
        assert!(!modules.contains("audit"));
    }
    assert_eq!(
        scratch.reported().matches(finding).count(),
        1,
        "the finding is reported once while it stands:\n{}",
        scratch.reported()
    );
}

/// The model-role table is read at start and when the roles file is set,
/// before any public input, and each read's finding is reported once while
/// it stands; a packet that names its model is composed all the while.
#[test]
fn the_model_role_table_is_read_at_start_and_when_the_roles_file_is_set() {
    let scratch = Scratch::made();
    let [psyche, _, _] = scratch.roots();
    written(
        psyche.join("vision/model-roles/0.md"),
        MODEL_ROLES.replace("```datom", "```"),
    );
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let _pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    let reported = |finding: &str| scratch.reported().matches(finding).count();
    scratch.observed();
    assert_eq!(
        reported("TableFences"),
        1,
        "the table is read at start:\n{}",
        scratch.reported()
    );
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("claude-sonnet-5-5")
    );
    assert_eq!(
        reported("TableFences"),
        1,
        "a standing finding is not repeated"
    );

    let elsewhere = scratch.path("elsewhere-roles.datom");
    written(
        &elsewhere,
        scratch.roles().replace(
            "{ Vision model-roles Single.0 }",
            "{ Vision absent-roles Single.0 }",
        ),
    );
    assert!(matches!(
        scratch.configured(
            None,
            meta::Set::RolesFile(Some(meta::Path(text(&elsewhere))))
        ),
        meta::Output::Configured(_)
    ));
    assert_eq!(
        reported("TableNotHeld"),
        1,
        "the table is read when the roles file is set:\n{}",
        scratch.reported()
    );
    assert_eq!(
        scratch.rejected(COMPOSE_BOOK),
        Refusal::Unheld(signal_curriculum_nexus::Unheld_Data {
            role_selection: signal_curriculum_nexus::RoleSelection {
                role_name: signal_curriculum_nexus::RoleName("book".into()),
                surface: signal_curriculum_nexus::Surface::ClaudeAgent,
            },
            work_role: signal_curriculum_nexus::WorkRole("Publisher".into()),
        })
    );
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("claude-sonnet-5-5")
    );
    assert_eq!(
        reported("TableNotHeld"),
        1,
        "a standing finding is not repeated"
    );
    assert_eq!(reported("TableFences"), 1);
}

#[test]
fn a_conflicting_model_roles_module_is_reported_with_its_typed_refusal() {
    let scratch = Scratch::made();
    let [psyche, _, _] = scratch.roots();
    for (path, project) in [
        ("vision/model-roles/0.md", "Nexus"),
        ("vision/model-roles/other/0.md", "Ethos"),
    ] {
        written(
            psyche.join(path),
            MODEL_ROLES.replacen(
                "---\n",
                &format!("---\nedition: \"{{ {project} First Main }}\"\n"),
                1,
            ),
        );
    }
    scratch.declared("{ { Vision model-roles Single.0 } vision/model-roles/other/0.md }");
    scratch.deployed(&scratch.settings());
    let sockets = scratch.sockets();
    let _pair = Pair::started(
        &scratch,
        &[
            &sockets.meta,
            &sockets.public,
            &sockets.translator,
            &sockets.meta_translator,
        ],
    );
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("claude-sonnet-5-5")
    );
    let reported = scratch.reported();
    let findings = reported
        .lines()
        .filter(|line| line.starts_with("TableUnresolved."))
        .map(decoded::<ModelFinding>)
        .collect::<Vec<_>>();
    let reference = support::reference("vision:model-roles:0");
    assert_eq!(
        findings,
        [ModelFinding::TableUnresolved(Refusal::EditionSelection(
            EditionSelectionFailure::ConflictingEditions(reference),
        ))],
        "{reported}"
    );
    assert!(!reported.contains("TableNotHeld"), "{reported}");
}

/// Each packet runs the model the table gives its work role, or the one it
/// names; an edit to the table reaches the next composition; a packet whose
/// surface does not run its model, or whose role two models claim, is
/// refused and given no other model.
fn the_model_role_table_gives_each_packet_its_model(scratch: &Scratch) {
    use signal_curriculum_nexus::{
        ModelName, RoleName, RoleSelection, Surface, Unheld_Data, Unrunnable_Data, WorkRole,
    };
    let selection = |name: &str, surface| RoleSelection {
        role_name: RoleName(name.into()),
        surface,
    };
    assert!(scratch.answered(COMPOSE_BOOK).contains("claude-haiku-5-5"));
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("claude-sonnet-5-5")
    );
    assert_eq!(
        scratch.rejected(COMPOSE_TESTER),
        Refusal::Unrunnable(Unrunnable_Data {
            role_selection: selection("tester", Surface::CodexAgent),
            model_name: ModelName("Sonnet".into()),
        })
    );
    let [psyche, _, _] = scratch.roots();
    let table = psyche.join("vision/model-roles/0.md");
    written(
        &table,
        MODEL_ROLES.replace(
            "[ { Sonnet [ Tester ] }\n  { Haiku [ Publisher ] }\n  { Luna [] } ]",
            "[ { Sonnet [] } { Haiku [ Publisher ] } { Luna [ Tester ] } ]",
        ),
    );
    assert!(scratch.answered(COMPOSE_TESTER).contains("gpt-6-luna"));
    written(
        &table,
        MODEL_ROLES.replace(
            "[ { Sonnet [ Tester ] }\n  { Haiku [ Publisher ] }\n  { Luna [] } ]",
            "[ { Sonnet [ Publisher ] } { Haiku [ Publisher ] } { Luna [ Tester ] } ]",
        ),
    );
    assert_eq!(
        scratch.rejected(COMPOSE_BOOK),
        Refusal::Unheld(Unheld_Data {
            role_selection: selection("book", Surface::ClaudeAgent),
            work_role: WorkRole("Publisher".into()),
        })
    );
    assert!(
        scratch
            .answered(COMPOSE_STATEBOOK)
            .contains("claude-sonnet-5-5")
    );
    written(&table, MODEL_ROLES);
    assert!(scratch.answered(COMPOSE_BOOK).contains("claude-haiku-5-5"));
}

/// The fault of the held module that a refusal names.
fn module_fault(refusal: Refusal) -> ModuleFault {
    let Refusal::SourceIntegrity(IntegrityFailure::HeldModule(held)) = refusal else {
        panic!("expected the fault of a held module, found {refusal:?}");
    };
    held.module_fault
}

/// The one answer the Nexus's public socket gives `input`, greeted and
/// followed to its end as the translator reads it.
fn public_answer(socket: &Path, input: signal_curriculum_nexus::Input) -> Output {
    let stream = UnixStream::connect(socket).expect("the public socket accepts");
    let mut connection = QueryingConnection::<signal_curriculum_nexus::Input, Output>::greeted(
        stream,
        Patience::Progress(DEADLINE),
        FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
    )
    .expect("the contract is settled");
    connection.open(input).expect("the exchange opens");
    let mut answers = Vec::new();
    connection
        .follow::<ExchangeError>(|output| {
            answers.push(output);
            Ok(())
        })
        .expect("the exchange ends completed");
    let [answer] = <[Output; 1]>::try_from(answers).expect("exactly one answer");
    answer
}

fn written(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().expect("a file's directory")).expect("its directory");
    fs::write(path, contents).expect("the fixture is written");
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
