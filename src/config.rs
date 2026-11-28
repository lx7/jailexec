use std::ffi::OsString;

pub const USAGE: &str = concat!(
    "usage: ",
    env!("CARGO_BIN_NAME"),
    " [OPTIONS] -- COMMAND [ARGS...]"
);

#[derive(Debug, PartialEq)]
pub struct Config {
    pub command: Vec<OsString>,
}

impl Config {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Config, String> {
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--") => {
                    let command: Vec<OsString> = args.collect();
                    if command.is_empty() {
                        return Err("missing command after `--`".into());
                    }
                    return Ok(Config { command });
                }
                _ => return Err(format!("unknown option: {}", arg.display())),
            }
        }
        Err("missing `--` before the command".into())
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

        assert_eq!(config.command, os_str(&["prog", "--", "-x"]));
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
