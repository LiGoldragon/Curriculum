fn main() -> std::process::ExitCode {
    curriculum::projection_watch::run(std::env::args().skip(1), &mut std::io::stdout().lock())
}
