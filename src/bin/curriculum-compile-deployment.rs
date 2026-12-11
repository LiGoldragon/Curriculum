use std::io::Write as _;

use meta_signal_curriculum_nexus::Set;
use signal::{ByteViewable as _, Signalizable as _};
use translator_serving::{Budgeting as _, ValidTextBudget};

/// Compiles a place's deployment, its settings as datom on standard input,
/// one ordered vector of sets, into the Signal its Nexus reads at its first
/// start, written whole to standard output.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = std::io::read_to_string(std::io::stdin().lock())?;
    let sets = shared_translator::decode::<Vec<Set>>(&text, &mut ValidTextBudget::MAXIMUM.budget())
        .map_err(|error| format!("the deployment is not a vector of settings: {error:?}"))?;
    let signal = sets
        .signalize()
        .map_err(|error| format!("the deployment could not be written: {error:?}"))?;
    std::io::stdout().lock().write_all(signal.bytes())?;
    Ok(())
}
