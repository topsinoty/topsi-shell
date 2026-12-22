use crate::commands::{builtins, locate};
use crate::glob::matches;
use crate::parser::{parse_line, word_text};
use crate::{Binding, Candidate, CompletionSource, Halt, Halted, Scope};
use serde_json::Value;
use topsi_core::journal::{Journal, gather};
use topsi_core::system::Kind;

const PROFILES: &str = "/srv/site/content/profiles";

type Suggestion = (String, String);

struct Query<'a> {
    scope: Scope<'a>,
    bindings: &'a [Binding],
    parameters: Vec<String>,
    prefix: String,
}

fn keys(value: &Value, base: &str, depth: usize) -> Vec<Suggestion> {
    let entries: Vec<(String, &Value)> = match value {
        Value::Object(map) if depth <= 10 => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(items) if depth <= 10 => items
            .iter()
            .enumerate()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        _ => return vec![],
    };
    entries
        .into_iter()
        .flat_map(|(key, item)| {
            let path = if base.is_empty() {
                key
            } else {
                format!("{base}.{key}")
            };
            let kind = match item {
                Value::String(_) => "string",
                Value::Number(_) => "number",
                Value::Bool(_) => "boolean",
                _ => "object",
            };
            let nested = keys(item, &path, depth + 1);
            std::iter::once((path, kind.into())).chain(nested)
        })
        .collect()
}

fn parse(text: &str) -> Halted<Value> {
    serde_json::from_str(text).map_err(|error| Halt::Failed(error.to_string()))
}

fn paths(journal: &mut Journal, query: &Query, source: &str) -> Halted<Vec<Suggestion>> {
    let start = &query.prefix[..query.prefix.rfind('/').map_or(0, |index| index + 1)];
    let directory = query
        .scope
        .resolve(if start.is_empty() { "." } else { start })?;
    let glob = source.split_once(':').map(|(_, glob)| glob);
    Ok(journal
        .list(&directory)?
        .into_iter()
        .filter(|item| {
            item.kind == Kind::Directory
                || (source != "dirs" && glob.is_none_or(|glob| matches(&item.name, glob)))
        })
        .map(|item| {
            let directory = item.kind == Kind::Directory;
            let kind = if directory { "directory" } else { "file" };
            let slash = if directory { "/" } else { "" };
            (format!("{start}{}{slash}", item.name), kind.into())
        })
        .collect())
}

fn sections(journal: &mut Journal) -> Halted<Vec<Suggestion>> {
    let names: Vec<String> = journal
        .list(PROFILES)?
        .into_iter()
        .map(|item| item.name)
        .collect();
    let texts = gather(
        names
            .iter()
            .map(|name| journal.text(&format!("{PROFILES}/{name}")))
            .collect::<Vec<_>>(),
    )?;
    let mut values: Vec<Suggestion> = Vec::new();
    for text in texts {
        let sections = parse(&text)?.get("sections").cloned();
        let Some(Value::Array(sections)) = sections else {
            return Err(Halt::Failed("Invalid profile".into()));
        };
        for section in sections {
            let Value::String(section) = section else {
                return Err(Halt::Failed("Invalid profile".into()));
            };
            if !values.iter().any(|(value, _)| *value == section) {
                values.push((section, "Section".into()));
            }
        }
    }
    Ok(values)
}

fn from_source(journal: &mut Journal, source: &str, query: &Query) -> Halted<Vec<Suggestion>> {
    match source {
        "commands" => Ok(builtins()
            .iter()
            .chain(query.bindings)
            .map(|item| (item.name.clone(), item.description.clone()))
            .collect()),
        "pids" => {
            let names: Vec<String> = journal
                .list("/proc")?
                .into_iter()
                .map(|item| item.name)
                .collect();
            let lines = gather(
                names
                    .iter()
                    .map(|name| journal.text(&format!("/proc/{name}/cmdline")))
                    .collect::<Vec<_>>(),
            )?;
            Ok(names.into_iter().zip(lines).collect())
        }
        "profiles" => Ok(journal
            .list(PROFILES)?
            .into_iter()
            .filter_map(|item| item.name.strip_suffix(".json").map(String::from))
            .map(|name| (name, "CV profile".into()))
            .collect()),
        "sections" => sections(journal),
        "json-paths" => {
            let Some(path) = query.parameters.iter().find(|item| item.ends_with(".json")) else {
                return Ok(vec![]);
            };
            let text = journal.text(&query.scope.resolve(path)?)?;
            Ok(keys(&parse(&text)?, "", 0))
        }
        _ => paths(journal, query, source),
    }
}

fn fixed(binding: &Binding, query: &Query) -> Vec<Suggestion> {
    let flag = query.prefix.starts_with('-');
    let options = if flag {
        &binding.flags
    } else {
        &binding.subcommands
    };
    match options {
        Some(options) if flag || query.parameters.is_empty() => options
            .iter()
            .map(|(value, description)| (value.clone(), description.clone()))
            .collect(),
        _ => vec![],
    }
}

fn choices(
    journal: &mut Journal,
    command: &str,
    query: &Query,
    completions: &[CompletionSource],
) -> Halted<Vec<Suggestion>> {
    let Some(binding) = locate(command, query.bindings, query.scope)? else {
        return Ok(vec![]);
    };
    let mut suggestions = fixed(&binding, query);
    if let Some(source) = binding.sources.get(query.parameters.len()) {
        suggestions.extend(from_source(journal, source, query)?);
    }
    let custom: Vec<&CompletionSource> = completions
        .iter()
        .filter(|item| item.command == command)
        .collect();
    let additions = gather(
        custom
            .iter()
            .map(|item| from_source(journal, &item.source, query))
            .collect::<Vec<_>>(),
    )?;
    for (item, extra) in custom.iter().zip(additions) {
        suggestions.extend(
            extra
                .into_iter()
                .map(|(value, _)| (value, item.description.clone())),
        );
    }
    Ok(suggestions)
}

pub fn complete(
    journal: &mut Journal,
    line: &str,
    cursor: usize,
    scope: Scope,
    bindings: &[Binding],
    completions: &[CompletionSource],
) -> Halted<Vec<Candidate>> {
    let input: String = line.chars().take(cursor).collect();
    let statements = parse_line(&input, true).map_err(Halt::Usage)?;
    let mut words = statements
        .last()
        .map(|last| last.words.clone())
        .unwrap_or_default();
    let word = if input.trim_end() == input {
        words.pop()
    } else {
        None
    };
    let start = word.as_ref().map_or(cursor, |word| word.start);
    let prefix = word
        .as_ref()
        .map(|word| word_text(word, scope.env))
        .unwrap_or_default();
    let mut texts = words.iter().map(|item| word_text(item, scope.env));
    let command = texts.next().filter(|command| !command.is_empty());
    let query = Query {
        scope,
        bindings,
        parameters: texts.collect(),
        prefix,
    };
    let values = match command {
        Some(command) => choices(journal, &command, &query, completions)?,
        None => from_source(journal, "commands", &query)?,
    };
    let mut result: Vec<Candidate> = Vec::new();
    for (value, description) in values {
        if !value.starts_with(&query.prefix) {
            continue;
        }
        let candidate = Candidate {
            value,
            description,
            start,
        };
        match result.iter_mut().find(|item| item.value == candidate.value) {
            Some(existing) => *existing = candidate,
            None => result.push(candidate),
        }
    }
    Ok(result)
}
