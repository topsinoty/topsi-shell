use crate::Candidate;
use serde::{Deserialize, Serialize};
use topsi_core::terminal::{
    DOWN, END, ESCAPE, FORWARD_DELETE, HOME, LEFT, RIGHT, RUBOUT, UP, control_key,
};
use tsify::Tsify;

pub const CLEAR: &str = "\u{1b}[2J\u{1b}[H";

#[derive(Clone, Debug, Default, Serialize, Deserialize, Tsify)]
pub struct Editor {
    pub line: String,
    pub cursor: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[tsify(optional)]
    pub browse: Option<usize>,
    pub draft: String,
    pub prompt: String,
}

pub enum Press {
    Submit,
    Complete,
    Render(String),
}

pub fn split_keys(data: &str) -> Vec<String> {
    let chars: Vec<char> = data.chars().collect();
    let mut result = Vec::new();
    let mut rest = chars.as_slice();
    while let Some((&first, tail)) = rest.split_first() {
        let length = match tail.split_first() {
            Some(('[' | 'O', body)) if first == ESCAPE => {
                2 + body
                    .iter()
                    .position(|char| ('@'..='~').contains(char))
                    .map_or(body.len(), |end| end + 1)
            }
            _ => 1,
        };
        let (key, remaining) = rest.split_at_checked(length).unwrap_or((rest, &[]));
        result.push(key.iter().collect());
        rest = remaining;
    }
    result
}

pub fn suggest(history: &[String], prefix: &str) -> String {
    if prefix.is_empty() {
        return String::new();
    }
    let found = history
        .iter()
        .rev()
        .find(|line| line.starts_with(prefix) && *line != prefix);
    found.cloned().unwrap_or_default()
}

fn printable(value: &str) -> bool {
    value
        .chars()
        .next()
        .is_some_and(|first| first >= ' ' && first != RUBOUT)
}

fn common_prefix(values: &[Vec<char>]) -> usize {
    let first = values.first().map_or(&[][..], Vec::as_slice);
    values.iter().fold(first.len(), |length, value| {
        first
            .iter()
            .zip(value)
            .take(length)
            .take_while(|(left, right)| left == right)
            .count()
    })
}

impl Editor {
    fn chars(&self) -> Vec<char> {
        self.line.chars().collect()
    }

    fn replace(&mut self, line: impl IntoIterator<Item = char>, cursor: usize) {
        self.line = line.into_iter().collect();
        self.cursor = cursor;
    }

    fn insert(&mut self, text: &str) {
        let chars = self.chars();
        let (head, tail) = chars.split_at(self.cursor.min(chars.len()));
        let cursor = head.len() + text.chars().count();
        self.replace(
            head.iter()
                .copied()
                .chain(text.chars())
                .chain(tail.iter().copied()),
            cursor,
        );
    }

    fn erase(&mut self, start: usize, end: usize) {
        let chars = self.chars();
        let (start, end) = (start.min(chars.len()), end.min(chars.len()));
        let kept = chars.iter().take(start).chain(chars.iter().skip(end));
        self.replace(kept.copied(), start);
    }

    pub fn suggestion(&self, history: &[String]) -> String {
        let length = self.chars().len();
        if self.line.is_empty() || self.cursor != length {
            return String::new();
        }
        suggest(history, &self.line).chars().skip(length).collect()
    }

    pub fn render(&self, history: &[String]) -> String {
        let rest = self.suggestion(history);
        let back = self.chars().len() - self.cursor + rest.chars().count();
        let hint = if rest.is_empty() {
            String::new()
        } else {
            format!("{ESCAPE}[2m{rest}{ESCAPE}[0m")
        };
        let step = if back > 0 {
            format!("{ESCAPE}[{back}D")
        } else {
            String::new()
        };
        format!("\r{ESCAPE}[K{}{}{hint}{step}", self.prompt, self.line)
    }

    pub fn fresh(&mut self, left: &str, columns: usize, history: &[String]) -> String {
        let split = left.rfind('\n').map_or(0, |index| index + 1);
        let pad = " ".repeat(columns.saturating_sub(1));
        self.prompt = left[split..].into();
        self.browse = None;
        self.draft.clear();
        self.replace([], 0);
        let head = &left[..split];
        format!(
            "{ESCAPE}[2m%{ESCAPE}[0m{pad}\r{ESCAPE}[K{head}{}",
            self.render(history)
        )
    }

    fn browse(&mut self, step: i64, history: &[String]) {
        let current = self.browse.map_or(-1, |index| index as i64);
        let next = (current + step).clamp(-1, history.len() as i64 - 1);
        if next == current {
            return;
        }
        if current == -1 {
            self.draft = self.line.clone();
        }
        self.browse = usize::try_from(next).ok();
        let line = match self.browse {
            Some(index) => history.iter().rev().nth(index).cloned().unwrap_or_default(),
            None => self.draft.clone(),
        };
        let cursor = line.chars().count();
        self.replace(line.chars(), cursor);
    }

    pub fn apply(&mut self, candidate: &Candidate) {
        let chars = self.chars();
        let tail = if candidate.value.ends_with('/') {
            ""
        } else {
            " "
        };
        let start = candidate.start.min(chars.len());
        let added: Vec<char> = candidate.value.chars().chain(tail.chars()).collect();
        let cursor = start + added.len();
        let rest = chars.iter().skip(self.cursor).copied();
        self.replace(
            chars.iter().take(start).copied().chain(added).chain(rest),
            cursor,
        );
    }

    pub fn complete(&mut self, candidates: &[Candidate]) -> String {
        let [first, ..] = candidates else {
            return String::new();
        };
        if candidates.len() == 1 {
            self.apply(first);
            return String::new();
        }
        let values: Vec<Vec<char>> = candidates
            .iter()
            .map(|item| item.value.chars().collect())
            .collect();
        let prefix = common_prefix(&values);
        let current = self.cursor.saturating_sub(first.start);
        if prefix > current {
            let added: String = values
                .first()
                .into_iter()
                .flatten()
                .skip(current)
                .take(prefix - current)
                .collect();
            self.insert(&added);
            return String::new();
        }
        let listing: Vec<&str> = candidates.iter().map(|item| item.value.as_str()).collect();
        format!("\n{}\n", listing.join("  "))
    }

    pub fn press(&mut self, key: &str, history: &[String]) -> Press {
        let length = self.chars().len();
        let back = self.cursor.saturating_sub(1);
        let control = |letter| control_key(letter).to_string();
        match key {
            "\r" | "\n" => return Press::Submit,
            "\t" => return Press::Complete,
            UP => self.browse(1, history),
            DOWN => self.browse(-1, history),
            RIGHT => match self.suggestion(history) {
                rest if !rest.is_empty() => self.insert(&rest),
                _ => self.cursor = (self.cursor + 1).min(length),
            },
            LEFT => self.cursor = back,
            HOME => self.cursor = 0,
            END => self.cursor = length,
            FORWARD_DELETE => self.erase(self.cursor, self.cursor + 1),
            "\u{7f}" | "\u{8}" => self.erase(back, self.cursor),
            _ if key == control('a') => self.cursor = 0,
            _ if key == control('e') => self.cursor = length,
            _ if key == control('k') => self.erase(self.cursor, length),
            _ if key == control('u') => self.erase(0, self.cursor),
            _ if key == control('l') => {
                return Press::Render(format!("{CLEAR}{}", self.render(history)));
            }
            _ if printable(key) => self.insert(key),
            _ => {}
        }
        Press::Render(self.render(history))
    }
}
