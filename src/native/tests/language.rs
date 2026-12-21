use super::{HOME, System};
use crate::Scope;
use crate::expand::expand_words;
use crate::parser::{Operator, parse_line};
use std::collections::BTreeMap;
use topsi_core::journal::Journal;

fn expand(system: &mut System, line: &str) -> Vec<String> {
    let env = BTreeMap::from([
        ("HOME".to_string(), HOME.to_string()),
        ("VALUE".to_string(), "a; echo injected && *".to_string()),
    ]);
    let scope = Scope {
        cwd: HOME,
        env: &env,
    };
    let words = parse_line(line, false).unwrap().remove(0).words;
    let mut journal = Journal::default();
    loop {
        match expand_words(&mut journal, &words, scope) {
            Ok(words) => return words,
            Err(crate::Halt::Missing) => {
                for (request, call) in journal.requests() {
                    match system.answer(request, &call) {
                        Some(crate::Message::Replied { reply, .. }) => {
                            journal.settle(request, topsi_core::journal::Outcome::Replied(reply));
                        }
                        Some(crate::Message::Failed { error, .. }) => {
                            journal.settle(request, topsi_core::journal::Outcome::Failed(error));
                        }
                        _ => panic!("unanswered"),
                    }
                }
            }
            Err(error) => panic!("{error:?}"),
        }
    }
}

fn files() -> System {
    System::new(&[
        ("/home/visitor/files/first.md", "one"),
        ("/home/visitor/files/second.md", "two"),
        ("/home/visitor/files/.hidden.md", "hidden"),
        ("/home/visitor/files/else.txt", "other"),
    ])
}

#[test]
fn variables_and_quoted_metacharacters_stay_data() {
    let words = expand(
        &mut files(),
        r#"echo "$VALUE" '$VALUE' '' a"b"c ${HOME}/file ~ '$HOME' "*""#,
    );
    let expected = [
        "echo",
        "a; echo injected && *",
        "$VALUE",
        "",
        "abc",
        "/home/visitor/file",
        HOME,
        "$HOME",
        "*",
    ];
    assert_eq!(words, expected);
}

#[test]
fn operators_compose_commands_without_reparsing_arguments() {
    let steps = parse_line("bad && echo skipped ||echo 'a||b';echo ok;", false).unwrap();
    let afters: Vec<Operator> = steps.iter().map(|step| step.after).collect();
    assert_eq!(
        afters,
        [Operator::Then, Operator::And, Operator::Or, Operator::Then]
    );
    assert_eq!(
        parse_line("a | b", false).unwrap_err(),
        "Pipes are not supported. Use grep -c or grep -l."
    );
    for line in [
        "echo x > y",
        "echo x &",
        ";x",
        "a &&",
        "echo ${",
        "echo 'bad",
        "a ||;b",
        "echo $(date)",
    ] {
        assert!(parse_line(line, false).is_err(), "{line}");
    }
}

#[test]
fn glob_expansion_walks_the_filesystem_with_quote_and_dotfile_semantics() {
    let words = expand(
        &mut files(),
        "ls files/*.md files/[sf]*.md fi?es/*.txt files/nothing* 'files/*.md' files/.*",
    );
    let expected = [
        "ls",
        "files/first.md",
        "files/second.md",
        "files/first.md",
        "files/second.md",
        "files/else.txt",
        "files/nothing*",
        "files/*.md",
        "files/.hidden.md",
    ];
    assert_eq!(words, expected);
}
