macro_rules! fail {
    ($($message:tt)*) => { return Err(format!($($message)*)) };
}

mod config;

use config::{Config, USAGE};
use std::{env, process::ExitCode};

const NAME: &str = env!("CARGO_BIN_NAME");

fn main() -> ExitCode {
    let config = match Config::parse(env::args_os().skip(1)) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{NAME}: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    eprintln!("{NAME}: not implemented: {:?}", config.command);
    ExitCode::FAILURE
}
