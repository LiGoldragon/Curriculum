use curriculum::naming::CurriculumNexus;
use translator_client::{TextCommand, TextInvocation, TextLane};

fn main() -> std::process::ExitCode {
    TextInvocation::run::<CurriculumNexus>(TextLane::PublicText, std::env::args().skip(1))
}
