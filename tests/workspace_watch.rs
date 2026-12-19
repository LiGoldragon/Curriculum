//! Real local refs drive the executable; neither generated output reads the worktree.
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread::{self, JoinHandle},
    time::Duration,
};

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
    fn start(request: String) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_curriculum-watch"))
            .arg(request)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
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
        assert_eq!(watch.event(), "Watching");
        watch
    }

    fn event(&self) -> String {
        self.events.recv_timeout(Duration::from_secs(15)).unwrap()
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

#[test]
fn the_watcher_projects_one_candidate_per_observed_cohort_and_reports_missing_roles() {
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
    write(&mind, "modules.datom", DECLARATIONS);
    skill(&mind, "BASELINE_COMMITTED");
    let psyche_first = commit(&psyche);
    commit(&mind);
    commit(&field);
    // Arm one ref initially present only in packed-refs.
    git(&field, &["pack-refs", "--all"]);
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
    ] {
        write(base, file, text);
    }
    let target = base.join("candidates");
    fs::create_dir(&target).unwrap();
    let watch = Watch::start(format!(
        "{{ git tar [ {{ «{p}/psyche» refs/heads/main }} {{ «{p}/mind» refs/heads/main }} {{ «{p}/field» refs/heads/main }} ] «{p}/kinds» «{p}/visibility» «{p}/front-matter» «{p}/roles.datom» «{p}/candidates» [ {{ {{ witness CodexAgent }} {PACKET} }} ] }}",
        p = base.display(),
    ));
    watch.quiet();
    assert!(candidates(&target).is_empty());

    // Neither a worktree edit nor an unrelated branch's new commit is the event.
    git(&mind, &["checkout", "-b", "unselected"]);
    skill(&mind, "NEW_COMMITTED_COHORT");
    let mind_next = commit(&mind);
    skill(&mind, "DIRTY_NOT_IN_COHORT");
    watch.quiet();
    assert!(candidates(&target).is_empty());

    git(&mind, &["update-ref", "refs/heads/main", &mind_next]);
    let event = watch.event();
    assert!(event.starts_with("Projected."), "{event}");
    assert!(event.ends_with(" 1 }"), "{event}");
    git(&mind, &["pack-refs", "--all"]);
    watch.quiet();
    let all = candidates(&target);
    let [candidate] = all.as_slice() else {
        panic!("{all:?}")
    };
    for file in [SKILL, PACKET] {
        let contents = fs::read_to_string(candidate.join(file)).unwrap();
        assert!(contents.contains("NEW_COMMITTED_COHORT"), "{contents}");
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

    // A missing role module refuses its candidate rather than exposing half of one.
    write(&mind, "modules.datom", "[]");
    let without_briefing = commit(&mind);
    git(&mind, &["update-ref", "refs/heads/main", &without_briefing]);
    let refusal = watch.event();
    assert!(
        refusal.starts_with("ReprojectionRefused.")
            && refusal.contains("UnknownModule")
            && refusal.contains("briefing"),
        "{refusal}"
    );
    watch.quiet();
    assert_eq!(candidates(&target), all);

    write(&mind, "modules.datom", DECLARATIONS);
    skill(&mind, "RECOVERED_COHORT");
    let recovered = commit(&mind);
    git(&mind, &["update-ref", "refs/heads/main", &recovered]);
    assert!(watch.event().starts_with("Projected."));
    // The other two checkouts also trigger; Field's ref moves packed to loose.
    commit(&field);
    assert!(watch.event().starts_with("Projected."));
    commit(&psyche);
    assert!(watch.event().starts_with("Projected."));
    watch.quiet();
    assert_eq!(candidates(&target).len(), 4);
}
