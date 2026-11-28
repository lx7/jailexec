use std::process::ExitCode;

const USAGE: &str = "usage: jailexec [OPTIONS] -- COMMAND [ARGS...]";

fn main() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
