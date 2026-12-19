//! Build isolated workspace candidates when a configured local belief ref moves.
mod events;
mod git;

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::mpsc,
};

use datom_codec::{Datomizable, Potential};
use protos::{Compactable, Protosizable};
use signal_curriculum_nexus::{Diagnostic, Refusal, SourceRevision};
use tempfile::TempDir;

use self::{
    events::{Wake, WatchPaths, notification},
    git::{BeliefRef, Git, RefFiles},
};
use crate::{
    SkillRegistry,
    client::{BudgetedActualizing, DatomFaulting, PresentsOutput},
    model_table::ModelTable,
    projection::{self, project_roles},
    projection_types::{
        CandidateDirectory, CandidateWritten, ContextCheckout, FieldRevision, MindRevision,
        ProjectionCohort, PsycheRevision, RolePacketCount, SkillTemplate_Data, SourceLine,
        WatchEvent, WatchRefusal, WorkspaceWatchConfiguration,
    },
    registry::{
        RegistryConfiguration, offline,
        workspace::{WorkspaceFailure, WorkspaceProjector},
    },
    roles::{self, HeldRoles},
};

struct WorkspaceWatch {
    git: Git,
    sources: [BeliefRef; 3],
    registry_configuration: RegistryConfiguration,
    roles: HeldRoles,
    projections: Vec<crate::projection_types::RoleProjection>,
    candidate_parent: PathBuf,
}

impl WorkspaceWatch {
    fn open(configuration: WorkspaceWatchConfiguration) -> Result<Self, String> {
        let git = Git(configuration.git_executable);
        let context = configuration.context_checkouts;
        let (mut psyche, mut mind, mut field) = (None, None, None);
        for checkout in [
            context.first_context_checkout,
            context.second_context_checkout,
            context.third_context_checkout,
        ] {
            let (slot, checkout) = match checkout {
                ContextCheckout::Psyche(checkout) => (&mut psyche, checkout),
                ContextCheckout::Mind(checkout) => (&mut mind, checkout),
                ContextCheckout::Field(checkout) => (&mut field, checkout),
            };
            if slot.replace(checkout).is_some() {
                return Err("one context occurs more than once in the configured checkouts".into());
            }
        }
        let (Some(psyche), Some(mind), Some(field)) = (psyche, mind, field) else {
            return Err("expected one checkout each for Psyche, Mind and Field".into());
        };
        // The watcher configuration names these sources. The registry's
        // closed three-source entry point receives them in its existing order.
        let sources = [
            BeliefRef::open(psyche, &git)?,
            BeliefRef::open(mind, &git)?,
            BeliefRef::open(field, &git)?,
        ];
        let loaded =
            |file: &str| fs::read_to_string(file).map_err(|error| format!("{file}: {error}"));
        let registry_configuration = offline::registry_configuration(
            &loaded(&configuration.kinds_file.0)?,
            &loaded(&configuration.legacy_harness_visibility_file.0)?,
            &loaded(&configuration.front_matter_file.0)?,
            &loaded(&configuration.edition_main_branch_file.0)?,
        )?;
        let roles = HeldRoles::loaded(Some(Path::new(&configuration.roles_file.0)));
        roles.declared().map_err(|error| error.datom_text())?;
        Ok(Self {
            git,
            sources,
            registry_configuration,
            roles,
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

    fn locate(&self, source: &BeliefRef) -> Result<RefFiles, WatchRefusal> {
        self.git
            .ref_files(source)
            .map_err(|error| WatchRefusal::SourceUnavailable(source.failure(error)))
    }

    fn cohort(&self) -> Result<ProjectionCohort, WatchRefusal> {
        let [psyche, mind, field] = &self.sources;
        let read = |source: &BeliefRef| {
            self.git
                .revision(source)
                .map_err(|error| WatchRefusal::SourceUnavailable(source.failure(error)))
        };
        Ok(ProjectionCohort {
            psyche_revision: PsycheRevision(read(psyche)?),
            mind_revision: MindRevision(read(mind)?),
            field_revision: FieldRevision(read(field)?),
        })
    }

    fn project(&self, cohort: &ProjectionCohort) -> Result<CandidateWritten, WatchRefusal> {
        let snapshots: [TempDir; 3] = [
            TempDir::new().map_err(candidate_problem)?,
            TempDir::new().map_err(candidate_problem)?,
            TempDir::new().map_err(candidate_problem)?,
        ];
        let revisions = cohort.revisions();
        for ((source, revision), tree) in self.sources.iter().zip(revisions).zip(&snapshots) {
            self.git
                .materialize(source, revision, tree.path())
                .map_err(|error| WatchRefusal::SnapshotFailed(source.failure(error)))?;
        }
        let roots = snapshots
            .each_ref()
            .map(|directory| directory.path().to_owned());
        let revisions = revisions.map(|revision| revision.0.clone());
        let registry = SkillRegistry::from_context_repositories(
            &roots,
            &revisions,
            &self.registry_configuration,
        )
        .map_err(WatchRefusal::Registry)?;
        for finding in registry.reports() {
            eprintln!("{finding}");
        }
        let models = ModelTable::read(&registry, &self.roles);
        let roles = self
            .roles
            .declared()
            .map_err(|failure| WatchRefusal::Role(Refusal::RegistryUnavailable(failure)))?;
        let staging = TempDir::new_in(&self.candidate_parent).map_err(candidate_problem)?;
        let packet_count = project_roles(staging.path(), &self.projections, |selection| {
            roles::compose(&registry, roles, &models, selection)
                .map_err(projection::Error::RoleRejected)
        })
        .map_err(|error| match error {
            projection::Error::RoleRejected(refusal) => WatchRefusal::Role(refusal),
            error => WatchRefusal::RoleOutput(diagnostic(error)),
        })?;
        WorkspaceProjector::new(staging.path())
            .project(&registry)
            .map_err(skill_problem)?;

        // Staging lives on the candidate filesystem. Only the completed
        // directory gets a cohort name; the temporary suffix distinguishes
        // two visits to one cohort when a ref moves away and back.
        let mut name = revisions.join("-");
        name.push_str(
            &staging
                .path()
                .file_name()
                .expect("candidate staging directory has a name")
                .to_string_lossy(),
        );
        let complete = self.candidate_parent.join(name);
        fs::rename(staging.path(), &complete).map_err(candidate_problem)?;
        let _moved = staging.keep();
        Ok(CandidateWritten {
            candidate_directory: CandidateDirectory(complete.to_string_lossy().into_owned()),
            projection_cohort: cohort.clone(),
            role_packet_count: RolePacketCount(packet_count),
        })
    }

    fn serve(&self, output: &mut impl Write) -> Result<(), String> {
        let [psyche, mind, field] = &self.sources;
        let mut locations = [
            self.locate(psyche)
                .map_err(|problem| problem.datom_text())?,
            self.locate(mind).map_err(|problem| problem.datom_text())?,
            self.locate(field).map_err(|problem| problem.datom_text())?,
        ];
        let (sender, notifications) = mpsc::channel();
        let mut paths = WatchPaths::for_checkouts(&self.sources, &locations);
        let (mut watcher, failures) = paths
            .attach(sender.clone())
            .map_err(|error| error.to_string())?;
        if let Some(error) = failures.into_iter().next() {
            return Err(error.to_string());
        }

        // The baseline is read after the watches are installed. Opening a
        // watcher is not itself an event that produces a candidate.
        let mut handled = Some(self.cohort().map_err(|problem| problem.datom_text())?);
        let mut layout_ready = true;
        let mut last_unavailable = None;
        report(output, WatchEvent::Watching)?;
        while let Ok(first) = notifications.recv() {
            let wake = paths.wake(
                std::iter::once(first).chain(notifications.try_iter()),
                |problem| report(output, WatchEvent::ReprojectionRefused(problem)),
            )?;
            if wake == Wake::None {
                continue;
            }
            if wake == Wake::Layout || !layout_ready {
                layout_ready = true;
                for (source, location) in self.sources.iter().zip(&mut locations) {
                    match self.locate(source) {
                        Ok(current) => *location = current,
                        Err(problem) => {
                            layout_ready = false;
                            report(output, WatchEvent::ReprojectionRefused(problem))?;
                        }
                    }
                }
                let refreshed = WatchPaths::for_checkouts(&self.sources, &locations);
                match refreshed.attach(sender.clone()) {
                    Ok((new_watcher, failures)) => {
                        drop(std::mem::replace(&mut watcher, new_watcher));
                        paths = refreshed;
                        for error in failures {
                            report(output, WatchEvent::ReprojectionRefused(notification(error)))?;
                        }
                    }
                    Err(error) => {
                        report(output, WatchEvent::ReprojectionRefused(notification(error)))?;
                    }
                }
            }
            if !layout_ready {
                continue;
            }

            let next = match self.cohort() {
                Ok(next) => {
                    last_unavailable = None;
                    next
                }
                Err(problem) => {
                    if last_unavailable.as_ref() != Some(&problem) {
                        last_unavailable = Some(problem.clone());
                        report(output, WatchEvent::ReprojectionRefused(problem))?;
                    }
                    continue;
                }
            };
            if handled.as_ref() == Some(&next) {
                continue;
            }
            match self.project(&next) {
                Ok(candidate) => {
                    handled = Some(next);
                    report(output, WatchEvent::Projected(candidate))?;
                }
                Err(problem) => {
                    // A source or role refusal belongs to those committed
                    // inputs. A failed write/read has not settled the cohort:
                    // a later native notice can retry it, but nothing polls.
                    handled = belongs_to_inputs(&problem).then_some(next);
                    report(output, WatchEvent::ReprojectionRefused(problem))?;
                }
            }
        }
        Err("belief ref watcher stopped".into())
    }
}

impl ProjectionCohort {
    fn revisions(&self) -> [&SourceRevision; 3] {
        [
            &self.psyche_revision.0,
            &self.mind_revision.0,
            &self.field_revision.0,
        ]
    }
}

fn diagnostic(problem: impl std::fmt::Display) -> Diagnostic {
    Diagnostic(problem.to_string().replace(['\n', '\r'], " "))
}

fn candidate_problem(error: std::io::Error) -> WatchRefusal {
    WatchRefusal::CandidateOutput(diagnostic(error))
}

fn skill_problem(problem: WorkspaceFailure) -> WatchRefusal {
    match problem {
        WorkspaceFailure::Held(failure) => WatchRefusal::SkillIntegrity(failure),
        WorkspaceFailure::Template { path, line, fault } => {
            WatchRefusal::SkillTemplate(SkillTemplate_Data {
                source_path: path,
                source_line: SourceLine(i64::try_from(line).unwrap_or(i64::MAX)),
                template_fault: fault,
            })
        }
        other => WatchRefusal::SkillOutput(diagnostic(format!("{other:?}"))),
    }
}

fn belongs_to_inputs(problem: &WatchRefusal) -> bool {
    matches!(
        problem,
        WatchRefusal::Registry(_)
            | WatchRefusal::Role(_)
            | WatchRefusal::SkillIntegrity(_)
            | WatchRefusal::SkillTemplate(_)
    )
}

fn report(output: &mut impl Write, event: WatchEvent) -> Result<(), String> {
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
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
