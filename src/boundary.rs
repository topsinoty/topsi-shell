use crate::saved;
use crate::wit;
use crate::{Binding, Candidate, CompletionSource, Config, Effect, Message, Shell};
use topsi_core::Package;
use topsi_core::wit::{count, size};

pub struct Interpreter(Shell);

pub fn binding(value: wit::Binding) -> Binding {
    Binding {
        name: value.name,
        description: value.description,
        usage: value.usage,
        package: value.package,
        path: value.path,
        flags: value.flags.map(|pairs| pairs.into_iter().collect()),
        subcommands: value.subcommands.map(|pairs| pairs.into_iter().collect()),
        sources: value.sources,
    }
}

pub fn bound(value: Binding) -> wit::Binding {
    wit::Binding {
        name: value.name,
        description: value.description,
        usage: value.usage,
        package: value.package,
        path: value.path,
        flags: value.flags.map(|table| table.into_iter().collect()),
        subcommands: value.subcommands.map(|table| table.into_iter().collect()),
        sources: value.sources,
    }
}

pub fn source(value: wit::CompletionSource) -> CompletionSource {
    CompletionSource {
        command: value.command,
        source: value.source,
        description: value.description,
    }
}

pub fn sourced(value: CompletionSource) -> wit::CompletionSource {
    wit::CompletionSource {
        command: value.command,
        source: value.source,
        description: value.description,
    }
}

fn candidate(value: Candidate) -> wit::Candidate {
    wit::Candidate {
        value: value.value,
        description: value.description,
        start: count(value.start),
    }
}

fn message(value: wit::Message) -> Message {
    match value {
        wit::Message::Start => Message::Start,
        wit::Message::Data(data) => Message::Data { data },
        wit::Message::Interrupt => Message::Interrupt,
        wit::Message::Resize(wit::Size { columns, rows }) => Message::Resize { columns, rows },
        wit::Message::Execute(line) => Message::Execute { line },
        wit::Message::Complete(wit::Cursor { line, cursor }) => Message::Complete {
            line,
            cursor: size(cursor),
        },
        wit::Message::Suggest(prefix) => Message::Suggest { prefix },
        wit::Message::Bind(bindings) => Message::Bind {
            bindings: bindings.into_iter().map(binding).collect(),
        },
        wit::Message::Replied(wit::Replied { request, reply }) => Message::Replied {
            request,
            reply: reply.into(),
        },
        wit::Message::Failed(wit::Failed { request, error }) => Message::Failed { request, error },
    }
}

fn effect(value: Effect) -> wit::Effect {
    match value {
        Effect::Call { request, call } => wit::Effect::Call(wit::Request {
            request,
            call: call.into(),
        }),
        Effect::Stdout { text } => wit::Effect::Stdout(text),
        Effect::Stderr { text } => wit::Effect::Stderr(text),
        Effect::Ready => wit::Effect::Ready,
        Effect::Exit { code } => wit::Effect::Exit(code),
        Effect::Executed { status } => wit::Effect::Executed(status),
        Effect::Completed { candidates } => {
            wit::Effect::Completed(candidates.into_iter().map(candidate).collect())
        }
        Effect::Suggested { line } => wit::Effect::Suggested(line),
    }
}

impl Package for Interpreter {
    type Config = wit::Config;
    type Message = wit::Message;
    type Effect = wit::Effect;
    type State = wit::State;
    type Error = &'static str;

    fn new(config: wit::Config) -> Result<Self, Self::Error> {
        Shell::new(Config {
            cwd: config.cwd,
            env: config.env.into_iter().collect(),
            args: config.args,
            bindings: config.bindings.into_iter().map(binding).collect(),
            interactive: config.interactive,
        })
        .map(Self)
    }

    fn step(&mut self, value: wit::Message) -> Result<Vec<wit::Effect>, Self::Error> {
        Ok(self
            .0
            .step(message(value))?
            .into_iter()
            .map(effect)
            .collect())
    }

    fn save(&self) -> wit::State {
        saved::state(self.0.save())
    }

    fn restore(state: wit::State) -> Result<Self, Self::Error> {
        Shell::restore(saved::restored(state)).map(Self)
    }
}
