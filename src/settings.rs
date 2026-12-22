use crate::parser::{Word, parse_line};
use crate::{CompletionSource, Halted, Scope};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use topsi_core::journal::{Journal, gather};
use tsify::Tsify;

pub const HISTORY: &str = "~/.history";
pub const HISTORY_LIMIT: usize = 500;

#[derive(Clone, Debug, Default, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(hashmap_as_object)]
pub struct Settings {
    pub aliases: BTreeMap<String, Vec<Word>>,
    pub history: Vec<String>,
    pub completions: Vec<CompletionSource>,
    pub save_history: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    save_history: Option<bool>,
    #[serde(default)]
    env: IndexMap<String, String>,
    #[serde(default)]
    alias: IndexMap<String, String>,
    #[serde(default)]
    complete: Vec<CompletionSource>,
}

pub struct Loaded {
    pub settings: Settings,
    pub env: IndexMap<String, String>,
    pub problems: String,
}

pub fn sources(journal: &mut Journal, scope: Scope, name: &str) -> Halted<Vec<(String, String)>> {
    let paths = [
        format!("/etc/{name}.toml"),
        scope.expand_home(&format!("~/.config/{name}.toml")),
    ];
    let texts = gather(
        paths
            .iter()
            .map(|path| journal.optional_text(path))
            .collect::<Vec<_>>(),
    )?;
    Ok(paths
        .into_iter()
        .zip(texts)
        .filter_map(|(path, text)| text.map(|text| (path, text)))
        .collect())
}

type Aliases = Vec<(String, Vec<Word>)>;

fn read(text: &str) -> Result<(File, Aliases), String> {
    let file: File = toml::from_str(text).map_err(|error| error.message().to_string())?;
    let mut aliases = Vec::new();
    for (name, value) in &file.alias {
        match <[_; 1]>::try_from(parse_line(value, false)?) {
            Ok([statement]) => aliases.push((name.clone(), statement.words)),
            Err(_) => return Err(format!("Invalid alias {name}. Use a single command.")),
        }
    }
    Ok((file, aliases))
}

pub fn load(journal: &mut Journal, scope: Scope) -> Halted<Loaded> {
    let mut loaded = Loaded {
        settings: Settings::default(),
        env: IndexMap::new(),
        problems: String::new(),
    };
    for (path, text) in sources(journal, scope, "shell")? {
        match read(&text) {
            Ok((file, aliases)) => {
                loaded.settings.aliases.extend(aliases);
                loaded.env.extend(file.env);
                loaded.settings.completions.extend(file.complete);
                loaded.settings.save_history =
                    file.save_history.unwrap_or(loaded.settings.save_history);
            }
            Err(error) => {
                let message = format!("{path}: {error}. Check the TOML settings.\n");
                loaded.problems.push_str(&message);
            }
        }
    }
    if loaded.settings.save_history {
        let history = journal
            .optional_text(&scope.expand_home(HISTORY))?
            .unwrap_or_default();
        let lines: Vec<String> = history
            .split('\n')
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect();
        let skip = lines.len().saturating_sub(HISTORY_LIMIT);
        loaded.settings.history = lines.into_iter().skip(skip).collect();
    }
    Ok(loaded)
}
