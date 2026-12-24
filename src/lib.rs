mod boundary;
mod commands;
mod completion;
mod expand;
mod glob;
mod jobs;
mod line;
mod parser;
mod prompt;
mod run;
mod saved;
mod settings;
mod shell;
mod stages;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use topsi_core::journal::{Stop, Waiting};
use topsi_core::paths;
use topsi_core::system::{Call, Reply};

pub use shell::{Shell, State};

type Table = IndexMap<String, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub name: String,
    pub description: String,
    pub usage: String,
    pub package: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subcommands: Option<Table>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub value: String,
    pub description: String,
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletionSource {
    pub command: String,
    pub source: String,
    pub description: String,
}

#[derive(Debug, PartialEq)]
pub enum Halt {
    Missing,
    Usage(String),
    Failed(String),
}

impl From<Stop> for Halt {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Missing => Self::Missing,
            Stop::Failed(error) => Self::Failed(error),
        }
    }
}

impl From<&'static str> for Halt {
    fn from(error: &'static str) -> Self {
        Self::Failed(error.into())
    }
}

impl Waiting for Halt {
    fn waiting(&self) -> bool {
        *self == Self::Missing
    }
}

pub type Halted<T> = Result<T, Halt>;

pub fn usage<T>(message: &str) -> Halted<T> {
    Err(Halt::Usage(message.into()))
}

#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub cwd: &'a str,
    pub env: &'a BTreeMap<String, String>,
}

impl Scope<'_> {
    pub fn home(&self) -> &str {
        self.env.get("HOME").map_or("/", String::as_str)
    }

    pub fn place(&self, name: &str, file: &str) -> Option<String> {
        self.env.get(name).map(|folder| format!("{folder}/{file}"))
    }

    pub fn expand_home(&self, path: &str) -> String {
        paths::expand_home(path, self.home())
    }

    pub fn resolve(&self, path: &str) -> Halted<String> {
        Ok(paths::resolve(path, self.cwd, self.home())?)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub args: Vec<String>,
    pub bindings: Vec<Binding>,
    #[serde(default)]
    pub interactive: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    Start,
    Data { data: String },
    Interrupt,
    Resize { columns: u32, rows: u32 },
    Execute { line: String },
    Complete { line: String, cursor: usize },
    Suggest { prefix: String },
    Bind { bindings: Vec<Binding> },
    Replied { request: u32, reply: Reply },
    Failed { request: u32, error: String },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    Call { request: u32, call: Call },
    Stdout { text: String },
    Stderr { text: String },
    Ready,
    Exit { code: i32 },
    Executed { status: i32 },
    Completed { candidates: Vec<Candidate> },
    Suggested { line: String },
}

wit_bindgen::generate!({
    path: ["../../os/share/interfaces/core@1.wit", "../../os/share/interfaces/shell@1.wit"],
    world: "topsi:shell/interpreter",
    with: { "topsi:core/types@1.0.0": topsi_core::wit::types },
    generate_all,
});

mod wit {
    pub use crate::exports::topsi::shell::shell::*;
}

pub use boundary::Interpreter;

topsi_core::component!(Interpreter, exports::topsi::shell::shell);
