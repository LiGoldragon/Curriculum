//! Curriculum served on nexus-serving: its meta socket, bound at start, and
//! its public socket, published once its configuration is Ready.
//!
//! At start the Matrix is opened and its configuration loaded. A place's
//! first use, a Matrix keeping no configuration, takes the place's
//! deployment when there is one, applied set by set as Configure applies
//! them and kept in one commit, and otherwise keeps the empty
//! configuration; a deployment that is present but cannot be taken is
//! reported, nothing is kept, and the meta socket is served alone. The
//! roles are loaded from the roles file kept, and again whenever the roles
//! file is set or cleared.
//!
//! Each public input is answered from the registry read for it, after the
//! refresh program its translator runs; one read at a time, since the
//! refresh changes the checkouts the read reads. A declaration a read finds
//! puts no module in the registry is reported when it is first found.

use std::convert::Infallible;
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use meta_signal_curriculum_nexus as meta;
use meta_signal_curriculum_nexus::{
    ConfigurationRefusal, ConfigureRequest, ConfiguredState, CurrentConfiguration, Readiness,
    SettingName,
};
use nexus_exchange::{MemoryPlacing as _, Named as _, ValidAdmission};
use nexus_serving::{
    ConnectionServing, EmissionLane, Listeners, Listening, MetaAnswering, MetaConnection,
    MetaServing, NexusBootstrap, PeerAdmitting, PublicConnection, PublicServing, Reply,
    SubscriptionClosing, TransportBounded,
};
use shared_translator::Caller;
use shared_translator::placement::Place;
use signal::{Frame, FrameCapacity};
use signal_curriculum_nexus::{Answerable as _, Input, Output, Refusal, RegistryFailure};

use crate::configuration::{Configuring as _, SettingNaming as _, StoredConfiguration};
use crate::deployment::{Deploying as _, DeploymentFile};
use crate::emitting::PairedTranslator;
use crate::naming::CurriculumNexus;
use crate::registry::DeclarationReport;
use crate::roles::HeldRoles;
use crate::service::Curriculum;
use crate::store::{Opening as _, Remembering as _, Store};

/// The bounds both sockets are served within: the admission the pair
/// launcher handed the Nexus.
pub struct Bounds {
    pub admission: ValidAdmission,
}

impl TransportBounded for Bounds {
    fn transport_timeout(&self) -> Duration {
        self.admission.deadline
    }

    fn frame_capacity(&self) -> FrameCapacity {
        FrameCapacity::from(self.admission.frame_capacity)
    }
}

/// Whether the public socket accepts callers yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    Unpublished,
    Published,
}

/// What Curriculum holds between calls: its configuration as kept, the
/// roles loaded from it, and whether its public socket is published.
pub struct Held {
    pub configuration: StoredConfiguration,
    pub roles: Arc<HeldRoles>,
    pub publication: Publication,
}

/// Everything one served Curriculum holds.
pub struct Serving {
    pub store: Store,
    pub held: Mutex<Held>,
    /// Taken by one public input at a time, for its refresh and the read
    /// that follows it.
    pub reading: Mutex<Reading>,
    pub listeners: Listeners<CurriculumNexus>,
    pub bounds: Arc<Bounds>,
}

/// What a registry read holds: the translator its refresh is emitted to,
/// and the findings the reads before it reported.
pub struct Reading {
    pub translator: PairedTranslator,
    pub reported: Vec<DeclarationReport>,
}

/// The findings of a registry read, each a declaration that put no module in
/// the registry, written to standard error, so they reach the journal, when
/// a read first observes them; a finding that stands is not written again.
trait FindingReporting {
    fn reported(&mut self, findings: &[DeclarationReport]);
}

impl FindingReporting for Reading {
    fn reported(&mut self, findings: &[DeclarationReport]) {
        for finding in findings
            .iter()
            .filter(|finding| !self.reported.contains(finding))
        {
            eprintln!("{finding}");
        }
        self.reported = findings.to_vec();
    }
}

/// The served Curriculum, shared by the accepting threads and every
/// connection's task.
#[derive(Clone)]
pub struct Daemon {
    pub serving: Arc<Serving>,
}

/// Why Curriculum could not start.
#[derive(Debug, thiserror::Error)]
pub enum StartFailure {
    #[error("the Matrix {0} could not be opened: {1}")]
    MatrixUnopened(PathBuf, matrix_engine::Error),
    #[error("the Matrix {0} could not be read: {1}")]
    MatrixUnread(PathBuf, matrix_engine::Error),
    #[error("the first configuration could not be kept in {0}: {1}")]
    MatrixUnwritten(PathBuf, matrix_engine::Error),
    #[error("the meta socket could not be bound: {0}")]
    MetaUnbound(std::io::Error),
    #[error("the public socket could not be bound: {0}")]
    PublicUnbound(std::io::Error),
}

/// The listener that could no longer accept, which ends the daemon.
#[derive(Debug, thiserror::Error)]
pub enum ListenerFailure {
    #[error("Curriculum's meta listener failed: {0}")]
    Meta(std::io::Error),
    #[error("Curriculum's public listener failed: {0}")]
    Public(std::io::Error),
}

/// How the daemon starts: bound, then served.
pub trait DaemonStarting: Sized {
    /// Opens the Matrix in the place's state directory and loads the
    /// configuration, taking the place's deployment at its first use, then
    /// binds the meta socket.
    fn bind(bootstrap: &NexusBootstrap, admission: ValidAdmission) -> Result<Self, StartFailure>;

    /// Publishes the public socket at once when the configuration is Ready,
    /// and serves both sockets until a listener fails: the accepting each
    /// on a thread of its own, every connection on `runtime`.
    fn serve(self, runtime: tokio::runtime::Handle) -> Result<Infallible, Box<dyn Error>>;
}

/// The files of `place` named for Curriculum: its Matrix and its
/// deployment.
trait PlaceFiles {
    fn matrix(&self) -> PathBuf;
    fn deployment(&self) -> DeploymentFile;
}

impl PlaceFiles for Place {
    fn matrix(&self) -> PathBuf {
        self.memory_path(CurriculumNexus::name())
            .with_extension("matrix")
    }

    fn deployment(&self) -> DeploymentFile {
        DeploymentFile(
            self.memory_path(CurriculumNexus::name())
                .with_extension("deployment"),
        )
    }
}

/// The configuration a store starts with: the one it keeps, or, at a
/// place's first use, the deployment's or the empty one, kept before it is
/// served.
trait Starting {
    fn starting(&self, place: &Place) -> Result<StoredConfiguration, StartFailure>;
}

impl Starting for Store {
    fn starting(&self, place: &Place) -> Result<StoredConfiguration, StartFailure> {
        let matrix = place.matrix();
        if let Some(configuration) = self
            .kept()
            .map_err(|error| StartFailure::MatrixUnread(matrix.clone(), error))?
        {
            return Ok(configuration);
        }
        let first = match place.deployment().sets() {
            Ok(sets) => sets.unwrap_or_default().into_iter().fold(
                StoredConfiguration::unset(),
                |configuration, set| {
                    configuration
                        .configured(None, set)
                        .expect("a set with no revision expected is never stale")
                },
            ),
            Err(fault) => {
                eprintln!("Curriculum keeps no configuration: {fault}");
                return Ok(StoredConfiguration::unset());
            }
        };
        self.keep(&first)
            .map_err(|error| StartFailure::MatrixUnwritten(matrix, error))?;
        Ok(first)
    }
}

impl Daemon {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.serving
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer to one public input, from the registry read for it.
    fn registry_answer(&self, input: Input) -> Output {
        let (sources, records_root, roles) = {
            let held = self.held();
            (
                held.configuration
                    .sources()
                    .expect("the public socket is published only once the sources are set"),
                held.configuration
                    .records_directory()
                    .expect("the public socket is published only once the records are set"),
                Arc::clone(&held.roles),
            )
        };
        let mut reading = self
            .serving
            .reading
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match sources.read(&reading.translator) {
            Ok(registry) => {
                reading.reported(registry.reports());
                input.answer(&Curriculum {
                    registry,
                    roles,
                    records_root,
                })
            }
            Err(failure) => Output::Rejected(Refusal::RegistryUnavailable(
                RegistryFailure::Unreadable(failure),
            )),
        }
    }
}

impl DaemonStarting for Daemon {
    fn bind(bootstrap: &NexusBootstrap, admission: ValidAdmission) -> Result<Self, StartFailure> {
        let place = &bootstrap.place;
        let store = Store::open(&place.matrix())
            .map_err(|error| StartFailure::MatrixUnopened(place.matrix(), error))?;
        let configuration = store.starting(place)?;
        let roles = HeldRoles::loaded(configuration.roles_file().as_deref());
        let listeners =
            Listeners::<CurriculumNexus>::bind(place, admission, bootstrap.peer_identity.clone())
                .map_err(StartFailure::MetaUnbound)?;
        let lane = EmissionLane::from(listeners.paths().translator.clone());
        Ok(Self {
            serving: Arc::new(Serving {
                store,
                held: Mutex::new(Held {
                    configuration,
                    roles: Arc::new(roles),
                    publication: Publication::Unpublished,
                }),
                reading: Mutex::new(Reading {
                    translator: PairedTranslator { lane, admission },
                    reported: Vec::new(),
                }),
                listeners,
                bounds: Arc::new(Bounds { admission }),
            }),
        })
    }

    fn serve(self, runtime: tokio::runtime::Handle) -> Result<Infallible, Box<dyn Error>> {
        {
            let mut held = self.held();
            if held.configuration.readiness() == Readiness::Ready {
                let listener = self
                    .serving
                    .listeners
                    .stage_public()
                    .map_err(StartFailure::PublicUnbound)?;
                self.serving.listeners.publish_public(listener);
                held.publication = Publication::Published;
            }
        }
        let (failed, failure) = mpsc::channel();
        let meta = Arc::new(self.clone());
        let meta_runtime = runtime.clone();
        let meta_failed = failed.clone();
        std::thread::spawn(move || {
            let error = loop {
                match meta.serving.listeners.accept_meta() {
                    Ok(stream) => {
                        meta_runtime.spawn(MetaConnection::<Daemon>::serve(
                            stream,
                            Arc::clone(&meta),
                            meta.serving.bounds.admission,
                        ));
                    }
                    Err(error) => break error,
                }
            };
            let _ = meta_failed.send(ListenerFailure::Meta(error));
        });
        let public = self;
        std::thread::spawn(move || {
            let error = loop {
                match public.serving.listeners.accept_public(&public) {
                    Ok(accepted) => {
                        runtime.spawn(PublicConnection::<Daemon>::serve(
                            accepted.stream,
                            (),
                            public.clone(),
                            Arc::clone(&public.serving.bounds),
                        ));
                    }
                    Err(error) => break error,
                }
            };
            let _ = failed.send(ListenerFailure::Public(error));
        });
        Err(Box::new(failure.recv()?))
    }
}

/// The meta socket: Configure sets one value under the revision, and
/// Observe reads the configuration back.
impl meta::Answering for Daemon {
    fn configure(&self, request: &ConfigureRequest) -> Result<ConfiguredState, meta::Output> {
        let unavailable = || meta::Output::ConfigureRefused(ConfigurationRefusal::Unavailable);
        let mut held = self.held();
        let next = held
            .configuration
            .configured(
                request.configuration_revision_option,
                request.set.clone(),
            )
            .map_err(|stale| {
                meta::Output::ConfigureRefused(ConfigurationRefusal::StaleRevision(stale))
            })?;
        // A configuration made Ready is answered Ready only with the public
        // socket published, so the socket is bound before anything is kept.
        let staged = match (held.publication, next.readiness()) {
            (Publication::Unpublished, Readiness::Ready) => {
                Some(self.serving.listeners.stage_public().map_err(|error| {
                    eprintln!("Curriculum's public socket could not be bound: {error}");
                    unavailable()
                })?)
            }
            _ => None,
        };
        self.serving.store.keep(&next).map_err(|error| {
            eprintln!("Curriculum's configuration could not be kept: {error}");
            unavailable()
        })?;
        if request.set.setting_name() == SettingName::RolesFile {
            held.roles = Arc::new(HeldRoles::loaded(next.roles_file().as_deref()));
        }
        held.configuration = next;
        if let Some(listener) = staged {
            self.serving.listeners.publish_public(listener);
            held.publication = Publication::Published;
        }
        Ok(ConfiguredState {
            set: request.set.clone(),
            configuration_revision: held.configuration.configuration_revision,
            readiness: held.configuration.readiness(),
        })
    }

    fn observe(&self) -> Result<CurrentConfiguration, meta::Output> {
        Ok(self.held().configuration.current())
    }
}

impl MetaAnswering for Daemon {
    type Component = CurriculumNexus;
    type Query = meta::Input;
    type Response = meta::Output;
    type State = Infallible;
    type Change = Infallible;

    fn answer(&self, input: meta::Input) -> Reply<meta::Output, Infallible, Infallible> {
        Reply::Once(meta::Answerable::answer(&input, self))
    }

    fn subscribed(frame: Frame<Infallible, Infallible>) -> meta::Output {
        match frame {
            Frame::Opened(never) | Frame::Lagged(never) => match never {},
            Frame::Changed(never) => match never {},
        }
    }
}

/// The public socket keeps nobody out: the translator and a caller that
/// reaches the socket directly have the one authority there is.
impl PeerAdmitting for Daemon {
    type Authority = ();

    fn translator() {}

    fn peer(&self, _caller: &Caller) {}
}

impl PublicServing for Daemon {
    type Component = CurriculumNexus;
    type Query = Input;
    type Response = Output;
    type Output = Output;
    type State = Infallible;
    type Change = Infallible;
    type Configuration = Bounds;
    type Authority = ();
    type Grant = ();
    type Input = Input;

    fn configuration(&self) -> Option<Arc<Bounds>> {
        Some(Arc::clone(&self.serving.bounds))
    }

    fn admitted(&self, _authority: &(), _caller: &Caller, query: Input) -> Option<((), Input)> {
        Some(((), query))
    }

    fn answer(
        &self,
        _grant: (),
        input: Input,
        _configuration: Arc<Bounds>,
    ) -> Reply<Output, Infallible, Infallible> {
        Reply::Once(self.registry_answer(input))
    }

    fn carried(&self, _grant: &(), _closing: &Arc<SubscriptionClosing>) -> bool {
        true
    }

    fn answered(output: Output) -> Output {
        output
    }

    fn subscribed(frame: Frame<Infallible, Infallible>) -> Output {
        match frame {
            Frame::Opened(never) | Frame::Lagged(never) => match never {},
            Frame::Changed(never) => match never {},
        }
    }
}

