use crate::commands::{completion, help, locate};
use crate::expand::expand_words;
use crate::parser::{Statement, word_text};
use crate::settings::Settings;
use crate::{Binding, CompletionSource, Halt, Halted, Scope, usage};
use topsi_core::journal::Journal;
use topsi_core::system::{Call, Reply};

pub enum Change {
    None,
    Cwd(String),
    Completion(CompletionSource),
    Exit,
}

pub struct Outcome {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
    pub change: Change,
}

fn done(status: i32) -> Outcome {
    Outcome {
        status,
        stdout: String::new(),
        stderr: String::new(),
        change: Change::None,
    }
}

fn changed(change: Change) -> Halted<Outcome> {
    Ok(Outcome { change, ..done(0) })
}

fn builtin(
    journal: &mut Journal,
    name: &str,
    parameters: &[String],
    scope: Scope,
    bindings: &[Binding],
) -> Halted<Outcome> {
    let first = parameters.first().map(String::as_str);
    match name {
        "cd" => {
            if parameters.len() > 1 {
                return usage("Use cd [folder].");
            }
            let path = match first {
                Some(first) => scope.resolve(first)?,
                None => scope.expand_home("~"),
            };
            match journal.fetch(Call::Chdir { path })? {
                Reply::Cwd(cwd) => changed(Change::Cwd(cwd)),
                _ => Err(Halt::Failed("UNEXPECTED_REPLY".into())),
            }
        }
        "clear" => Ok(Outcome {
            stdout: "\u{1b}[2J".into(),
            ..done(0)
        }),
        "complete" => changed(Change::Completion(completion(parameters)?)),
        "help" => Ok(Outcome {
            stdout: help(bindings, first, scope)?,
            ..done(0)
        }),
        "exit" => changed(Change::Exit),
        "logout" => {
            journal.fetch(Call::Logout)?;
            Ok(done(0))
        }
        _ => usage("Type help for available commands."),
    }
}

pub fn statement(
    journal: &mut Journal,
    step: &Statement,
    scope: Scope,
    settings: &Settings,
    bindings: &[Binding],
) -> Halted<Outcome> {
    let name = step
        .words
        .first()
        .map(|first| word_text(first, scope.env))
        .unwrap_or_default();
    let words = match settings.aliases.get(&name) {
        Some(alias) => [alias.as_slice(), &step.words[1..]].concat(),
        None => step.words.clone(),
    };
    let expanded = expand_words(journal, &words, scope)?;
    let Some((name, parameters)) = expanded.split_first().filter(|(name, _)| !name.is_empty())
    else {
        return Ok(done(0));
    };
    let Some(command) = locate(name, bindings, scope)? else {
        let exists = name.contains('/') && journal.stat(&scope.resolve(name)?)?.is_some();
        let (status, reason) = if exists {
            (126, "not executable")
        } else {
            (127, "command not found")
        };
        return Ok(Outcome {
            stderr: format!("{name}: {reason}. Type help to list commands.\n"),
            ..done(status)
        });
    };
    if command.path.starts_with("builtin:") {
        return builtin(journal, name, parameters, scope, bindings);
    }
    let spawn = Call::Spawn {
        path: command.path.clone(),
        args: parameters.to_vec(),
        cwd: scope.cwd.into(),
        env: scope.env.clone(),
        graphical: command.graphical,
    };
    let Reply::Spawned { pid, ready } = journal.fetch(spawn)? else {
        return Err(Halt::Failed("UNEXPECTED_REPLY".into()));
    };
    if command.graphical {
        return Ok(done(if ready == Some(true) { 0 } else { 1 }));
    }
    match journal.fetch(Call::Wait { pid })? {
        Reply::Exited { code } => Ok(done(code)),
        _ => Err(Halt::Failed("UNEXPECTED_REPLY".into())),
    }
}

pub fn foreground(journal: &Journal) -> Option<u32> {
    journal
        .find(|call, _| {
            matches!(
                call,
                Call::Spawn {
                    graphical: false,
                    ..
                }
            )
        })
        .and_then(|(_, outcome)| match outcome {
            topsi_core::journal::Outcome::Replied(Reply::Spawned { pid, .. }) => Some(*pid),
            _ => None,
        })
}
