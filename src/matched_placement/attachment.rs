use rustix::net::{self, RecvFlags, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};
use std::{
    io::{self, IoSlice},
    mem::MaybeUninit,
    os::fd::{AsFd, OwnedFd},
};
use tokio::{
    io::Interest,
    net::UnixStream,
    time::{Instant, timeout_at},
};

use super::{InvocationId, MainProcess, Manager, NamedUnits, UnixCredentials, budget::Budget};

const ATTACHMENT_MARKER: [u8; 1] = [0x01];

pub(super) struct Attachment {
    stream: UnixStream,
    view: OwnedFd,
    pub flow: MainProcess,
    deadline: Instant,
}

impl Attachment {
    pub(super) async fn authenticate(
        stream: UnixStream,
        deadline: Instant,
        manager: &impl Manager,
        units: &NamedUnits,
        owner: MainProcess,
        expected_flow: UnixCredentials,
        budget: &Budget,
    ) -> io::Result<Self> {
        timeout_at(deadline, async {
            stream.writable().await?;
            let peers = manager.attachment_peers(units, deadline).await?;
            if peers.curriculum != owner || peers.flow.credentials != expected_flow {
                return Err(permission_denied());
            }
            peers.flow.check_peer(&stream)?;
            ensure_before(deadline)?;
            silent(&stream)?;
            let view = budget.attachment_view()?;
            // Prepare the view before rechecking. No later await of the
            // manager or socket precedes the serialized handoff.
            let current = manager.attachment_peers(units, deadline).await?;
            if current != peers {
                return Err(permission_denied());
            }
            Ok(Self {
                stream,
                view,
                flow: current.flow,
                deadline,
            })
        })
        .await
        .map_err(|_| expired())?
    }

    pub(super) fn handoff(self) -> io::Result<GuardWriter> {
        let descriptors = [self.view.as_fd()];
        let mut ancillary_space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut ancillary = SendAncillaryBuffer::new(&mut ancillary_space);
        if !ancillary.push(SendAncillaryMessage::ScmRights(&descriptors)) {
            return Err(io::Error::other(
                "Curriculum attachment ancillary did not fit",
            ));
        }
        self.flow.check_peer(&self.stream)?;
        silent(&self.stream)?;
        ensure_before(self.deadline)?;
        // The socket is already ready for writing. One nonblocking sendmsg;
        // no partial handoff, retry, or separate data/descriptor sends.
        let sent = net::sendmsg(
            &self.stream,
            &[IoSlice::new(&ATTACHMENT_MARKER)],
            &mut ancillary,
            SendFlags::DONTWAIT | SendFlags::NOSIGNAL,
        )?;
        if sent != ATTACHMENT_MARKER.len() {
            return Err(io::Error::other("incomplete Curriculum attachment"));
        }
        Ok(GuardWriter {
            stream: self.stream,
            flow: self.flow,
        })
    }
}

pub(super) struct GuardWriter {
    stream: UnixStream,
    flow: MainProcess,
}

impl GuardWriter {
    pub(super) fn invocation(&self) -> InvocationId {
        self.flow.invocation
    }

    pub(super) fn authorize_matched(&self, incoming: &UnixStream) -> io::Result<()> {
        self.flow.check_peer(incoming)?;
        silent(&self.stream)
    }
}

pub(super) async fn wait_for_guard_exit(guard: Option<&GuardWriter>) {
    let Some(guard) = guard else {
        return std::future::pending().await;
    };
    // Wait for EOF, unexpected traffic or an error. WouldBlock only rearms
    // readiness when the underlying poll reported spurious readiness.
    let _ = guard
        .stream
        .async_io(Interest::READABLE, || probe(&guard.stream))
        .await;
}

fn probe(stream: &UnixStream) -> io::Result<()> {
    let mut byte = [0; 1];
    match net::recv(stream, &mut byte[..], RecvFlags::PEEK | RecvFlags::DONTWAIT) {
        Ok((_, 0)) => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected data on Curriculum attachment guard",
        )),
        Err(error) => Err(error.into()),
    }
}

fn silent(stream: &UnixStream) -> io::Result<()> {
    match probe(stream) {
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(error),
        Ok(()) => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Curriculum guard closed",
        )),
    }
}

pub(super) fn ensure_before(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        Err(expired())
    } else {
        Ok(())
    }
}

pub(super) fn expired() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "Curriculum control deadline exceeded",
    )
}

pub(super) fn permission_denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Curriculum placement peer refused",
    )
}
