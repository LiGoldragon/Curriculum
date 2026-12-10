//! The CST1 server boundary. A caller places its own socket and supplies a
//! deadline when accepting a connection. Neither is chosen by the transport.

use crate::{
    matched_startup, memory::SkillMemory, registry::SourceConfiguration, service::CurriculumNexus,
};
use nexus::{Entering, MemoryHandle, Nexus, Operating, OperationHandle, Signaling};
use signal_curriculum_nexus::{
    MatchedInput, MatchedOutput, SelectorRefusal, SelectorResolution, SelectorStanding,
    StartupRefusal,
    matched::{FrameLength, OFFER},
};
use std::{io, path::PathBuf};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::{Instant, timeout_at},
};

struct MatchedOperation;
struct UnplacedMatchedSignal;
struct MatchedCurriculumNexus;

struct AdmittedMatchedFrame {
    bytes: Vec<u8>,
    deadline: MatchedDeadline,
}

impl AdmittedMatchedFrame {
    fn answer(
        self,
        operation: impl FnOnce(MatchedInput) -> MatchedOutput,
    ) -> Result<MatchedOutput, DeadlineElapsed> {
        // This check runs in the operation actor, not in the socket task
        // that enqueued the frame. Dropping a waiter alone is not a fence.
        self.deadline.check()?;
        let input = rkyv::from_bytes::<MatchedInput, rkyv::rancor::Error>(&self.bytes);
        self.deadline.check()?;
        Ok(match input {
            Ok(input) => operation(input),
            Err(_) => MatchedOutput::InvalidRequest,
        })
    }
}

impl Operating<SkillMemory> for MatchedOperation {
    type Operation = AdmittedMatchedFrame;
    type Outcome = Result<MatchedOutput, DeadlineElapsed>;

    async fn perform(
        &mut self,
        request: AdmittedMatchedFrame,
        _: &MemoryHandle<SkillMemory>,
    ) -> Self::Outcome {
        request.answer(answer)
    }
}

fn answer(input: MatchedInput) -> MatchedOutput {
    let registry = SourceConfiguration::from_environment()
        .and_then(|configuration| configuration.read().map_err(|error| error.to_string()));
    match input {
        MatchedInput::ComposeStartup(selection) => {
            let response = registry
                .map_err(StartupRefusal::RegistryUnavailable)
                .and_then(|registry| {
                    let records_root = std::env::var_os("CURRICULUM_RECORDS_DIR")
                        .map(PathBuf::from)
                        .ok_or_else(|| {
                            StartupRefusal::RegistryUnavailable(
                                "missing CURRICULUM_RECORDS_DIR".into(),
                            )
                        })?;
                    matched_startup::compose(&registry, &records_root, selection)
                });
            match response {
                Ok(composition) => MatchedOutput::StartupComposed(composition),
                Err(refusal) => MatchedOutput::StartupRefused(refusal),
            }
        }
        MatchedInput::ResolveSelector(module_selector) => {
            let resolution = match registry {
                Ok(registry) => matched_startup::selector(&registry, module_selector),
                Err(error) => SelectorResolution {
                    module_selector,
                    selector_standing: SelectorStanding::Refused(
                        SelectorRefusal::RegistryUnavailable(error),
                    ),
                },
            };
            MatchedOutput::SelectorResolved(resolution)
        }
    }
}

// Nexus::open constructs a door as well as an operation handle. The raw door
// cannot admit an untimed request and is never retained or served.
impl Signaling for UnplacedMatchedSignal {
    type Query = AdmittedMatchedFrame;
    type Response = ();
    type Operation = AdmittedMatchedFrame;
    type Outcome = Result<MatchedOutput, DeadlineElapsed>;

    fn decode(&self, _: &[u8]) -> Option<Self::Query> {
        None
    }

    fn encode(&self, _: Self::Response) -> Vec<u8> {
        Vec::new()
    }

    fn intend(&self, request: Self::Query) -> Self::Operation {
        request
    }

    fn answer(&self, _: Self::Outcome) {}

    fn undecodable(&self) {}
}

impl Nexus for MatchedCurriculumNexus {
    type Memory = SkillMemory;
    type Operation = MatchedOperation;
    type Signal = UnplacedMatchedSignal;

    fn signal() -> Self::Signal {
        UnplacedMatchedSignal
    }

    fn operation() -> Self::Operation {
        MatchedOperation
    }

    fn directory() -> PathBuf {
        CurriculumNexus::directory()
    }

    fn socket_path() -> PathBuf {
        Self::directory().join("curriculum-cst1.sock")
    }
}

/// A matched listener can open this handle without obtaining the raw
/// Nexus door or invoking the incumbent bare-archive listener.
pub struct MatchedCurriculum {
    operation: OperationHandle<MatchedCurriculumNexus>,
}

impl MatchedCurriculum {
    pub fn open() -> Option<Self> {
        let (main, _) = MatchedCurriculumNexus::open(MatchedCurriculumNexus::directory())?;
        Some(Self {
            operation: main.operation().clone(),
        })
    }

    /// One absolute deadline from the caller covers offer, echo, both
    /// bounded frames and dispatch. No protocol or endpoint fallback.
    pub async fn serve_connection(&self, stream: UnixStream, deadline: Instant) -> io::Result<()> {
        Connection(stream)
            .serve(deadline, |request| self.dispatch(request))
            .await
    }

    async fn dispatch(&self, request: AdmittedMatchedFrame) -> io::Result<Vec<u8>> {
        let deadline = request.deadline;
        let reply = self
            .operation
            .perform(request)
            .await
            .ok_or_else(|| io::Error::other("CST1 operation unavailable"))??;
        deadline.check()?;
        encode(reply)
    }
}

fn encode(reply: MatchedOutput) -> io::Result<Vec<u8>> {
    rkyv::to_bytes::<rkyv::rancor::Error>(&reply)
        .map(|frame| frame.to_vec())
        .map_err(io::Error::other)
}

struct Connection(UnixStream);

impl Connection {
    async fn serve<F>(
        mut self,
        deadline: Instant,
        dispatch: impl FnOnce(AdmittedMatchedFrame) -> F,
    ) -> io::Result<()>
    where
        F: std::future::Future<Output = io::Result<Vec<u8>>>,
    {
        let deadline = MatchedDeadline(deadline);
        deadline.check()?;
        timeout_at(deadline.0, async {
            deadline.write(&self.0, &OFFER).await?;
            let mut echo = [0; OFFER.len()];
            self.0.read_exact(&mut echo).await?;
            if echo != OFFER {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "CST1 offer was not echoed",
                ));
            }

            let mut prefix = [0; 4];
            self.0.read_exact(&mut prefix).await?;
            let length = FrameLength::try_from(prefix).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid CST1 request length")
            })?;
            let mut frame = vec![0; usize::from(length)];
            self.0.read_exact(&mut frame).await?;
            deadline.check()?;
            let reply = dispatch(AdmittedMatchedFrame {
                bytes: frame,
                deadline,
            })
            .await?;
            let length = FrameLength::try_from(reply.len()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid CST1 reply length")
            })?;
            deadline.write(&self.0, &<[u8; 4]>::from(length)).await?;
            deadline.write(&self.0, &reply).await?;
            self.0.shutdown().await
        })
        .await
        .map_err(|_| DeadlineElapsed)?
    }
}

#[derive(Clone, Copy)]
struct MatchedDeadline(Instant);

impl MatchedDeadline {
    fn check(self) -> Result<(), DeadlineElapsed> {
        if Instant::now() >= self.0 {
            return Err(DeadlineElapsed);
        }
        Ok(())
    }

    async fn write(self, stream: &UnixStream, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            self.check()?;
            stream.writable().await?;
            // Tokio may poll an already-ready I/O future before its timer.
            // Fence every nonblocking write after readiness, not just the
            // overall await or the first write of a multi-write reply.
            self.check()?;
            match stream.try_write(bytes) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(written) => bytes = &bytes[written..],
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
struct DeadlineElapsed;

impl From<DeadlineElapsed> for io::Error {
    fn from(_: DeadlineElapsed) -> Self {
        Self::new(io::ErrorKind::TimedOut, "CST1 exchange deadline exceeded")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use signal_curriculum_nexus::{
        Input,
        matched::{CONTRACT_SOURCE, FRAME_LIMIT},
    };
    use std::{future::ready, time::Duration};

    #[test]
    fn dequeuing_expired_admission_does_not_answer() {
        let admission = AdmittedMatchedFrame {
            bytes: rkyv::to_bytes::<rkyv::rancor::Error>(&MatchedInput::ResolveSelector(
                signal_curriculum_nexus::ModuleSelector("spirit:core:0".into()),
            ))
            .unwrap()
            .to_vec(),
            deadline: MatchedDeadline(Instant::now()),
        };
        assert_eq!(
            admission.answer(|_| panic!("expired queued frame reached the operation")),
            Err(DeadlineElapsed),
        );
    }

    #[test]
    fn expired_deadline_writes_nothing_even_to_a_writable_socket() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let (server, mut client) = UnixStream::pair().unwrap();
            server.writable().await.unwrap();
            let expired = MatchedDeadline(Instant::now());
            assert_eq!(
                expired.write(&server, &[1]).await.unwrap_err().kind(),
                io::ErrorKind::TimedOut,
            );
            drop(server);
            assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
        });
    }

    #[test]
    fn offer_fences_the_exact_authored_contract() {
        assert_eq!(&OFFER[..8], b"\0\0\0\0CST1");
        assert_eq!(&OFFER[8..], &Sha256::digest(CONTRACT_SOURCE)[..]);
    }

    #[test]
    fn exact_echo_admits_one_request_and_writes_one_reply() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let (server, mut client) = UnixStream::pair().unwrap();
            let request = rkyv::to_bytes::<rkyv::rancor::Error>(&MatchedInput::ResolveSelector(
                signal_curriculum_nexus::ModuleSelector("spirit:core:0".into()),
            ))
            .unwrap();
            let expected = request.to_vec();
            let deadline = Instant::now() + Duration::from_secs(2);
            let serve = Connection(server).serve(deadline, |frame| {
                assert_eq!(frame.bytes, expected);
                assert_eq!(frame.deadline.0, deadline);
                ready(encode(MatchedOutput::InvalidRequest))
            });
            let query = async {
                let mut offer = [0; OFFER.len()];
                client.read_exact(&mut offer).await.unwrap();
                assert_eq!(offer, OFFER);
                client.write_all(&offer).await.unwrap();
                client.write_u32(request.len() as u32).await.unwrap();
                client.write_all(&request).await.unwrap();
                let length = client.read_u32().await.unwrap();
                let mut frame = vec![0; length as usize];
                client.read_exact(&mut frame).await.unwrap();
                assert_eq!(
                    rkyv::from_bytes::<MatchedOutput, rkyv::rancor::Error>(&frame).unwrap(),
                    MatchedOutput::InvalidRequest
                );
                assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
            };
            tokio::join!(serve, query).0.unwrap();
        });
    }

    #[test]
    fn wrong_wire_and_frame_boundary_refuse_without_dispatch() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let mut wrong_offer = OFFER;
            wrong_offer[39] ^= 1;
            let legacy = rkyv::to_bytes::<rkyv::rancor::Error>(&Input::Modules).unwrap();
            let legacy = [(legacy.len() as u32).to_be_bytes().as_slice(), &legacy].concat();
            for sent in [
                wrong_offer.to_vec(),
                OFFER[..12].to_vec(),
                legacy,
                [OFFER.as_slice(), &[0; 4]].concat(),
                [OFFER.as_slice(), &(FRAME_LIMIT as u32 + 1).to_be_bytes()].concat(),
            ] {
                let (server, mut client) = UnixStream::pair().unwrap();
                let deadline = Instant::now() + Duration::from_secs(2);
                let serve = Connection(server).serve(
                    deadline,
                    |_| -> std::future::Ready<io::Result<Vec<u8>>> {
                        panic!("a rejected frame dispatched a query")
                    },
                );
                let write = async {
                    assert_eq!(client.read_u32().await.unwrap(), 0);
                    client.write_all(&sent).await.unwrap();
                    client.shutdown().await.unwrap();
                };
                let (result, ()) = tokio::join!(serve, write);
                assert!(matches!(
                    result.unwrap_err().kind(),
                    io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                ));
            }
        });
    }

    #[test]
    fn incomplete_echo_uses_the_injected_total_deadline() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let (server, mut client) = UnixStream::pair().unwrap();
            let deadline = Instant::now() + Duration::from_millis(40);
            let serve = Connection(server).serve(
                deadline,
                |_| -> std::future::Ready<io::Result<Vec<u8>>> {
                    panic!("an incomplete greeting dispatched a query")
                },
            );
            let partial = async {
                let mut offer = [0; OFFER.len()];
                client.read_exact(&mut offer).await.unwrap();
                client.write_all(&offer[..1]).await.unwrap();
            };
            let (result, ()) = tokio::join!(serve, partial);
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        });
    }
}
