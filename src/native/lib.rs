mod command;
mod commands;
mod completion;
mod expand;
mod glob;
mod jobs;
mod line;
mod parser;
mod prompt;
mod run;
mod settings;
mod shell;
mod stages;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use topsi_core::journal::{Stop, Waiting};
use topsi_core::paths;
use topsi_core::system::{Call, Reply};
use tsify::Tsify;

pub use command::{CommandArguments, CommandOptions, CommandResult, ParsedCommand};
pub use shell::{Shell, State};

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn parse_command(
    options: tsify::Ts<CommandOptions>,
    arguments: tsify::Ts<CommandArguments>,
) -> Result<tsify::Ts<ParsedCommand>, wasm_bindgen::JsError> {
    let options = options.to_rust()?;
    let arguments = arguments.to_rust()?;
    let parsed = command::parse(&arguments.parameters, &options)
        .map_err(|error| wasm_bindgen::JsError::new(&error))?;
    Ok(tsify::Tsify::into_ts(&parsed)?)
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn run_command(
    name: String,
    arguments: tsify::Ts<CommandArguments>,
    cwd: String,
) -> Result<tsify::Ts<CommandResult>, wasm_bindgen::JsError> {
    let arguments = arguments.to_rust()?;
    let result = command::execute(&name, &arguments.parameters, &cwd)
        .map_err(|error| wasm_bindgen::JsError::new(&error))?;
    Ok(tsify::Tsify::into_ts(&result)?)
}

type Table = IndexMap<String, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct Binding {
    pub name: String,
    pub description: String,
    pub usage: String,
    pub package: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[tsify(optional)]
    pub graphical: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[tsify(optional, type = "Record<string, string>")]
    pub flags: Option<Table>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[tsify(optional, type = "Record<string, string>")]
    pub subcommands: Option<Table>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[tsify(optional)]
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct Candidate {
    pub value: String,
    pub description: String,
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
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

    pub fn expand_home(&self, path: &str) -> String {
        paths::expand_home(path, self.home())
    }

    pub fn resolve(&self, path: &str) -> Halted<String> {
        Ok(paths::resolve(path, self.cwd, self.home())?)
    }
}

#[derive(Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct Config {
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    #[tsify(optional)]
    pub args: Vec<String>,
    pub bindings: Vec<Binding>,
    #[serde(default)]
    #[tsify(optional)]
    pub interactive: bool,
}

#[derive(Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    Start,
    Data { data: String },
    Interrupt,
    Resize { columns: u32, rows: u32 },
    Execute { line: String },
    Complete { line: String, cursor: usize },
    Suggest { prefix: String },
    Locate { name: String },
    Replied { request: u32, reply: Reply },
    Failed { request: u32, error: String },
}

#[derive(Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(hashmap_as_object)]
pub enum Effect {
    Call {
        request: u32,
        call: Call,
    },
    Stdout {
        text: String,
    },
    Stderr {
        text: String,
    },
    Ready,
    Exit {
        code: i32,
    },
    Executed {
        status: i32,
    },
    Completed {
        candidates: Vec<Candidate>,
    },
    Suggested {
        line: String,
    },
    Located {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[tsify(optional)]
        binding: Option<Box<Binding>>,
        manual: String,
    },
}

topsi_core::export!(Shell);

#[cfg(test)]
mod tests;
