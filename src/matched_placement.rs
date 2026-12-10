//! Optional Linux producer lanes. The host supplies custody, managed unit
//! identities and the withdrawal event. This module opens no incumbent socket,
//! subscribes to no default manager and installs no serving configuration.
mod attachment;
mod budget;
mod endpoints;

use attachment::{
    Attachment, GuardWriter, ensure_before, expired, permission_denied, wait_for_guard_exit,
};
use budget::Budget;
pub use endpoints::EndpointPaths;
use endpoints::Endpoints;
use meta_signal_curriculum_nexus::{
    Answerable, MatchedExchangeMilliseconds, Output,
    exchange::{read_input, write_output},
};
use rustix::process::{getegid, geteuid};
use std::{future::Future, io, num::NonZeroU32, pin::Pin, sync::Arc, time::Duration};
use tokio::{
    net::{UnixStream, unix::SocketAddr},
    task::{JoinError, JoinSet},
    time::{Instant, timeout_at},
};

use crate::matched_service::MatchedCurriculum;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvocationId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UserId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroupId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnixCredentials {
    pub user: UserId,
    pub group: GroupId,
}

impl UnixCredentials {
    fn matches(self, peer: tokio::net::unix::UCred) -> bool {
        peer.uid() == self.user.0 && peer.gid() == self.group.0
    }

    fn effective() -> Self {
        Self {
            user: UserId(geteuid().as_raw()),
            group: GroupId(getegid().as_raw()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MainProcess {
    pub invocation: InvocationId,
    pub pid: NonZeroU32,
    pub credentials: UnixCredentials,
}

impl MainProcess {
    fn check_peer(self, stream: &UnixStream) -> io::Result<()> {
        let peer = stream.peer_cred()?;
        let pid = peer.pid().and_then(|raw| u32::try_from(raw).ok());
        if pid == Some(self.pid.get()) && self.credentials.matches(peer) {
            Ok(())
        } else {
            Err(permission_denied())
        }
    }
}

pub struct UnitName(pub String);

pub struct NamedUnits {
    pub curriculum: UnitName,
    pub flow: UnitName,
}

#[derive(PartialEq, Eq)]
pub struct AttachmentPeers {
    pub curriculum: MainProcess,
    pub flow: MainProcess,
}

/// The injected authority owns the trusted manager binding and supplies one
/// coherent snapshot: ready Curriculum main process and current Flow main
/// process of these exact units, not a mixture of different invocations.
/// Each call verifies current authority, including the final recheck; it must
/// not replay the initial attachment snapshot once observed invalidations
/// make it stale. The caller serializes handoff with observed withdrawal,
/// not with unobserved changes at the manager.
pub trait Manager: Send + Sync + 'static {
    fn attachment_peers(
        &self,
        units: &NamedUnits,
        deadline: Instant,
    ) -> impl Future<Output = io::Result<AttachmentPeers>> + Send;
}

pub struct Placement {
    pub endpoints: EndpointPaths,
    pub named_units: NamedUnits,
    pub curriculum_invocation: InvocationId,
    pub curriculum_credentials: UnixCredentials,
    pub flow_credentials: UnixCredentials,
    /// Explicit operator socket peers. They are not bestowed by Flow attachment.
    pub operator_credentials: Vec<UnixCredentials>,
    pub seed: MatchedExchangeMilliseconds,
    /// Placed independently of the volatile matched budget.
    pub control_time: ControlTime,
}

pub struct ControlTime(pub Duration);

impl ControlTime {
    fn deadline(&self, accepted_at: Instant) -> io::Result<Instant> {
        if self.0.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "zero control time",
            ));
        }
        accepted_at.checked_add(self.0).ok_or_else(expired)
    }
}

#[derive(Debug)]
pub enum Lane {
    Attachment,
    Matched,
    OperatorMeta,
}

pub struct Refusal {
    pub lane: Lane,
    pub error: io::Error,
}

pub struct PlacedCurriculum<M> {
    guard: Option<GuardWriter>,
    last_flow: Option<InvocationId>,
    budget: Arc<Budget>,
    endpoints: Endpoints,
    matched: Arc<MatchedCurriculum>,
    manager: Arc<M>,
    units: Arc<NamedUnits>,
    owner: MainProcess,
    flow_credentials: UnixCredentials,
    operator_credentials: Vec<UnixCredentials>,
    control_time: ControlTime,
}

impl<M: Manager> PlacedCurriculum<M> {
    /// Returns only after the seeded writer is verified and all three
    /// optional listeners are bound, or none can admit. The caller reports
    /// readiness after ordinary startup and this branch's bind verdict.
    pub fn prepare(
        placement: Placement,
        manager: M,
        matched: MatchedCurriculum,
    ) -> io::Result<Self> {
        let owner = MainProcess {
            invocation: placement.curriculum_invocation,
            pid: NonZeroU32::new(std::process::id()).ok_or_else(permission_denied)?,
            credentials: placement.curriculum_credentials,
        };
        if owner.credentials != UnixCredentials::effective()
            || owner.invocation.0 == [0; 16]
            || placement.named_units.curriculum.0.is_empty()
            || placement.named_units.flow.0.is_empty()
            || placement.named_units.curriculum.0 == placement.named_units.flow.0
            || placement
                .operator_credentials
                .contains(&placement.flow_credentials)
        {
            return Err(permission_denied());
        }
        placement.control_time.deadline(Instant::now())?;
        let budget = Arc::new(Budget::seed(placement.seed)?);
        let endpoints = Endpoints::bind(placement.endpoints)?;
        Ok(Self {
            guard: None,
            last_flow: None,
            budget,
            endpoints,
            matched: Arc::new(matched),
            manager: Arc::new(manager),
            units: Arc::new(placement.named_units),
            owner,
            flow_credentials: placement.flow_credentials,
            operator_credentials: placement.operator_credentials,
            control_time: placement.control_time,
        })
    }

    /// The host resolves withdrawal on stop or loss of its trusted manager.
    /// Drop revokes the guard before freeing pathname custody. Already
    /// admitted matched work retains only its old stream and captured time.
    pub async fn serve(
        mut self,
        withdrawal: impl Future<Output = ()>,
        mut report: impl FnMut(Refusal),
    ) -> io::Result<()> {
        tokio::pin!(withdrawal);
        let mut attachment = None;
        let mut matched = JoinSet::new();
        let mut operators = JoinSet::new();
        let result = loop {
            let event = tokio::select! {
                biased;
                () = &mut withdrawal => break Ok(()),
                event = self.next_event(&mut attachment, &mut matched, &mut operators) => event,
            };
            match event {
                Event::GuardExited => {
                    drop(self.guard.take());
                }
                Event::Connected(_, Err(error)) => break Err(error),
                Event::Connected(lane, Ok(accepted)) => {
                    if let Err(error) = self.admit(
                        &lane,
                        accepted,
                        &mut attachment,
                        &mut matched,
                        &mut operators,
                    ) {
                        report(Refusal { lane, error });
                    }
                }
                Event::AttachmentAuthenticated(authenticated) => {
                    drop(attachment.take());
                    // The fresh manager read just completed. Reobserve
                    // withdrawal before selecting the synchronous handoff;
                    // only this task can install or revoke the guard.
                    let result = tokio::select! {
                        biased;
                        () = &mut withdrawal => break Ok(()),
                        result = std::future::ready(authenticated) => result,
                    };
                    if let Err(error) = result.and_then(|peer| self.install(peer)) {
                        report(Refusal {
                            lane: Lane::Attachment,
                            error,
                        });
                    }
                }
                Event::MatchedProcessed(processed) => {
                    if let Err(error) = completed(processed) {
                        report(Refusal {
                            lane: Lane::Matched,
                            error,
                        });
                    }
                }
                Event::OperatorProcessed(processed) => {
                    if let Err(error) = completed(processed) {
                        report(Refusal {
                            lane: Lane::OperatorMeta,
                            error,
                        });
                    }
                }
            }
        };
        drop(self);
        drop(attachment);
        drop(operators);
        while let Some(processed) = matched.join_next().await {
            if let Err(error) = completed(processed) {
                report(Refusal {
                    lane: Lane::Matched,
                    error,
                });
            }
        }
        result
    }

    async fn next_event(
        &self,
        attachment: &mut Option<Authenticating>,
        matched: &mut JoinSet<io::Result<()>>,
        operators: &mut JoinSet<io::Result<()>>,
    ) -> Event {
        tokio::select! {
            () = wait_for_guard_exit(self.guard.as_ref()) => Event::GuardExited,
            result = self.endpoints.attachment.listener().accept(), if attachment.is_none() =>
                Event::Connected(Lane::Attachment, result.map(Accepted::at_accept)),
            result = self.endpoints.matched.listener().accept() =>
                Event::Connected(Lane::Matched, result.map(Accepted::at_accept)),
            result = self.endpoints.operator_meta.listener().accept() =>
                Event::Connected(Lane::OperatorMeta, result.map(Accepted::at_accept)),
            result = authenticate(attachment), if attachment.is_some() => Event::AttachmentAuthenticated(result),
            Some(result) = matched.join_next() => Event::MatchedProcessed(result),
            Some(result) = operators.join_next() => Event::OperatorProcessed(result),
        }
    }

    fn admit(
        &self,
        lane: &Lane,
        accepted: Accepted,
        attachment: &mut Option<Authenticating>,
        matched: &mut JoinSet<io::Result<()>>,
        operators: &mut JoinSet<io::Result<()>>,
    ) -> io::Result<()> {
        let Accepted {
            stream,
            accepted_at,
        } = accepted;
        match lane {
            Lane::Attachment => {
                let deadline = self.control_time.deadline(accepted_at)?;
                let manager = self.manager.clone();
                let units = self.units.clone();
                let owner = self.owner;
                let flow_credentials = self.flow_credentials;
                let budget = self.budget.clone();
                *attachment = Some(Box::pin(async move {
                    Attachment::authenticate(
                        stream,
                        deadline,
                        &*manager,
                        &units,
                        owner,
                        flow_credentials,
                        &budget,
                    )
                    .await
                }));
            }
            Lane::Matched => {
                // Capture one time from this writer before queuing or greeting.
                let deadline = self.budget.capture(accepted_at)?;
                self.guard
                    .as_ref()
                    .ok_or_else(permission_denied)?
                    .authorize_matched(&stream)?;
                let matched_service = self.matched.clone();
                matched
                    .spawn(async move { matched_service.serve_connection(stream, deadline).await });
            }
            Lane::OperatorMeta => {
                let peer = stream.peer_cred()?;
                if !self
                    .operator_credentials
                    .iter()
                    .any(|operator| operator.matches(peer))
                {
                    return Err(permission_denied());
                }
                let deadline = self.control_time.deadline(accepted_at)?;
                let budget = self.budget.clone();
                operators.spawn(async move { serve_meta(stream, &budget, deadline).await });
            }
        }
        Ok(())
    }

    fn install(&mut self, attachment: Attachment) -> io::Result<()> {
        if attachment.flow.invocation.0 == [0; 16]
            || self.last_flow == Some(attachment.flow.invocation)
        {
            return Err(permission_denied());
        }
        // This is already authenticated as a different current Flow invocation.
        // Revoke the old guard before exposing a new one.
        drop(self.guard.take());
        let guard = attachment.handoff()?;
        self.last_flow = Some(guard.invocation());
        self.guard = Some(guard);
        Ok(())
    }
}

impl<M> Drop for PlacedCurriculum<M> {
    fn drop(&mut self) {
        drop(self.guard.take());
        self.budget.withdraw();
    }
}

struct Accepted {
    stream: UnixStream,
    accepted_at: Instant,
}

impl Accepted {
    fn at_accept((stream, _): (UnixStream, SocketAddr)) -> Self {
        Self {
            stream,
            accepted_at: Instant::now(),
        }
    }
}

enum Event {
    Connected(Lane, io::Result<Accepted>),
    GuardExited,
    AttachmentAuthenticated(io::Result<Attachment>),
    MatchedProcessed(Result<io::Result<()>, JoinError>),
    OperatorProcessed(Result<io::Result<()>, JoinError>),
}

type Authenticating = Pin<Box<dyn Future<Output = io::Result<Attachment>> + Send>>;

async fn authenticate(attachment: &mut Option<Authenticating>) -> io::Result<Attachment> {
    match attachment {
        Some(authenticating) => authenticating.await,
        None => std::future::pending().await,
    }
}

fn completed<T>(operation: Result<io::Result<T>, JoinError>) -> io::Result<T> {
    operation.map_err(io::Error::other)?
}

async fn serve_meta(mut stream: UnixStream, budget: &Budget, deadline: Instant) -> io::Result<()> {
    ensure_before(deadline)?;
    timeout_at(deadline, async {
        let input = read_input(&mut stream).await?;
        ensure_before(deadline)?;
        let reply = input.map_or(Output::InvalidRequest, |input| {
            input.answer(&budget.meta(deadline))
        });
        // The operation may already have committed. A lost reply is never
        // translated into a refusal; the next entered Read can observe it.
        ensure_before(deadline)?;
        write_output(&mut stream, &reply).await
    })
    .await
    .map_err(|_| expired())?
}
