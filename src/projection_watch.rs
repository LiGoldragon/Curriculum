//! Build isolated workspace candidates when a configured local belief ref moves.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    sync::mpsc,
};

use datom_codec::{Datomizable, Potential};
use notify::{Event, EventKind, INotifyWatcher, RecursiveMode, Watcher};
use protos::{Compactable, Protosizable};
use tempfile::TempDir;

use crate::{
    SkillRegistry,
    client::{BudgetedActualizing, DatomFaulting, PresentsOutput},
    model_table::ModelTable,
    projection::{self, project_roles},
    projection_types::{
        BeliefCheckout, CandidateDirectory, CandidateWritten, RolePacketCount, WatchEvent,
        WorkspaceWatchConfiguration,
    },
    registry::{KindConfiguration, offline, workspace::WorkspaceProjector},
    roles::{self, HeldRoles},
};

/// One configured local ref and the Git directory whose events announce it.
struct BeliefRef {
    git_directory: PathBuf,
    reference: String,
}

impl BeliefRef {
    fn open(checkout: BeliefCheckout, tools: &SnapshotTools) -> Result<Self, String> {
        let git_directory = fs::canonicalize(Path::new(&checkout.checkout_root.0).join(".git"))
            .map_err(|error| format!("checkout {}: {error}", checkout.checkout_root.0))?;
        let reference = checkout.local_branch_ref.0;
        if !reference.starts_with("refs/heads/")
            || !Command::new(&tools.git)
                .args(["check-ref-format", &reference])
                .status()
                .map_err(|error| format!("check ref {reference}: {error}"))?
                .success()
        {
            return Err(format!("not a local branch ref: {reference}"));
        }
        Ok(Self {
            git_directory,
            reference,
        })
    }

    fn watch(&self, watcher: &mut impl Watcher) -> notify::Result<()> {
        watcher.watch(&self.git_directory, RecursiveMode::NonRecursive)?;
        watcher.watch(&self.git_directory.join("refs"), RecursiveMode::Recursive)
    }

    fn paths(&self) -> [PathBuf; 2] {
        [
            self.git_directory.join(&self.reference),
            self.git_directory.join("packed-refs"),
        ]
    }
}

/// Resolve commits and export only those objects, not the checkout's working tree.
struct SnapshotTools {
    git: PathBuf,
    tar: PathBuf,
}

impl SnapshotTools {
    fn git(&self, source: &BeliefRef) -> Command {
        let mut command = Command::new(&self.git);
        command.arg("--git-dir").arg(&source.git_directory);
        command
    }

    fn revision(&self, source: &BeliefRef) -> Result<String, String> {
        let reference = format!("{}^{{commit}}", source.reference);
        let output = self
            .git(source)
            .args(["rev-parse", "--verify", &reference])
            .output()
            .map_err(|error| format!("read {}: {error}", source.reference))?;
        if !output.status.success() {
            return Err(format!(
                "read {} in {}: {}",
                source.reference,
                source.git_directory.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        String::from_utf8(output.stdout)
            .map(|revision| revision.trim().to_owned())
            .map_err(|error| format!("read {}: {error}", source.reference))
    }

    fn export(&self, source: &BeliefRef, revision: &str, root: &Path) -> Result<(), String> {
        let archive = tempfile::tempfile().map_err(|error| error.to_string())?;
        let writer = archive.try_clone().map_err(|error| error.to_string())?;
        let status = self
            .git(source)
            .args(["archive", "--format=tar", revision])
            .stdout(Stdio::from(writer))
            .status()
            .map_err(|error| format!("archive {revision}: {error}"))?;
        if !status.success() {
            return Err(format!("archive {revision}: {status}"));
        }
        let mut archive = archive;
        std::io::Seek::rewind(&mut archive).map_err(|error| error.to_string())?;
        let status = Command::new(&self.tar)
            .args(["-xf", "-", "-C"])
            .arg(root)
            .stdin(Stdio::from(archive))
            .status()
            .map_err(|error| format!("extract {revision}: {error}"))?;
        if !status.success() {
            return Err(format!("extract {revision}: {status}"));
        }
        Ok(())
    }
}

struct WorkspaceWatch {
    tools: SnapshotTools,
    sources: [BeliefRef; 3],
    kinds: KindConfiguration,
    front_matter: Vec<meta_signal_curriculum_nexus::FrontMatterRule>,
    roles: HeldRoles,
    projections: Vec<crate::projection_types::RoleProjection>,
    candidate_parent: PathBuf,
}

impl WorkspaceWatch {
    fn open(configuration: WorkspaceWatchConfiguration) -> Result<Self, String> {
        let tools = SnapshotTools {
            git: configuration.git_executable.0.into(),
            tar: configuration.tar_executable.0.into(),
        };
        let [psyche, mind, field] = configuration
            .belief_checkout_vector
            .try_into()
            .map_err(|_| "expected the psyche, mind and field checkouts in that order")?;
        let sources = [
            BeliefRef::open(psyche, &tools)?,
            BeliefRef::open(mind, &tools)?,
            BeliefRef::open(field, &tools)?,
        ];
        let loaded =
            |file: &str| fs::read_to_string(file).map_err(|error| format!("{file}: {error}"));
        let kinds = offline::kind_configuration(
            &loaded(&configuration.kinds_file.0)?,
            &loaded(&configuration.legacy_harness_visibility_file.0)?,
        )?;
        let roles = HeldRoles::loaded(Some(Path::new(&configuration.roles_file.0)));
        roles.declared().map_err(|error| error.datom_text())?;
        Ok(Self {
            tools,
            sources,
            kinds,
            roles,
            front_matter: offline::read_front_matter(&loaded(&configuration.front_matter_file.0)?)?,
            projections: configuration.role_projection_vector,
            candidate_parent: fs::canonicalize(&configuration.candidate_parent.0).map_err(
                |error| {
                    format!(
                        "candidate parent {}: {error}",
                        configuration.candidate_parent.0
                    )
                },
            )?,
        })
    }

    fn cohort(&self) -> Result<[String; 3], String> {
        let [psyche, mind, field] = &self.sources;
        Ok([
            self.tools.revision(psyche)?,
            self.tools.revision(mind)?,
            self.tools.revision(field)?,
        ])
    }

    fn project(&self, revisions: &[String; 3]) -> Result<CandidateWritten, String> {
        let snapshots: [TempDir; 3] = [snapshot()?, snapshot()?, snapshot()?];
        for ((source, revision), tree) in self.sources.iter().zip(revisions).zip(&snapshots) {
            self.tools.export(source, revision, tree.path())?;
        }
        let roots = snapshots
            .each_ref()
            .map(|directory| directory.path().to_owned());
        let registry = SkillRegistry::from_context_repositories(&roots, revisions, &self.kinds)
            .map_err(|error| error.datom_text())?
            .with_front_matter(self.front_matter.clone());
        for finding in registry.reports() {
            eprintln!("{finding}");
        }
        let models = ModelTable::read(&registry, &self.roles);
        let roles = self.roles.declared().map_err(|error| error.datom_text())?;
        let candidate = tempfile::tempdir_in(&self.candidate_parent).map_err(|error| {
            format!(
                "candidate parent {}: {error}",
                self.candidate_parent.display()
            )
        })?;
        let packet_count = project_roles(candidate.path(), &self.projections, |selection| {
            roles::compose(&registry, roles, &models, selection)
                .map_err(projection::Error::RoleRejected)
        })
        .map_err(|error| error.to_string())?;
        WorkspaceProjector::new(candidate.path())
            .project(&registry)
            .map_err(|error| format!("skill projection: {error:?}"))?;
        Ok(CandidateWritten {
            candidate_directory: CandidateDirectory(
                candidate.keep().to_string_lossy().into_owned(),
            ),
            role_packet_count: RolePacketCount(packet_count),
        })
    }

    fn serve(&self, output: &mut impl Write) -> Result<(), String> {
        let paths: Vec<_> = self.sources.iter().flat_map(BeliefRef::paths).collect();
        let (sender, events) = mpsc::channel();
        let mut watcher = INotifyWatcher::new(
            move |event: notify::Result<Event>| {
                if event
                    .as_ref()
                    .map_or(true, |event| revision_event(event, &paths))
                {
                    let _ = sender.send(event);
                }
            },
            notify::Config::default(),
        )
        .map_err(|error| error.to_string())?;
        for source in &self.sources {
            source
                .watch(&mut watcher)
                .map_err(|error| error.to_string())?;
        }

        // Setting the initial baseline is not itself a source change.
        let mut previous = self.cohort()?;
        report(output, WatchEvent::Watching)?;
        for event in events {
            if let Err(error) = event {
                report(output, WatchEvent::ReprojectionRefused(error.to_string()))?;
            }
            match self.cohort() {
                Ok(next) if next != previous => {
                    // One attempt per observed cohort even if Git reports several
                    // filesystem events for the same ref update.
                    previous = next;
                    let event = match self.project(&previous) {
                        Ok(candidate) => WatchEvent::Projected(candidate),
                        Err(error) => WatchEvent::ReprojectionRefused(error),
                    };
                    report(output, event)?;
                }
                Ok(_) => {}
                Err(error) => report(output, WatchEvent::ReprojectionRefused(error))?,
            }
        }
        Err("belief ref watcher stopped".into())
    }
}

fn snapshot() -> Result<TempDir, String> {
    tempfile::tempdir().map_err(|error| error.to_string())
}

fn revision_event(event: &Event, paths: &[PathBuf]) -> bool {
    event.need_rescan()
        || (matches!(
            event.kind,
            EventKind::Any | EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
        ) && event.paths.iter().any(|changed| paths.contains(changed)))
}

fn report(output: &mut impl Write, event: WatchEvent) -> Result<(), String> {
    let event = match event {
        WatchEvent::ReprojectionRefused(reason) => {
            WatchEvent::ReprojectionRefused(reason.replace(['\n', '\r'], " "))
        }
        event => event,
    };
    writeln!(output, "{}", event.datomize(vec![]).protosize().compact())
        .and_then(|()| output.flush())
        .map_err(|error| error.to_string())
}

/// Run the watcher until stopped by its supervisor.
pub fn run(arguments: impl IntoIterator<Item = String>, output: &mut impl Write) -> ExitCode {
    let arguments: Vec<_> = arguments.into_iter().collect();
    let result = match arguments.as_slice() {
        [argument] => Potential::<WorkspaceWatchConfiguration>::from(argument.as_str())
            .actualize_with_limit(i64::try_from(argument.len()).unwrap_or(i64::MAX))
            .map_err(|error| error.datom_fault().to_string())
            .and_then(WorkspaceWatch::open)
            .and_then(|watch| watch.serve(output)),
        _ => Err("expected one WorkspaceWatchConfiguration datom".into()),
    };
    if let Err(error) = result {
        let _ = report(output, WatchEvent::ReprojectionRefused(error));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
