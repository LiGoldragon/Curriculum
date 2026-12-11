use curriculum::translating::CurriculumTranslator;
use translator_serving::{TranslatorError, TranslatorRunning};

/// The bootstrap read from standard input, then both translator sockets
/// served until the ordinary listener fails.
fn main() -> Result<(), TranslatorError> {
    match TranslatorRunning::run(CurriculumTranslator)? {}
}
