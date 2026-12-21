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
fn executes_echo_pwd_and_file_text_commands() {
    let echo = execute(&CommandInput {
        name: "echo".into(),
        arguments: vec!["hello".into(), "world".into()],
        cwd: "/home/visitor".into(),
        ..CommandInput::default()
    })
    .unwrap();
    assert_eq!(echo.stdout, "hello world\n");
    let pwd = execute(&CommandInput {
        name: "pwd".into(),
        cwd: "/home/visitor".into(),
        ..CommandInput::default()
    })
    .unwrap();
    assert_eq!(pwd.stdout, "/home/visitor\n");
    let count = execute(&CommandInput {
        name: "wc".into(),
        files: vec![CommandFile {
            text: "one two\n".into(),
            size: 8,
        }],
        ..CommandInput::default()
    })
    .unwrap();
    assert_eq!(count.stdout, "1 2 8\n");
    let head = execute(&CommandInput {
        name: "head".into(),
        flags: BTreeMap::from([("-n".into(), "2".into())]),
        files: vec![CommandFile {
            text: "one\ntwo\nthree\n".into(),
            size: 14,
        }],
        ..CommandInput::default()
    })
    .unwrap();
    assert_eq!(head.stdout, "one\ntwo\n");
    let cat = execute(&CommandInput {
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
    assert_eq!(cat.stdout, "one\ntwo\n");
}
