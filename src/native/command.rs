use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tsify::Tsify;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct CommandOptions {
    pub usage: String,
    #[serde(default)]
    #[tsify(optional)]
    pub count: Option<(usize, usize)>,
    #[serde(default)]
    #[tsify(optional)]
    pub flags: Option<BTreeMap<String, String>>,
    #[serde(default)]
    #[tsify(optional)]
    pub subcommands: Option<BTreeMap<String, String>>,
    #[serde(default)]
    #[tsify(optional)]
    pub values: Option<Vec<String>>,
    #[serde(default)]
    #[tsify(optional)]
    pub exclusive: Option<Vec<String>>,
    #[serde(default)]
    #[tsify(optional)]
    pub literal: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct CommandArguments {
    pub parameters: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct ParsedCommand {
    pub parameters: Vec<String>,
    pub flags: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct CommandResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn execute(name: &str, parameters: &[String], cwd: &str) -> Result<CommandResult, String> {
    let stdout = match name {
        "echo" => format!("{}\n", parameters.join(" ")),
        "pwd" if parameters.is_empty() => format!("{cwd}\n"),
        "pwd" => return Err("Use pwd".into()),
        _ => return Err("UNKNOWN_COMMAND".into()),
    };
    Ok(CommandResult {
        code: 0,
        stdout,
        stderr: String::new(),
    })
}

fn usage(spec: &CommandOptions) -> String {
    format!("Use {}", spec.usage)
}

fn positional(word: &str) -> bool {
    let number = word.trim();
    let numeric = number.is_empty()
        || number.parse::<f64>().is_ok_and(f64::is_finite)
        || [
            ("0x", 16),
            ("0X", 16),
            ("0b", 2),
            ("0B", 2),
            ("0o", 8),
            ("0O", 8),
        ]
        .iter()
        .any(|(prefix, radix)| {
            number
                .strip_prefix(prefix)
                .is_some_and(|digits| u64::from_str_radix(digits, *radix).is_ok())
        });
    word == "-" || !word.starts_with('-') || numeric
}

pub fn parse(parameters: &[String], spec: &CommandOptions) -> Result<ParsedCommand, String> {
    let mut rest = parameters.iter();
    let mut words = Vec::new();
    let mut flags = BTreeMap::new();
    let mut literal = spec.literal;

    while let Some(word) = rest.next() {
        if literal || positional(word) {
            words.push(word.clone());
        } else if word == "--" {
            literal = true;
        } else {
            let names: Vec<String> = if word.starts_with("--") {
                vec![word.clone()]
            } else {
                word.chars().skip(1).map(|key| format!("-{key}")).collect()
            };
            for name in names {
                if !spec
                    .flags
                    .as_ref()
                    .is_some_and(|known| known.contains_key(&name))
                    || flags.contains_key(&name)
                {
                    return Err(usage(spec));
                }
                let value = if spec
                    .values
                    .as_ref()
                    .is_some_and(|values| values.contains(&name))
                {
                    let value = rest.next().ok_or_else(|| usage(spec))?;
                    if value.starts_with('-') {
                        return Err(usage(spec));
                    }
                    value.clone()
                } else {
                    String::new()
                };
                flags.insert(name, value);
            }
        }
    }

    let (minimum, maximum) = spec.count.unwrap_or((0, 0));
    let valid_count = words.len() >= minimum && words.len() <= maximum;
    let valid_command = spec.subcommands.as_ref().is_none_or(|commands| {
        words
            .first()
            .is_some_and(|command| commands.contains_key(command))
    });
    let exclusive = spec.exclusive.as_ref().is_none_or(|items| {
        items
            .iter()
            .filter(|item| flags.contains_key(*item))
            .count()
            <= 1
    });
    if !valid_count || !valid_command || !exclusive {
        return Err(usage(spec));
    }
    Ok(ParsedCommand {
        parameters: words,
        flags,
    })
}

#[cfg(test)]
mod tests {
    use super::{CommandOptions, execute, parse};
    use std::collections::BTreeMap;

    fn spec() -> CommandOptions {
        CommandOptions {
            usage: "tool [options] file".into(),
            count: Some((1, 4)),
            flags: Some(BTreeMap::from([
                ("-a".into(), "A".into()),
                ("--base".into(), "Base".into()),
            ])),
            subcommands: None,
            values: Some(vec!["--base".into()]),
            exclusive: Some(vec!["-a".into(), "--base".into()]),
            literal: false,
        }
    }

    #[test]
    fn parses_short_groups_and_long_values() {
        let parsed = parse(
            &["-a".into(), "--base".into(), "7".into(), "file".into()],
            &spec(),
        );
        assert_eq!(parsed.unwrap_err(), "Use tool [options] file");
        let parsed = parse(&["--base".into(), "7".into(), "file".into()], &spec()).unwrap();
        assert_eq!(parsed.parameters, vec!["file"]);
        assert_eq!(parsed.flags["--base"], "7");
    }

    #[test]
    fn keeps_numbers_and_delimited_words_positional() {
        let parsed = parse(
            &["-3".into(), "0x10".into(), "--".into(), "--word".into()],
            &spec(),
        )
        .unwrap();
        assert_eq!(parsed.parameters, vec!["-3", "0x10", "--word"]);
    }

    #[test]
    fn executes_echo_and_pwd_without_host_policy() {
        assert_eq!(
            execute("echo", &["hello".into(), "world".into()], "/home/visitor")
                .unwrap()
                .stdout,
            "hello world\n"
        );
        assert_eq!(
            execute("pwd", &[], "/home/visitor").unwrap().stdout,
            "/home/visitor\n"
        );
        assert_eq!(
            execute("pwd", &["extra".into()], "/").unwrap_err(),
            "Use pwd"
        );
    }
}
