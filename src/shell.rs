use crate::commands::{describe, locate};
use crate::line::{Editor, split_keys, suggest};
use crate::parser::Statement;
use crate::prompt::Prompt;
use crate::settings::Settings;
use crate::{Binding, Config, Effect, Message, Scope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use topsi_core::Package;
use topsi_core::journal::{Journal, Outcome};
use tsify::Tsify;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Editor,
    Caller,
    Args,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Begin,
    Statement,
    End,
}

#[derive(Clone, Debug, Serialize, Deserialize, Tsify)]
pub struct Run {
    pub line: String,
    pub origin: Origin,
    pub statements: Vec<Statement>,
    pub index: usize,
    pub stage: Stage,
    pub started: f64,
    pub aborted: bool,
    pub killed: bool,
}

impl Run {
    pub fn job(line: String, origin: Origin) -> Job {
        Job::Run(Self {
            line,
            origin,
            statements: vec![],
            index: 0,
            stage: Stage::Begin,
            started: 0.0,
            aborted: false,
            killed: false,
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Job {
    #[default]
    Idle,
    Load,
    Prompt,
    Complete {
        line: String,
        cursor: usize,
        origin: Origin,
    },
    Run(Run),
}

#[derive(Clone, Debug, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Key {
    Data(String),
    Cancel,
}

#[derive(Clone, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct State {
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    pub args: Vec<String>,
    pub bindings: Vec<Binding>,
    pub interactive: bool,
    pub settings: Settings,
    pub prompt: Prompt,
    pub status: i32,
    pub duration: f64,
    pub editor: Editor,
    pub queue: VecDeque<Key>,
    pub job: Job,
    pub journal: Journal,
    pub exited: bool,
}

pub struct Shell {
    pub state: State,
    pub out: Vec<Effect>,
}

impl State {
    pub fn scope(&self) -> Scope<'_> {
        Scope {
            cwd: &self.cwd,
            env: &self.env,
        }
    }
}

impl Shell {
    pub fn with_journal<T>(&mut self, task: impl FnOnce(&mut Journal, &State) -> T) -> T {
        let mut journal = std::mem::take(&mut self.state.journal);
        let result = task(&mut journal, &self.state);
        self.state.journal = journal;
        result
    }

    fn start(&mut self, job: Job) -> Result<(), &'static str> {
        if !matches!(self.state.job, Job::Idle) {
            return Err("BUSY");
        }
        self.state.job = job;
        self.advance();
        Ok(())
    }

    fn editing(&self) -> bool {
        matches!(&self.state.job, Job::Run(run) if run.origin == Origin::Editor)
    }

    fn receive(&mut self, message: Message) -> Result<(), &'static str> {
        let state = &mut self.state;
        match message {
            Message::Start => return self.start(Job::Load),
            Message::Data { data } => {
                if state.interactive && !self.editing() {
                    let keys = split_keys(&data).into_iter().map(Key::Data);
                    self.state.queue.extend(keys);
                }
            }
            Message::Interrupt => match &mut state.job {
                Job::Run(run) if run.origin == Origin::Editor || !state.interactive => {
                    run.aborted = true;
                }
                _ if state.interactive => state.queue.push_back(Key::Cancel),
                _ => {}
            },
            Message::Resize { columns, rows } => {
                state.env.insert("COLUMNS".into(), columns.to_string());
                state.env.insert("LINES".into(), rows.to_string());
            }
            Message::Execute { line } => return self.start(Run::job(line, Origin::Caller)),
            Message::Complete { line, cursor } => {
                let origin = Origin::Caller;
                return self.start(Job::Complete {
                    line,
                    cursor,
                    origin,
                });
            }
            Message::Suggest { prefix } => {
                let line = suggest(&state.settings.history, &prefix);
                self.out.push(Effect::Suggested { line });
            }
            Message::Bind { bindings } => {
                state.bindings = bindings;
                return Ok(());
            }
            Message::Locate { name } => {
                let binding = locate(&name, &state.bindings, state.scope())
                    .ok()
                    .flatten()
                    .map(Box::new);
                let manual = binding.as_deref().map(describe).unwrap_or_default();
                self.out.push(Effect::Located { binding, manual });
            }
            Message::Replied { request, reply } => {
                if !state.journal.settle(request, Outcome::Replied(reply)) {
                    return Ok(());
                }
            }
            Message::Failed { request, error } => {
                if !state.journal.settle(request, Outcome::Failed(error)) {
                    return Ok(());
                }
            }
        }
        self.advance();
        Ok(())
    }
}

impl Package for Shell {
    type Config = Config;
    type Message = Message;
    type Effect = Effect;
    type State = State;
    type Error = &'static str;

    fn new(config: Config) -> Result<Self, Self::Error> {
        Self::restore(State {
            cwd: config.cwd,
            env: config.env,
            args: config.args,
            bindings: config.bindings,
            interactive: config.interactive,
            settings: Settings::default(),
            prompt: Prompt::default(),
            status: 0,
            duration: 0.0,
            editor: Editor::default(),
            queue: VecDeque::new(),
            job: Job::Idle,
            journal: Journal::default(),
            exited: false,
        })
    }

    fn step(&mut self, message: Message) -> Result<Vec<Effect>, Self::Error> {
        if !self.state.exited {
            self.receive(message)?;
        }
        Ok(std::mem::take(&mut self.out))
    }

    fn save(&self) -> State {
        self.state.clone()
    }

    fn restore(state: State) -> Result<Self, Self::Error> {
        Ok(Self { state, out: vec![] })
    }
}
