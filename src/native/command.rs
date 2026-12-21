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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct CommandFile {
    pub text: String,
    pub size: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct CommandInput {
    pub name: String,
    pub arguments: Vec<String>,
    pub cwd: String,
    pub flags: BTreeMap<String, String>,
    pub files: Vec<CommandFile>,
}

pub fn execute(input: &CommandInput) -> Result<CommandResult, String> {
    let first = input.files.first().map_or("", |file| file.text.as_str());
    let stdout = match input.name.as_str() {
        "echo" => format!("{}\n", input.arguments.join(" ")),
        "pwd" if input.arguments.is_empty() => format!("{}\n", input.cwd),
        "pwd" => return Err("Use pwd".into()),
        "cat" => input.files.iter().map(|file| file.text.as_str()).collect(),
        "head" => {
            let count = input
                .flags
                .get("-n")
                .map_or(Ok(10), |value| integer(value))?;
            let lines: Vec<&str> = first
                .strip_suffix('\n')
                .unwrap_or(first)
                .split('\n')
                .collect();
            if lines.len() <= count {
                first.into()
            } else {
                lines[..count]
                    .iter()
                    .map(|line| format!("{line}\n"))
                    .collect()
            }
        }
        "wc" => {
            let lines = first.bytes().filter(|byte| *byte == b'\n').count();
            if input.flags.contains_key("-l") {
                format!("{lines}\n")
            } else {
                let words = first.split_whitespace().count();
                let size = input.files.first().map_or(0, |file| file.size);
                format!("{lines} {words} {size}\n")
            }
        }
        _ => return Err("UNKNOWN_COMMAND".into()),
    };
    Ok(CommandResult {
        code: 0,
        stdout,
        stderr: String::new(),
    })
}

fn integer(value: &str) -> Result<usize, String> {
    let parsed = value
        .parse::<usize>()
        .map_err(|_| "INVALID_INTEGER".to_string())?;
    if parsed.to_string() != value {
        return Err("INVALID_INTEGER".into());
    }
    Ok(parsed)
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
    use super::{CommandFile, CommandInput, CommandOptions, execute, parse};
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
            execute(&CommandInput {
                name: "echo".into(),
                arguments: vec!["hello".into(), "world".into()],
                cwd: "/home/visitor".into(),
                ..CommandInput::default()
            })
            .unwrap()
            .stdout,
            "hello world\n"
        );
        assert_eq!(
            execute(&CommandInput {
                name: "pwd".into(),
                cwd: "/home/visitor".into(),
                ..CommandInput::default()
            })
            .unwrap()
            .stdout,
            "/home/visitor\n"
        );
        assert_eq!(
            execute(&CommandInput {
                name: "pwd".into(),
                arguments: vec!["extra".into()],
                ..CommandInput::default()
            })
            .unwrap_err(),
            "Use pwd"
        );
        let output = execute(&CommandInput {
            name: "wc".into(),
            files: vec![CommandFile {
                text: "one two\n".into(),
                size: 8,
            }],
            ..CommandInput::default()
        })
        .unwrap();
        assert_eq!(output.stdout, "1 2 8\n");
        let output = execute(&CommandInput {
            name: "head".into(),
            flags: BTreeMap::from([("-n".into(), "2".into())]),
            files: vec![CommandFile {
                text: "one\ntwo\nthree\n".into(),
                size: 14,
            }],
            ..CommandInput::default()
        })
        .unwrap();
        assert_eq!(output.stdout, "one\ntwo\n");
        let output = execute(&CommandInput {
            name: "cat".into(),
            files: vec![
                CommandFile {
                    text: "one\n".into(),
                    size: 4,
                },
                CommandFile {
                    text: "two\n".into(),
                    size: 4,
                },
            ],
            ..CommandInput::default()
        })
        .unwrap();
        assert_eq!(output.stdout, "one\ntwo\n");
    }
}
