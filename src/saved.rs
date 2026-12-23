use crate::boundary::{binding, bound, source, sourced};
use crate::line::Editor;
use crate::parser::{Operator, Piece, Quoting, Statement, Word};
use crate::prompt::{Prompt, Setting};
use crate::settings::Settings;
use crate::shell::{Job, Key, Origin, Run, Stage, State};
use crate::wit;
use topsi_core::wit::{count, size};

fn word(value: Word) -> wit::Word {
    wit::Word {
        start: count(value.start),
        pieces: value
            .pieces
            .into_iter()
            .map(|piece| wit::Piece {
                kind: match piece.kind {
                    Quoting::Bare => wit::Quoting::Bare,
                    Quoting::Quoted => wit::Quoting::Quoted,
                    Quoting::Variable => wit::Quoting::Variable,
                },
                value: piece.value,
            })
            .collect(),
    }
}

fn worded(value: wit::Word) -> Word {
    Word {
        start: size(value.start),
        pieces: value
            .pieces
            .into_iter()
            .map(|piece| Piece {
                kind: match piece.kind {
                    wit::Quoting::Bare => Quoting::Bare,
                    wit::Quoting::Quoted => Quoting::Quoted,
                    wit::Quoting::Variable => Quoting::Variable,
                },
                value: piece.value,
            })
            .collect(),
    }
}

fn statement(value: Statement) -> wit::Statement {
    wit::Statement {
        after: match value.after {
            Operator::Then => wit::Operator::Then,
            Operator::And => wit::Operator::And,
            Operator::Or => wit::Operator::Or,
        },
        words: value.words.into_iter().map(word).collect(),
    }
}

fn stated(value: wit::Statement) -> Statement {
    Statement {
        after: match value.after {
            wit::Operator::Then => Operator::Then,
            wit::Operator::And => Operator::And,
            wit::Operator::Or => Operator::Or,
        },
        words: value.words.into_iter().map(worded).collect(),
    }
}

fn origin(value: Origin) -> wit::Origin {
    match value {
        Origin::Editor => wit::Origin::Editor,
        Origin::Caller => wit::Origin::Caller,
        Origin::Args => wit::Origin::Args,
    }
}

fn originated(value: wit::Origin) -> Origin {
    match value {
        wit::Origin::Editor => Origin::Editor,
        wit::Origin::Caller => Origin::Caller,
        wit::Origin::Args => Origin::Args,
    }
}

fn job(value: Job) -> wit::Job {
    match value {
        Job::Idle => wit::Job::Idle,
        Job::Load => wit::Job::Load,
        Job::Prompt => wit::Job::Prompt,
        Job::Complete {
            line,
            cursor,
            origin: from,
        } => wit::Job::Complete(wit::Complete {
            line,
            cursor: count(cursor),
            origin: origin(from),
        }),
        Job::Run(run) => wit::Job::Run(wit::Run {
            line: run.line,
            origin: origin(run.origin),
            statements: run.statements.into_iter().map(statement).collect(),
            index: count(run.index),
            stage: match run.stage {
                Stage::Begin => wit::Stage::Begin,
                Stage::Statement => wit::Stage::Statement,
                Stage::End => wit::Stage::End,
            },
            started: run.started,
            aborted: run.aborted,
            killed: run.killed,
        }),
    }
}

fn jobbed(value: wit::Job) -> Job {
    match value {
        wit::Job::Idle => Job::Idle,
        wit::Job::Load => Job::Load,
        wit::Job::Prompt => Job::Prompt,
        wit::Job::Complete(complete) => Job::Complete {
            line: complete.line,
            cursor: size(complete.cursor),
            origin: originated(complete.origin),
        },
        wit::Job::Run(run) => Job::Run(Run {
            line: run.line,
            origin: originated(run.origin),
            statements: run.statements.into_iter().map(stated).collect(),
            index: size(run.index),
            stage: match run.stage {
                wit::Stage::Begin => Stage::Begin,
                wit::Stage::Statement => Stage::Statement,
                wit::Stage::End => Stage::End,
            },
            started: run.started,
            aborted: run.aborted,
            killed: run.killed,
        }),
    }
}

fn setting(value: Setting) -> wit::Setting {
    match value {
        Setting::Flag(flag) => wit::Setting::Flag(flag),
        Setting::Number(number) => wit::Setting::Number(number),
        Setting::Text(text) => wit::Setting::Text(text),
    }
}

fn set(value: wit::Setting) -> Setting {
    match value {
        wit::Setting::Flag(flag) => Setting::Flag(flag),
        wit::Setting::Number(number) => Setting::Number(number),
        wit::Setting::Text(text) => Setting::Text(text),
    }
}

pub fn state(value: State) -> wit::State {
    wit::State {
        cwd: value.cwd,
        env: value.env.into_iter().collect(),
        args: value.args,
        bindings: value.bindings.into_iter().map(bound).collect(),
        interactive: value.interactive,
        settings: wit::Settings {
            aliases: value
                .settings
                .aliases
                .into_iter()
                .map(|(name, words)| (name, words.into_iter().map(word).collect()))
                .collect(),
            history: value.settings.history,
            completions: value
                .settings
                .completions
                .into_iter()
                .map(sourced)
                .collect(),
            save_history: value.settings.save_history,
        },
        prompt: wit::Prompt {
            settings: value
                .prompt
                .settings
                .into_iter()
                .map(|(name, value)| (name, setting(value)))
                .collect(),
            warning: value.prompt.warning,
        },
        status: value.status,
        duration: value.duration,
        editor: wit::Editor {
            line: value.editor.line,
            cursor: count(value.editor.cursor),
            browse: value.editor.browse.map(count),
            draft: value.editor.draft,
            prompt: value.editor.prompt,
        },
        queue: value
            .queue
            .into_iter()
            .map(|key| match key {
                Key::Data(data) => wit::Key::Data(data),
                Key::Cancel => wit::Key::Cancel,
            })
            .collect(),
        job: job(value.job),
        journal: value.journal.into(),
        exited: value.exited,
    }
}

pub fn restored(value: wit::State) -> State {
    State {
        cwd: value.cwd,
        env: value.env.into_iter().collect(),
        args: value.args,
        bindings: value.bindings.into_iter().map(binding).collect(),
        interactive: value.interactive,
        settings: Settings {
            aliases: value
                .settings
                .aliases
                .into_iter()
                .map(|(name, words)| (name, words.into_iter().map(worded).collect()))
                .collect(),
            history: value.settings.history,
            completions: value.settings.completions.into_iter().map(source).collect(),
            save_history: value.settings.save_history,
        },
        prompt: Prompt {
            settings: value
                .prompt
                .settings
                .into_iter()
                .map(|(name, value)| (name, set(value)))
                .collect(),
            warning: value.prompt.warning,
        },
        status: value.status,
        duration: value.duration,
        editor: Editor {
            line: value.editor.line,
            cursor: size(value.editor.cursor),
            browse: value.editor.browse.map(size),
            draft: value.editor.draft,
            prompt: value.editor.prompt,
        },
        queue: value
            .queue
            .into_iter()
            .map(|key| match key {
                wit::Key::Data(data) => Key::Data(data),
                wit::Key::Cancel => Key::Cancel,
            })
            .collect(),
        job: jobbed(value.job),
        journal: value.journal.into(),
        exited: value.exited,
    }
}

#[cfg(test)]
mod tests {
    use super::{restored, state};
    use crate::{Config, Message, Shell};
    use topsi_core::Package;

    #[test]
    fn state_survives_the_interface() {
        let mut shell = Shell::new(Config {
            cwd: "/home/visitor".into(),
            env: [("HOME".to_owned(), "/home/visitor".to_owned())].into(),
            args: vec![],
            bindings: vec![],
            interactive: true,
        })
        .unwrap_or_else(|error| panic!("{error}"));
        for message in [
            Message::Start,
            Message::Data {
                data: "echo \"a $HOME\" && ls x || cd /; pwd\r".into(),
            },
        ] {
            shell
                .step(message)
                .unwrap_or_else(|error| panic!("{error}"));
        }
        let saved = shell.save();
        let json = |value| serde_json::to_string(&value).unwrap_or_else(|error| panic!("{error}"));
        let before = json(saved.clone());
        assert!(before.contains("shell.toml") && before.contains("{\"data\":\"p\"}"));
        assert_eq!(json(restored(state(saved))), before);
    }
}
