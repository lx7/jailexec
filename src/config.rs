use anyhow::{Result, bail};
use std::ffi::OsString;

pub const USAGE: &str = concat!(
    "usage: ",
    env!("CARGO_BIN_NAME"),
    " [OPTIONS] -- COMMAND [ARGS...]"
);

#[derive(Debug, PartialEq)]
pub struct Config {
    pub program: OsString,
    pub args: Vec<OsString>,
}

impl Config {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Config> {
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--") => break,
                _ => bail!("unknown option: {}", arg.display()),
            }
        }

        let Some(program) = args.next() else {
            bail!("missing command");
        };
        let args = args.collect();
        Ok(Config { program, args })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStringExt;

    fn os_str(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn tail_after_the_separator_is_the_command() {
        let config = Config::parse(os_str(&["--", "prog", "--", "-x"])).unwrap();

        assert_eq!(config.program, "prog");
        assert_eq!(config.args, os_str(&["--", "-x"]));
    }

    #[test]
    fn error_on_missing_separator_or_unknown_option() {
        let non_utf8 = OsString::from_vec(vec![0xff]);
        let cases = [
            os_str(&[]),
            os_str(&["--"]),
            os_str(&["prog"]),
            os_str(&["--nope", "--", "prog"]),
            vec![non_utf8, "--".into(), "prog".into()],
        ];

        for args in cases {
            assert!(Config::parse(args.clone()).is_err(), "{args:?}");
        }
    }
}
