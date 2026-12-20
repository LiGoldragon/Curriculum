//! Real local refs drive the executable; generated output never reads the worktree.
use std::{
    fs,
    io::{BufRead, BufReader},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread::{self, JoinHandle},
    time::Duration,
};

#[path = "../src/projection_types.rs"]
mod projection_types;

use datom_codec::{Actualizing, Budget, Potential};
use projection_types::{CandidateWritten, WatchEvent, WatchRefusal};

const SKILL: &str = ".agents/skills/knowledge:briefing:0/SKILL.md";
const PACKET: &str = ".codex/agents/witness.toml";
const DECLARATIONS: &str = "[ { { Knowledge briefing Single.0 } knowledge/briefing/0.md } ]";
const BRIEFING: &str = "knowledge/briefing/0.md";

fn write(root: &Path, relative: &str, bytes: &str) {
    let file = root.join(relative);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, bytes).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap().trim().into()
}

fn commit(root: &Path) -> String {
    git(root, &["add", "."]);
    git(root, &["commit", "--allow-empty", "-m", "fixture"]);
    git(root, &["rev-parse", "HEAD"])
}

fn skill(root: &Path, body: &str) {
    write(
        root,
        BRIEFING,
        &format!("---\ndescription: Briefing\nvisibility: legacy-harness\n---\n{body}\n"),
    );
}

struct Watch {
    child: Child,
    read: Option<JoinHandle<()>>,
    events: Receiver<String>,
}

impl Watch {
    fn command(request: String) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_curriculum-watch"));
        command.arg(request);
        command
    }

    fn start(request: String) -> Self {
        Self::start_command(Self::command(request))
    }

    fn start_command(mut command: Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sent, events) = mpsc::channel();
        let read = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sent.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let watch = Self {
            child,
            read: Some(read),
            events,
        };
        assert_eq!(watch.event(), WatchEvent::Watching);
        watch
    }

    fn event(&self) -> WatchEvent {
        let text = self.events.recv_timeout(Duration::from_secs(15)).unwrap();
        Potential::<WatchEvent>::from(text.as_str())
            .actualize(&mut Budget {
                remaining: text.len() as i64,
                reader: protos::ReaderBudget::try_from(text.len()).unwrap(),
                depth: 0,
                maximum_depth: text.len() as i64,
            })
            .unwrap_or_else(|error| panic!("{text}: {error:?}"))
    }

    fn candidate(&self) -> CandidateWritten {
        match self.event() {
            WatchEvent::Projected(candidate) => candidate,
            other => panic!("expected a completed candidate, got {other:?}"),
        }
    }

    fn quiet(&self) {
        assert_eq!(
            self.events.recv_timeout(Duration::from_millis(300)),
            Err(RecvTimeoutError::Timeout)
        );
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = self.read.take().unwrap().join();
    }
}

fn candidates(parent: &Path) -> Vec<PathBuf> {
    fs::read_dir(parent)
        .unwrap()
        .map(|item| item.unwrap().path())
        .collect()
}

struct Fixture {
    scratch: tempfile::TempDir,
    psyche: PathBuf,
    mind: PathBuf,
    field: PathBuf,
    target: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path();
        let [psyche, mind, field] = ["psyche", "mind", "field"].map(|name| base.join(name));
        for root in [&psyche, &mind, &field] {
            fs::create_dir(root).unwrap();
            git(root, &["init", "-b", "main"]);
            write(root, "modules.datom", "[]");
        }
        write(
            &psyche,
            "modules.datom",
            "[ { { Vision model-roles Single.0 } vision/model-roles/0.md } { { Role witness Single.0 } role/witness/0.md } ]",
        );
        write(
            &psyche,
            "vision/model-roles/0.md",
            "```datom\n[ { Luna [ Tester ] } ]\n```\n",
        );
        write(&psyche, "role/witness/0.md", "A fixture role.");
        write(
            &psyche,
            ".gitattributes",
            "role/witness/0.md export-ignore\n",
        );
        write(&mind, "modules.datom", DECLARATIONS);
        write(
            &mind,
            ".gitattributes",
            "knowledge/briefing/0.md export-subst\n",
        );
        skill(&mind, "BASELINE_COMMITTED");
        for root in [&psyche, &mind, &field] {
            commit(root);
        }
        write(
            base,
            "models.datom",
            "Configure.Models.[ { Luna gpt-fixture } ]",
        );
        write(
            base,
            "roles.datom",
            &format!(
                "{{ {{ Vision model-roles Single.0 }} {{ «{}/models.datom» [ Configure Models ] }} [ {{ CodexAgent [ Luna ] }} ] [ {{ witness CodexAgent Role.Tester Medium Unrestricted {{ Role witness Single.0 }} [ {{ Knowledge briefing Single.0 }} ] Inherit Any }} ] }}",
                base.display()
            ),
        );
        for (file, text) in [
            ("kinds", include_str!("../reference/kinds.datom")),
            (
                "visibility",
                include_str!("../reference/legacy-harness-visibility.datom"),
            ),
            (
                "front-matter",
                include_str!("../reference/front-matter.datom"),
            ),
            (
                "edition-main-branch",
                include_str!("../reference/edition-main-branch.datom"),
            ),
        ] {
            write(base, file, text);
        }
        let target = base.join("candidates");
        fs::create_dir(&target).unwrap();
        Self {
            scratch,
            psyche,
            mind,
            field,
            target,
        }
    }

    fn request(&self, program: &Path, mind: &Path, packet: &str) -> String {
        // Deliberately do not write the checkouts in the registry's order.
        format!(
            "{{ «{program}» {{ Field.{{ «{p}/field» refs/heads/main }} Psyche.{{ «{p}/psyche» refs/heads/main }} Mind.{{ «{mind}» refs/heads/main }} }} «{p}/kinds» «{p}/visibility» «{p}/front-matter» «{p}/edition-main-branch» «{p}/roles.datom» «{p}/candidates» [ {{ {{ witness CodexAgent }} {packet} }} ] }}",
            p = self.scratch.path().display(),
            mind = mind.display(),
            program = program.display(),
        )
    }

    fn watch(&self) -> Watch {
        Watch::start(self.request(Path::new("git"), &self.mind, PACKET))
    }
}

#[test]
fn the_watcher_uses_configured_trunk_for_skills_and_edition_conflicts() {
    let fixture = Fixture::new();
    write(
        fixture.scratch.path(),
        "edition-main-branch",
        "EditionMainBranch.Trunk\n",
    );
    write(
        &fixture.mind,
        BRIEFING,
        "---\ndescription: Briefing\nvisibility: legacy-harness\nedition: \"{ Nexus First Trunk }\"\n---\nTRUNK_COMMITTED\n",
    );
    let contested = "{ { Knowledge contested Single.0 } knowledge/contested/0.md }";
    for (root, ordinal) in [(&fixture.mind, "First"), (&fixture.field, "Second")] {
        let existing = fs::read_to_string(root.join("modules.datom")).unwrap();
        let without_close = existing.trim_end().strip_suffix(']').unwrap();
        write(
            root,
            "modules.datom",
            &format!("{without_close} {contested} ]"),
        );
        write(
            root,
            "knowledge/contested/0.md",
            &format!(
                "---\ndescription: Contested\nvisibility: legacy-harness\nedition: \"{{ Nexus {ordinal} Trunk }}\"\n---\nContested bytes.\n"
            ),
        );
    }
    commit(&fixture.field);

    let diagnostics = fixture.scratch.path().join("diagnostics");
    let mut command = Watch::command(fixture.request(Path::new("git"), &fixture.mind, PACKET));
    command.stderr(fs::File::create(&diagnostics).unwrap());
    let watch = Watch::start_command(command);
    let revision = commit(&fixture.mind);
    let event = watch.candidate();
    assert_eq!(event.projection_cohort.mind_revision.0.0, revision);
    drop(watch);

    let candidate = PathBuf::from(event.candidate_directory.0);
    assert!(
        fs::read_to_string(candidate.join(SKILL))
            .unwrap()
            .contains("TRUNK_COMMITTED")
    );
    assert!(candidate.join(PACKET).is_file());
    assert!(
        !candidate
            .join(".agents/skills/knowledge:contested:0")
            .exists()
    );
    assert!(
        !fs::read_to_string(candidate.join("modules"))
            .unwrap()
            .contains("contested")
    );
    let diagnostic = fs::read_to_string(diagnostics).unwrap();
    assert!(
        diagnostic.contains("knowledge:contested:0") && diagnostic.contains("ConflictingEditions"),
        "{diagnostic}"
    );
}

#[test]
fn the_watcher_reads_committed_bytes_and_reports_missing_roles() {
    let fixture = Fixture::new();
    let [psyche, mind, field] = [&fixture.psyche, &fixture.mind, &fixture.field];
    let psyche_first = git(psyche, &["rev-parse", "HEAD"]);
    // Arm one ref initially present only in packed-refs.
    git(field, &["pack-refs", "--all"]);
    let field_first = git(field, &["rev-parse", "HEAD"]);
    // The selected branch lives in the common Git directory, not this worktree.
    let linked = fixture.scratch.path().join("linked-mind");
    git(
        mind,
        &["worktree", "add", "--detach", linked.to_str().unwrap()],
    );
    let watch = Watch::start(fixture.request(Path::new("git"), &linked, PACKET));
    watch.quiet();
    assert!(candidates(&fixture.target).is_empty());

    // Neither a worktree edit nor an unrelated branch's new commit is the event.
    git(mind, &["checkout", "-b", "unselected"]);
    skill(mind, "NEW_COMMITTED_COHORT $Format:%H$");
    let mind_next = commit(mind);
    skill(mind, "DIRTY_NOT_IN_COHORT");
    watch.quiet();
    assert!(candidates(&fixture.target).is_empty());

    git(mind, &["update-ref", "refs/heads/main", &mind_next]);
    let event = watch.candidate();
    assert_eq!(event.role_packet_count.0, 1);
    let cohort = event.projection_cohort;
    assert_eq!(cohort.psyche_revision.0.0, psyche_first);
    assert_eq!(cohort.mind_revision.0.0, mind_next);
    assert_eq!(cohort.field_revision.0.0, field_first);
    git(mind, &["pack-refs", "--all"]);
    watch.quiet();
    let all = candidates(&fixture.target);
    let [candidate] = all.as_slice() else {
        panic!("{all:?}")
    };
    assert_eq!(candidate, Path::new(&event.candidate_directory.0));
    assert!(
        candidate
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with(&format!("{psyche_first}-{mind_next}-{field_first}"))
    );
    for file in [SKILL, PACKET] {
        let contents = fs::read_to_string(candidate.join(file)).unwrap();
        assert!(
            contents.contains("NEW_COMMITTED_COHORT $Format:%H$"),
            "{contents}"
        );
        assert!(!contents.contains("DIRTY_NOT_IN_COHORT"), "{contents}");
    }
    assert!(
        fs::read_to_string(candidate.join("modules"))
            .unwrap()
            .contains(&mind_next)
    );
    let provenance =
        fs::read_to_string(candidate.join("skills/generated-role-provenance.datom")).unwrap();
    assert!(provenance.contains(&mind_next) && provenance.contains(&psyche_first));

    // A missing role module refuses the candidate with the original Signal refusal.
    write(mind, "modules.datom", "[]");
    let without_briefing = commit(mind);
    git(mind, &["update-ref", "refs/heads/main", &without_briefing]);
    let refusal = watch.event();
    assert!(
        matches!(&refusal, WatchEvent::ReprojectionRefused(WatchRefusal::Role(
            signal_curriculum_nexus::Refusal::UnknownModule(module),
        )) if module.module_subject.0 == "briefing"),
        "{refusal:?}"
    );
    watch.quiet();
    assert_eq!(candidates(&fixture.target), all);

    write(mind, "modules.datom", DECLARATIONS);
    skill(mind, "RECOVERED_COHORT");
    let recovered = commit(mind);
    git(mind, &["update-ref", "refs/heads/main", &recovered]);
    watch.candidate();
    // The other two checkouts also trigger; Field's ref moves packed to loose.
    commit(field);
    watch.candidate();
    commit(psyche);
    watch.candidate();
    watch.quiet();
    assert_eq!(candidates(&fixture.target).len(), 4);
}

#[test]
fn a_skill_output_failure_cannot_publish_the_completed_role_output() {
    let fixture = Fixture::new();
    // A valid role destination leaves a file where the skill renderer
    // requires a directory. The failure is in the second writer, after roles.
    let watch = Watch::start(fixture.request(Path::new("git"), &fixture.mind, ".agents/skills"));
    commit(&fixture.mind);
    let refusal = watch.event();
    assert!(
        matches!(&refusal, WatchEvent::ReprojectionRefused(WatchRefusal::SkillOutput(diagnostic))
            if diagnostic.0.contains("ParentNotDirectory")),
        "{refusal:?}"
    );
    watch.quiet();
    assert!(candidates(&fixture.target).is_empty());
}

#[test]
fn a_failed_write_can_retry_the_same_cohort_on_a_later_native_notice() {
    let fixture = Fixture::new();
    let watch = fixture.watch();
    fs::remove_dir(&fixture.target).unwrap();
    fs::write(&fixture.target, "").unwrap();
    let revision = commit(&fixture.mind);
    assert!(matches!(
        watch.event(),
        WatchEvent::ReprojectionRefused(WatchRefusal::CandidateOutput(_))
    ));
    fs::remove_file(&fixture.target).unwrap();
    fs::create_dir(&fixture.target).unwrap();
    watch.quiet();
    assert!(candidates(&fixture.target).is_empty());
    git(&fixture.mind, &["pack-refs", "--all"]);
    assert_eq!(
        watch.candidate().projection_cohort.mind_revision.0.0,
        revision
    );
    watch.quiet();
    assert_eq!(candidates(&fixture.target).len(), 1);
}

#[test]
fn a_deleted_ref_and_a_replaced_checkout_are_reported_then_recover() {
    let fixture = Fixture::new();
    let watch = fixture.watch();
    git(&fixture.mind, &["checkout", "--detach"]);
    git(&fixture.mind, &["update-ref", "-d", "refs/heads/main"]);
    assert!(matches!(
        watch.event(),
        WatchEvent::ReprojectionRefused(WatchRefusal::SourceUnavailable(missing))
            if missing.local_branch_ref.0 == "refs/heads/main"
                && Path::new(&missing.checkout_root.0) == fixture.mind
    ));
    let moved = fixture.scratch.path().join("moved-field");
    fs::rename(&fixture.field, &moved).unwrap();
    assert!(matches!(
        watch.event(),
        WatchEvent::ReprojectionRefused(WatchRefusal::SourceUnavailable(missing))
            if Path::new(&missing.checkout_root.0) == fixture.field
    ));
    fs::rename(&moved, &fixture.field).unwrap();
    let next = commit(&fixture.mind);
    git(&fixture.mind, &["update-ref", "refs/heads/main", &next]);
    assert_eq!(watch.candidate().projection_cohort.mind_revision.0.0, next);
    let field = commit(&fixture.field);
    assert_eq!(
        watch.candidate().projection_cohort.field_revision.0.0,
        field
    );
}

#[test]
fn a_reftable_checkout_is_refused_before_the_watcher_announces_ready() {
    let fixture = Fixture::new();
    let reftable = fixture.scratch.path().join("reftable");
    fs::create_dir(&reftable).unwrap();
    git(&reftable, &["init", "--ref-format=reftable", "-b", "main"]);
    let result = Watch::command(fixture.request(Path::new("git"), &reftable, PACKET))
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("reftable has no file-ref watch"));
}

#[test]
fn two_refs_moving_during_a_projection_are_read_as_one_later_cohort() {
    let fixture = Fixture::new();
    let base = fixture.scratch.path();
    let ready = base.join("entered");
    let resume = base.join("resume");
    assert!(
        Command::new("mkfifo")
            .args([&ready, &resume])
            .status()
            .unwrap()
            .success()
    );
    let shell = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|path| path.join("sh"))
        .find(|path| path.is_file())
        .unwrap();
    write(
        base,
        "held-git",
        &format!(
            "#!{}\nif [ \"$4\" = ls-tree ] && mkdir '{p}/once' 2>/dev/null; then\n  echo entered > '{p}/entered'\n  read -r release < '{p}/resume'\nfi\nexec git \"$@\"\n",
            shell.display(),
            p = base.display(),
        ),
    );
    let command = base.join("held-git");
    fs::set_permissions(&command, fs::Permissions::from_mode(0o700)).unwrap();
    let watch = Watch::start(fixture.request(&command, &fixture.mind, PACKET));
    let old_psyche = git(&fixture.psyche, &["rev-parse", "HEAD"]);
    let old_field = git(&fixture.field, &["rev-parse", "HEAD"]);
    let mind = commit(&fixture.mind);
    let gate = Command::new("timeout")
        .args(["15", "cat", ready.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(gate.status.success(), "{gate:?}");
    assert!(candidates(&fixture.target).is_empty());
    let psyche = commit(&fixture.psyche);
    let field = commit(&fixture.field);
    fs::write(resume, "resume\n").unwrap();
    let pinned = watch.candidate().projection_cohort;
    assert_eq!(pinned.psyche_revision.0.0, old_psyche);
    assert_eq!(pinned.mind_revision.0.0, mind);
    assert_eq!(pinned.field_revision.0.0, old_field);
    let later = watch.candidate().projection_cohort;
    assert_eq!(later.psyche_revision.0.0, psyche);
    assert_eq!(later.mind_revision.0.0, mind);
    assert_eq!(later.field_revision.0.0, field);
    watch.quiet();
    assert_eq!(candidates(&fixture.target).len(), 2);
}
