//! Build isolated workspace candidates when a configured local belief ref moves.
mod candidate;
mod contexts;
mod events;
mod git;

use std::{
    convert::Infallible,
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
    sync::mpsc,
};

use datom_codec::{Datomizable, Potential};
use protos::{Compactable, Protosizable};
use signal_curriculum_nexus::{
    Diagnostic, IntegrityFailure, ModuleFault, Refusal, RegistryFailure, SourceFailure,
    SourceFault, SourcePath,
};
use tempfile::TempDir;

use self::{
    candidate::CandidateDirectories,
    contexts::Contexts,
    events::{Wake, WatchPaths, notification},
    git::{BeliefRef, Git, RefFiles},
};
use crate::{
    SkillRegistry,
    client::{BudgetedActualizing, DatomFaulting, PresentsOutput},
    model_table::ModelTable,
    projection::{OutputError, ProjectionProblem, project_roles, role_destinations},
    projection_types::{
        CandidateDirectory, CandidateWritten, FieldRevision, FileProblem, MindRevision,
        ProjectionCohort, PsycheRevision, RoleOutputFault, RoleOutputPath, RolePacketCount,
        SkillOutputFault, SkillTemplate_Data, SourceLine, WatchEvent, WatchRefusal,
        WorkspaceWatchConfiguration,
    },
    registry::{
        KindConfiguration, offline,
        workspace::{WorkspaceFailure, WorkspaceProjector},
    },
    roles::{self, HeldRoles},
};

struct WorkspaceWatch {
    git: Git,
    sources: Contexts<BeliefRef>,
    kinds: KindConfiguration,
    front_matter: Vec<meta_signal_curriculum_nexus::FrontMatterRule>,
    roles: HeldRoles,
    projections: Vec<crate::projection_types::RoleProjection>,
    candidates: CandidateDirectories,
}

struct CheckoutLayout {
    files: RefFiles,
    failure: Option<WatchRefusal>,
}

impl WorkspaceWatch {
    fn open(configuration: WorkspaceWatchConfiguration) -> Result<Self, String> {
        let git = Git(configuration.git_executable);
        let projections = configuration.role_projection_vector;
        for path in role_destinations(&[], &projections)
            .map_err(|error| role_problem(error).datom_text())?
        {
            if WorkspaceProjector::reserves_file(&path) {
                return Err(role_problem(OutputError::Path(path)).datom_text());
            }
        }
        let candidates = CandidateDirectories::open(
            &configuration.staging_directory.0,
            &configuration.candidate_parent.0,
        )
        .map_err(|error| format!("candidate directories: {error}"))?;
        let sources = Contexts::from(configuration.context_checkouts)
            .try_map(|checkout| BeliefRef::open(checkout, &git))?;
        let loaded =
            |file: &str| fs::read_to_string(file).map_err(|error| format!("{file}: {error}"));
        let kinds = offline::kind_configuration(
            &loaded(&configuration.kinds_file.0)?,
            &loaded(&configuration.legacy_harness_visibility_file.0)?,
        )?;
        let roles = HeldRoles::loaded(Some(Path::new(&configuration.roles_file.0)));
        roles.declared().map_err(|error| error.datom_text())?;
        Ok(Self {
            git,
            sources,
            kinds,
            roles,
            front_matter: offline::read_front_matter(&loaded(&configuration.front_matter_file.0)?)?,
            projections,
            candidates,
        })
    }

    fn locate(&self, source: &BeliefRef) -> Result<RefFiles, WatchRefusal> {
        self.git
            .ref_files(source)
            .map_err(|error| WatchRefusal::SourceUnavailable(source.failure(error)))
    }

    fn cohort(&self) -> Result<ProjectionCohort, WatchRefusal> {
        let revisions = self.sources.each_ref().try_map(|source| {
            self.git
                .revision(source)
                .map_err(|error| WatchRefusal::SourceUnavailable(source.failure(error)))
        })?;
        Ok(ProjectionCohort {
            psyche_revision: PsycheRevision(revisions.psyche),
            mind_revision: MindRevision(revisions.mind),
            field_revision: FieldRevision(revisions.field),
        })
    }

    fn project(&self, cohort: &ProjectionCohort) -> Result<CandidateWritten, WatchRefusal> {
        let revisions = Contexts::from(cohort);
        let snapshots = self
            .sources
            .each_ref()
            .zip(revisions.each_ref())
            .try_map(|(source, revision)| {
                let temporary = std::env::temp_dir();
                let tree = TempDir::new_in(&temporary).map_err(candidate_problem(&temporary))?;
                self.git
                    .materialize(source, revision, tree.path())
                    .map_err(|error| WatchRefusal::SnapshotFailed(source.failure(error)))?;
                Ok::<_, WatchRefusal>(tree)
            })?
            .ordered();
        let roots = snapshots
            .each_ref()
            .map(|directory| directory.path().to_owned());
        let revisions = revisions.ordered().map(|revision| revision.0.clone());
        let registry = SkillRegistry::from_context_repositories(&roots, &revisions, &self.kinds)
            .map_err(WatchRefusal::Registry)?
            .with_front_matter(self.front_matter.clone());
        for finding in registry.reports() {
            eprintln!("{finding}");
        }
        let models = ModelTable::read(&registry, &self.roles);
        let roles = self
            .roles
            .declared()
            .map_err(|failure| WatchRefusal::Role(Refusal::RegistryFailure(failure)))?;
        let staging = self.candidates.stage()?;
        let packet_count = project_roles(staging.path(), &self.projections, |selection| {
            Ok::<_, Infallible>(roles::compose(&registry, roles, &models, selection))
        })
        .map_err(|error| match error {
            ProjectionProblem::Role(refusal) => WatchRefusal::Role(refusal),
            ProjectionProblem::Output(error) => role_problem(error),
            ProjectionProblem::Call(impossible) => match impossible {},
        })?;
        WorkspaceProjector::new(staging.path())
            .project(&registry)
            .map_err(skill_problem)?;

        let complete = self.candidates.publish(staging, &revisions.join("-"))?;
        Ok(CandidateWritten {
            candidate_directory: CandidateDirectory(complete.to_string_lossy().into_owned()),
            projection_cohort: cohort.clone(),
            role_packet_count: RolePacketCount(packet_count),
        })
    }

    fn serve(&self, output: &mut impl Write) -> Result<(), String> {
        for leftover in self
            .candidates
            .leftovers()
            .map_err(|problem| problem.datom_text())?
        {
            report(output, WatchEvent::StagingLeftover(leftover))?;
        }
        let sources = self.sources.each_ref().ordered();
        let mut locations = self
            .sources
            .each_ref()
            .try_map(|source| {
                let files = self
                    .locate(source)
                    .map_err(|problem| problem.datom_text())?;
                Ok::<_, String>(CheckoutLayout {
                    files,
                    failure: None,
                })
            })?
            .ordered();
        let (sender, notifications) = mpsc::channel();
        let mut paths = WatchPaths::for_checkouts(
            &sources,
            locations.each_ref().map(|location| &location.files),
        );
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
                |problem| report(output, WatchEvent::WatchRefusal(problem)),
            )?;
            if wake == Wake::None {
                continue;
            }
            if wake == Wake::Layout || !layout_ready {
                layout_ready = true;
                for (source, location) in sources.iter().zip(&mut locations) {
                    match self.locate(source) {
                        Ok(files) => {
                            *location = CheckoutLayout {
                                files,
                                failure: None,
                            }
                        }
                        Err(problem) => {
                            layout_ready = false;
                            if location.failure.as_ref() != Some(&problem) {
                                report(output, WatchEvent::WatchRefusal(problem.clone()))?;
                                location.failure = Some(problem);
                            }
                        }
                    }
                }
                let refreshed = WatchPaths::for_checkouts(
                    &sources,
                    locations.each_ref().map(|location| &location.files),
                );
                match refreshed.attach(sender.clone()) {
                    Ok((new_watcher, failures)) => {
                        layout_ready &= failures.is_empty();
                        drop(std::mem::replace(&mut watcher, new_watcher));
                        paths = refreshed;
                        for error in failures {
                            report(output, WatchEvent::WatchRefusal(notification(error)))?;
                        }
                    }
                    Err(error) => {
                        layout_ready = false;
                        report(output, WatchEvent::WatchRefusal(notification(error)))?;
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
                        report(output, WatchEvent::WatchRefusal(problem))?;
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
                    report(output, WatchEvent::CandidateWritten(candidate))?;
                }
                Err(problem) => {
                    // A source or role refusal belongs to those committed
                    // inputs. A failed write/read has not settled the cohort:
                    // a later native notice can retry it, but nothing polls.
                    handled = problem.settles_cohort().then_some(next);
                    report(output, WatchEvent::WatchRefusal(problem))?;
                }
            }
        }
        Err("belief ref watcher stopped".into())
    }
}

fn diagnostic(problem: impl std::fmt::Display) -> Diagnostic {
    Diagnostic(problem.to_string().replace(['\n', '\r'], " "))
}

fn source_path(path: &Path) -> SourcePath {
    SourcePath(path.to_string_lossy().into_owned())
}

fn file_problem(path: &Path, error: io::Error) -> FileProblem {
    FileProblem {
        source_path: source_path(path),
        diagnostic: diagnostic(error),
    }
}

fn candidate_problem(path: &Path) -> impl Fn(io::Error) -> WatchRefusal + '_ {
    |error| WatchRefusal::CandidateOutput(file_problem(path, error))
}

fn role_problem(problem: OutputError) -> WatchRefusal {
    let role_path = |path: &Path| RoleOutputPath(path.to_string_lossy().into_owned());
    WatchRefusal::RoleOutputFault(match problem {
        OutputError::Path(path) => RoleOutputFault::Path(role_path(&path)),
        OutputError::Duplicate(path) => RoleOutputFault::Duplicate(role_path(&path)),
        OutputError::Read(path, error) => RoleOutputFault::Read(file_problem(&path, error)),
        OutputError::Write(path, error) => RoleOutputFault::Write(file_problem(&path, error)),
        OutputError::Different(path) => RoleOutputFault::Different(source_path(&path)),
        OutputError::Identity(path) => RoleOutputFault::Identity(path),
        OutputError::Inventory(error) => RoleOutputFault::Inventory(diagnostic(error)),
    })
}

fn skill_problem(problem: WorkspaceFailure) -> WatchRefusal {
    match problem {
        WorkspaceFailure::Held(failure) => WatchRefusal::IntegrityFailure(failure),
        WorkspaceFailure::Template { path, line, fault } => {
            WatchRefusal::SkillTemplate(SkillTemplate_Data {
                source_path: path,
                source_line: SourceLine(i64::try_from(line).unwrap_or(i64::MAX)),
                template_fault: fault,
            })
        }
        WorkspaceFailure::Unwritable(path, diagnostic) => {
            WatchRefusal::SkillOutputFault(SkillOutputFault::Unwritable(FileProblem {
                source_path: path,
                diagnostic,
            }))
        }
        WorkspaceFailure::EscapesRoot(path) => {
            WatchRefusal::SkillOutputFault(SkillOutputFault::EscapesRoot(path))
        }
        WorkspaceFailure::CrossesSymlink(path) => {
            WatchRefusal::SkillOutputFault(SkillOutputFault::CrossesSymlink(path))
        }
        WorkspaceFailure::ParentNotDirectory(path) => {
            WatchRefusal::SkillOutputFault(SkillOutputFault::ParentNotDirectory(path))
        }
        WorkspaceFailure::NoAtomicName(path) => {
            WatchRefusal::SkillOutputFault(SkillOutputFault::NoAtomicName(path))
        }
    }
}

trait SettlesCohort {
    fn settles_cohort(&self) -> bool;
}

impl SettlesCohort for WatchRefusal {
    fn settles_cohort(&self) -> bool {
        match self {
            WatchRefusal::Registry(failure) => failure.settles_cohort(),
            WatchRefusal::Role(Refusal::RegistryFailure(RegistryFailure::SourceFailure(
                failure,
            ))) => failure.settles_cohort(),
            WatchRefusal::Role(Refusal::IntegrityFailure(failure))
            | WatchRefusal::IntegrityFailure(failure) => failure.settles_cohort(),
            WatchRefusal::Role(Refusal::RecordFailure(_)) => false,
            WatchRefusal::Role(_) | WatchRefusal::SkillTemplate(_) => true,
            WatchRefusal::RoleOutputFault(failure) => match failure {
                RoleOutputFault::Path(_)
                | RoleOutputFault::Duplicate(_)
                | RoleOutputFault::Identity(_) => true,
                RoleOutputFault::Read(_)
                | RoleOutputFault::Write(_)
                | RoleOutputFault::Different(_)
                | RoleOutputFault::Inventory(_) => false,
            },
            WatchRefusal::SkillOutputFault(failure) => match failure {
                SkillOutputFault::EscapesRoot(_)
                | SkillOutputFault::CrossesSymlink(_)
                | SkillOutputFault::ParentNotDirectory(_) => true,
                SkillOutputFault::Unwritable(_) | SkillOutputFault::NoAtomicName(_) => false,
            },
            WatchRefusal::Notification(_)
            | WatchRefusal::SourceUnavailable(_)
            | WatchRefusal::SnapshotFailed(_)
            | WatchRefusal::CandidateOutput(_) => false,
        }
    }
}

impl SettlesCohort for SourceFailure {
    fn settles_cohort(&self) -> bool {
        match self {
            SourceFailure::InvalidSource(failure) => match &failure.source_fault {
                SourceFault::Unreadable(_)
                | SourceFault::RefreshFailed
                | SourceFault::RefreshUnstartable(_)
                | SourceFault::RefreshUnobserved(_) => false,
                SourceFault::ModuleFault(fault) => fault.settles_cohort(),
                _ => true,
            },
            SourceFailure::DuplicateModule(_)
            | SourceFailure::UnheldDependency(_)
            | SourceFailure::DependencyCycle(_) => true,
        }
    }
}

impl SettlesCohort for IntegrityFailure {
    fn settles_cohort(&self) -> bool {
        match self {
            IntegrityFailure::HeldModule(held) => held.module_fault.settles_cohort(),
            IntegrityFailure::SourceFailure(failure) => failure.settles_cohort(),
            IntegrityFailure::TooManyModules | IntegrityFailure::SelectorOmitted(_) => true,
        }
    }
}

impl SettlesCohort for ModuleFault {
    fn settles_cohort(&self) -> bool {
        !matches!(
            self,
            ModuleFault::Unreadable(_) | ModuleFault::SourceChanged
        )
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use signal_curriculum_nexus::InvalidSource_Data;

    #[test]
    fn registry_io_and_a_refused_committed_source_have_different_retry_behavior() {
        let refusal = |source_fault| {
            WatchRefusal::Registry(SourceFailure::InvalidSource(InvalidSource_Data {
                source_path: SourcePath("snapshot/modules.datom".into()),
                source_fault,
            }))
        };
        assert!(
            !refusal(SourceFault::Unreadable(Diagnostic("read failed".into()))).settles_cohort()
        );
        assert!(refusal(SourceFault::DeclarationsNotFile).settles_cohort());
    }

    #[test]
    fn output_causes_retain_their_paths_and_settle_independently() {
        let path = Path::new("staging/packet");
        let write = role_problem(OutputError::Write(
            path.into(),
            io::ErrorKind::PermissionDenied.into(),
        ));
        assert!(
            matches!(&write, WatchRefusal::RoleOutputFault(RoleOutputFault::Write(failure)) if failure.source_path == source_path(path))
        );
        assert!(!write.settles_cohort());
        let collision = skill_problem(WorkspaceFailure::ParentNotDirectory(source_path(path)));
        assert_eq!(
            collision,
            WatchRefusal::SkillOutputFault(SkillOutputFault::ParentNotDirectory(source_path(path)))
        );
        assert!(collision.settles_cohort());
    }
}
