use super::{HOME, System, drive, shell, text};
use crate::{Effect, Message};

fn executed(effects: &[Effect]) -> Option<i32> {
    effects.iter().find_map(|effect| match effect {
        Effect::Executed { status } => Some(*status),
        _ => None,
    })
}

fn settings() -> System {
    System::new(&[
        (
            "/etc/shell.toml",
            "[alias]\nsay = \"echo yes\"\n[env]\nVALUE = \"hi; echo wrong\"",
        ),
        (
            "/home/visitor/docs/data.json",
            "{\"person\":{\"name\":\"Fixture\"}}",
        ),
    ])
}

#[test]
fn the_shell_runs_commands_and_honors_short_circuit_and_usage_statuses() {
    let mut system = settings();
    let mut shell = shell(&mut system, false);
    let mut run = |system: &mut System, line: &str| {
        let effects = drive(&mut shell, system, Message::Execute { line: line.into() });
        (executed(&effects), text(&effects))
    };
    let (status, output) = run(
        &mut system,
        "missing && echo skipped || say \"$VALUE\"; /bin/echo done",
    );
    assert_eq!(status, Some(0));
    assert!(output.contains("missing: command not found"));
    let args: Vec<String> = system.spawned.iter().map(|args| args.join(" ")).collect();
    assert_eq!(
        args,
        ["/bin/echo.ts yes hi; echo wrong", "/bin/echo.ts done"]
    );
    assert_eq!(run(&mut system, "bad").0, Some(127));
    assert_eq!(run(&mut system, "echo hi > file").0, Some(2));
    assert_eq!(
        run(&mut system, "/home/visitor/docs/data.json").0,
        Some(126)
    );
}

#[test]
fn directories_completion_sources_and_ephemeral_history_are_per_session() {
    let mut system = settings();
    let mut first = shell(&mut system, false);
    let mut second = shell(&mut system, false);
    drive(
        &mut first,
        &mut system,
        Message::Execute {
            line: "cd docs".into(),
        },
    );
    assert_eq!(first.state.cwd, format!("{HOME}/docs"));
    assert_eq!(first.state.env["PWD"], format!("{HOME}/docs"));
    assert_eq!(second.state.cwd, HOME);
    let complete = |shell: &mut crate::Shell, system: &mut System, line: &str| {
        let effects = drive(
            shell,
            system,
            Message::Complete {
                line: line.into(),
                cursor: 7,
            },
        );
        match effects.as_slice() {
            [Effect::Completed { candidates }] => candidates
                .iter()
                .map(|c| c.value.clone())
                .collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(complete(&mut first, &mut system, "echo da"), ["data.json"]);
    drive(
        &mut first,
        &mut system,
        Message::Execute {
            line: "complete -c echo -a commands -d Programs".into(),
        },
    );
    assert_eq!(complete(&mut first, &mut system, "echo wa"), ["wait"]);
    assert!(complete(&mut second, &mut system, "echo wa").is_empty());
    let suggested = drive(
        &mut first,
        &mut system,
        Message::Suggest {
            prefix: "cd".into(),
        },
    );
    assert_eq!(
        suggested,
        [Effect::Suggested {
            line: "cd docs".into()
        }]
    );
    assert!(!system.files.contains_key(&format!("{HOME}/.history")));
}

#[test]
fn interrupt_kills_the_foreground_process_and_the_shell_keeps_running() {
    let mut system = settings();
    let mut shell = shell(&mut system, false);
    system.hold = true;
    assert!(
        executed(&drive(
            &mut shell,
            &mut system,
            Message::Execute {
                line: "wait; echo after".into()
            }
        ))
        .is_none()
    );
    drive(&mut shell, &mut system, Message::Interrupt);
    let (request, _) = system.held.remove(0);
    system.hold = false;
    let reply = Message::Replied {
        request,
        reply: topsi_core::system::Reply::Exited { code: 143 },
    };
    assert_eq!(executed(&drive(&mut shell, &mut system, reply)), Some(130));
    assert_eq!(system.spawned.len(), 1);
    let again = drive(
        &mut shell,
        &mut system,
        Message::Execute {
            line: "echo alive".into(),
        },
    );
    assert_eq!(executed(&again), Some(0));
}
