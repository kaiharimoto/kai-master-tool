//! A command's arguments, read strictly.
//!
//! Each command names every option it takes, and anything else on the line is refused. A gate that passes over what
//! it does not know runs on less than it was asked to: `parity --fresh=<folder>` was once read as no option at all,
//! compared nothing fresh and said all was well.

use std::collections::BTreeMap;

/// What follows an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// Nothing: the option is there or it is not.
    Nothing,
    /// One value, as `--name value` or `--name=value`.
    One,
    /// One value or more, up to the next option.
    Several,
}

/// A command's arguments: each option it was given, once.
#[derive(Debug)]
pub struct Args {
    given: BTreeMap<&'static str, Vec<String>>,
}

impl Args {
    /// Reads `args` for `command`, which takes `options` and nothing else.
    ///
    /// # Errors
    ///
    /// An argument the command does not take, an option twice, a value missing or empty, or a value on an option
    /// that takes none.
    pub fn read(command: &str, args: &[String], options: &[(&'static str, Takes)]) -> Result<Self, String> {
        let mut given: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
        let mut rest = args.iter().peekable();
        while let Some(arg) = rest.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };
            let Some((option, takes)) = options.iter().find(|(option, _)| *option == name) else {
                return Err(format!("{command}: {arg:?} is not an argument it takes ({})", list(options)));
            };
            if given.contains_key(option) {
                return Err(format!("{command}: {option} is given twice"));
            }
            let mut values = Vec::new();
            match takes {
                Takes::Nothing => {
                    if inline.is_some() {
                        return Err(format!("{command}: {option} takes no value"));
                    }
                }
                Takes::One => {
                    let value = match inline {
                        Some(value) => Some(value),
                        None => rest.next_if(|next| !next.starts_with("--")).cloned(),
                    };
                    values.push(value.ok_or_else(|| format!("{command}: {option} needs a value"))?);
                }
                Takes::Several => {
                    values.extend(inline);
                    while let Some(value) = rest.next_if(|next| !next.starts_with("--")) {
                        values.push(value.clone());
                    }
                    if values.is_empty() {
                        return Err(format!("{command}: {option} needs a value"));
                    }
                }
            }
            if values.iter().any(String::is_empty) {
                return Err(format!("{command}: {option} is given an empty value"));
            }
            given.insert(option, values);
        }
        Ok(Self { given })
    }

    /// Whether `option` was given.
    #[must_use]
    pub fn has(&self, option: &str) -> bool {
        self.given.contains_key(option)
    }

    /// The value of an option that takes one.
    #[must_use]
    pub fn one(&self, option: &str) -> Option<&str> {
        self.given.get(option).and_then(|values| values.first()).map(String::as_str)
    }

    /// The values of an option that takes several.
    #[must_use]
    pub fn several(&self, option: &str) -> Option<&[String]> {
        self.given.get(option).map(Vec::as_slice)
    }

    /// Refuses `option` when `with` was not given: an option that only says how another one works is a mistake
    /// alone, and passing over it would run the command without what was asked.
    ///
    /// # Errors
    ///
    /// When `option` is there and `with` is not.
    pub fn only_with(&self, command: &str, option: &str, with: &str) -> Result<(), String> {
        if self.has(option) && !self.has(with) {
            return Err(format!("{command}: {option} says how {with} works, and {with} is not given"));
        }
        Ok(())
    }
}

fn list(options: &[(&'static str, Takes)]) -> String {
    if options.is_empty() {
        return "it takes none".to_string();
    }
    let names: Vec<&str> = options.iter().map(|(option, _)| *option).collect();
    format!("it takes {}", names.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: &[(&str, Takes)] = &[
        ("--fresh", Takes::One),
        ("--controls", Takes::Nothing),
        ("--rank", Takes::Several),
        ("--report", Takes::One),
    ];

    fn read(line: &[&str]) -> Result<Args, String> {
        let args: Vec<String> = line.iter().map(ToString::to_string).collect();
        Args::read("parity", &args, OPTIONS)
    }

    #[test]
    fn a_value_is_read_both_ways() {
        for line in [&["--fresh", "out"][..], &["--fresh=out"]] {
            let args = read(line).expect("read");
            assert_eq!(args.one("--fresh"), Some("out"), "{line:?}");
            assert!(args.has("--fresh") && !args.has("--controls"));
        }
        let args = read(&["--controls", "--rank", "a.json", "b.json", "--fresh", "out"]).expect("read");
        assert!(args.has("--controls"));
        assert_eq!(args.several("--rank"), Some(&["a.json".to_string(), "b.json".to_string()][..]));
        assert_eq!(args.one("--fresh"), Some("out"));
        assert_eq!(read(&["--rank=a.json", "b.json"]).expect("read").several("--rank").map(<[String]>::len), Some(2));
        assert!(read(&[]).expect("nothing is a line too").one("--fresh").is_none());
    }

    #[test]
    fn what_a_command_does_not_take_is_refused_and_said() {
        for (line, said) in [
            (&["--frehs", "out"][..], "\"--frehs\" is not an argument it takes"),
            (&["--frehs=out"], "\"--frehs=out\" is not an argument it takes"),
            (&["out"], "\"out\" is not an argument it takes"),
            (&["--fresh", "out", "more"], "\"more\" is not an argument it takes"),
            (&["-fresh", "out"], "\"-fresh\" is not an argument it takes"),
            (&["--fresh"], "--fresh needs a value"),
            (&["--fresh", "--controls"], "--fresh needs a value"),
            (&["--fresh="], "--fresh is given an empty value"),
            (&["--fresh", ""], "--fresh is given an empty value"),
            (&["--fresh", "a", "--fresh", "b"], "--fresh is given twice"),
            (&["--fresh=a", "--fresh=a"], "--fresh is given twice"),
            (&["--controls=yes"], "--controls takes no value"),
            (&["--controls", "yes"], "\"yes\" is not an argument it takes"),
            (&["--rank"], "--rank needs a value"),
            (&["--rank", "--controls"], "--rank needs a value"),
        ] {
            let why = read(line).expect_err(&format!("{line:?} is read"));
            assert!(why.starts_with("parity: ") && why.contains(said), "{line:?}: {why}");
        }
        let args: Vec<String> = vec!["--fresh".to_string()];
        let why = Args::read("deps", &args, &[]).expect_err("deps takes nothing");
        assert!(why.contains("it takes none"), "{why}");
    }

    #[test]
    fn an_option_that_serves_another_is_refused_alone() {
        let args = read(&["--report", "r.json"]).expect("read");
        let why = args.only_with("specimen", "--report", "--fresh").expect_err("alone");
        assert!(why.contains("--report says how --fresh works"), "{why}");
        assert!(
            read(&["--report", "r.json", "--fresh", "f"]).expect("read").only_with("x", "--report", "--fresh").is_ok()
        );
        assert!(read(&[]).expect("read").only_with("x", "--report", "--fresh").is_ok());
    }
}
