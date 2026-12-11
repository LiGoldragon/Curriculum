use std::convert::Infallible;
use std::error::Error;

use curriculum::serving::{Daemon, DaemonStarting};
use nexus_exchange::ValidAdmission;
use nexus_serving::{BootstrapReading, NexusBootstrap};
use shared_translator::placement::{Preparable, validate_place_name};

/// The bootstrap the pair launcher writes on standard input is checked
/// before anything is made: its admission, then its place's name. Only then
/// is the place prepared, the Matrix opened and the sockets bound. Its
/// instance identifier names a run, which Curriculum labels nothing with.
fn main() -> Result<Infallible, Box<dyn Error>> {
    let bootstrap = NexusBootstrap::read_bootstrap(std::io::stdin().lock())?;
    let admission = ValidAdmission::try_from(&bootstrap.admission)
        .map_err(|message| format!("invalid Nexus bootstrap admission: {message}"))?;
    validate_place_name(&bootstrap.place.place_name.0)?;
    bootstrap
        .place
        .prepare_for_start()
        .map_err(|error| format!("place preparation failed: {error}"))?;
    let daemon = Daemon::bind(&bootstrap, admission)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    daemon.serve(runtime.handle().clone())
}
