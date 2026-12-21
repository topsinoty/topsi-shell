mod format;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use topsi_core::system::Workspace;
use tsify::Tsify;

pub use format::render;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(untagged)]
pub enum Setting {
    Flag(bool),
    Number(u64),
    Text(String),
}

pub type Settings = BTreeMap<String, Setting>;

#[derive(Clone, Debug, Serialize, Deserialize, Tsify)]
pub struct Source {
    pub path: String,
    pub text: String,
}

pub struct State<'a> {
    pub cwd: &'a str,
    pub home: &'a str,
    pub status: i32,
    pub duration: f64,
    pub env: &'a BTreeMap<String, String>,
    pub time: Option<&'a str>,
    pub workspace: Option<&'a Workspace>,
}

pub const MODULES: [&str; 10] = [
    "directory",
    "changes",
    "release",
    "profile",
    "storage",
    "status",
    "duration",
    "account",
    "time",
    "character",
];

pub const ESCAPE: char = '\u{1b}';

fn defaults() -> Settings {
    let text = |value: &str| Setting::Text(value.into());
    Settings::from([
        (
            "format".into(),
            text("$directory$changes$status$duration$character"),
        ),
        ("right_format".into(), text("$release$storage")),
        ("directory.truncation_length".into(), Setting::Number(3)),
        ("changes.symbol".into(), text("✎")),
        ("duration.min_ms".into(), Setting::Number(2000)),
        ("character.success_symbol".into(), text("[$](green)")),
        ("character.error_symbol".into(), text("[$](red)")),
        ("time.disabled".into(), Setting::Flag(true)),
    ])
}

pub fn styled(value: &str) -> Result<String, String> {
    let separator = value.find("](").filter(|&index| index >= 1);
    let (Some(separator), true) = (separator, value.starts_with('[') && value.ends_with(')'))
    else {
        return Ok(value.into());
    };
    let code = match &value[separator + 2..value.len() - 1] {
        "green" => 32,
        "red" => 31,
        "blue" => 34,
        "yellow" => 33,
        "cyan" => 36,
        "magenta" => 35,
        "bold" => 1,
        "dim" => 2,
        _ => return Err("Unrecognized style".into()),
    };
    Ok(format!(
        "{ESCAPE}[{code}m{}{ESCAPE}[0m",
        &value[1..separator]
    ))
}

fn settings_line(text: &str, key: &str) -> usize {
    let part = key.rsplit('.').next().unwrap_or(key);
    text.lines()
        .position(|line| line.trim_start().starts_with(part))
        .map_or(1, |index| index + 1)
}

fn setting(value: &toml::Value) -> Option<Setting> {
    match value {
        toml::Value::Boolean(flag) => Some(Setting::Flag(*flag)),
        toml::Value::Integer(number) => u64::try_from(*number)
            .ok()
            .filter(|&number| number < 1 << 53)
            .map(Setting::Number),
        toml::Value::String(text) if text.chars().count() <= 512 && !text.contains(ESCAPE) => {
            Some(Setting::Text(text.clone()))
        }
        _ => None,
    }
}

fn set(
    settings: &mut Settings,
    file: &Source,
    key: String,
    value: &toml::Value,
) -> Result<(), String> {
    let invalid = || {
        format!(
            "{}:{} Invalid setting {key}",
            file.path,
            settings_line(&file.text, &key)
        )
    };
    let expected = defaults().remove(&key).ok_or_else(invalid)?;
    let value = setting(value)
        .filter(|value| std::mem::discriminant(value) == std::mem::discriminant(&expected))
        .ok_or_else(invalid)?;
    if let (Setting::Text(text), true) = (&value, key.starts_with("character.")) {
        styled(text).map_err(|error| format!("{}:1 {error}", file.path))?;
    }
    settings.insert(key, value);
    Ok(())
}

fn merge(settings: &mut Settings, file: &Source) -> Result<(), String> {
    let table: toml::Table = toml::from_str(&file.text).map_err(|error| {
        let line = error
            .span()
            .map_or(1, |span| file.text[..span.start].matches('\n').count() + 1);
        format!("{}:{line} {}", file.path, error.message())
    })?;
    for (key, value) in &table {
        match value {
            toml::Value::Table(module) if MODULES.contains(&key.as_str()) => {
                for (property, field) in module {
                    set(settings, file, format!("{key}.{property}"), field)?;
                }
            }
            _ => set(settings, file, key.clone(), value)?,
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, Tsify)]
#[tsify(hashmap_as_object)]
pub struct Prompt {
    #[tsify(type = "Record<string, Setting>")]
    pub settings: Settings,
    pub warning: String,
}

impl Default for Prompt {
    fn default() -> Self {
        Self {
            settings: defaults(),
            warning: String::new(),
        }
    }
}

impl Prompt {
    pub fn configure(&mut self, sources: &[Source]) -> Option<String> {
        let mut next = defaults();
        for file in sources {
            if let Err(message) = merge(&mut next, file) {
                let report = (message != self.warning).then(|| message.clone());
                self.warning = message;
                return report;
            }
        }
        self.settings = next;
        self.warning.clear();
        None
    }
}

#[cfg(test)]
mod tests;
