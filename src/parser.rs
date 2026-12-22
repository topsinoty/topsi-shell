use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tsify::Tsify;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub enum Operator {
    #[serde(rename = ";")]
    Then,
    #[serde(rename = "&&")]
    And,
    #[serde(rename = "||")]
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "lowercase")]
pub enum Quoting {
    Bare,
    Quoted,
    Variable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct Piece {
    pub kind: Quoting,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct Word {
    pub start: usize,
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Tsify)]
pub struct Statement {
    pub after: Operator,
    pub words: Vec<Word>,
}

type Parsed<T> = Result<T, String>;

const DELIMITERS: &str = " \t\r\n;|&<>";

struct Cursor {
    line: Vec<char>,
    partial: bool,
    position: usize,
}

impl Cursor {
    fn at(&self, index: usize) -> Option<char> {
        self.line.get(index).copied()
    }

    fn more(&self) -> bool {
        self.position < self.line.len()
    }
}

fn piece(kind: Quoting, value: impl Into<String>) -> Piece {
    Piece {
        kind,
        value: value.into(),
    }
}

fn is_letter(char: char) -> bool {
    char.is_ascii_alphabetic() || char == '_'
}

fn variable_name(cursor: &mut Cursor) -> String {
    let start = cursor.position;
    if cursor.at(start).is_some_and(is_letter) {
        cursor.position += 1;
        while cursor
            .at(cursor.position)
            .is_some_and(|char| is_letter(char) || char.is_ascii_digit())
        {
            cursor.position += 1;
        }
    }
    cursor.line[start..cursor.position.min(cursor.line.len())]
        .iter()
        .collect()
}

fn variable(cursor: &mut Cursor) -> Parsed<Piece> {
    let first = cursor.at(cursor.position);
    if first == Some('(') {
        return Err("Command substitution is unavailable. Type the value directly.".into());
    }
    let braces = first == Some('{');
    if braces {
        cursor.position += 1;
    }
    let value = variable_name(cursor);
    if braces {
        if value.is_empty() || cursor.at(cursor.position) != Some('}') {
            return Err("Close the variable name with }.".into());
        }
        cursor.position += 1;
    }
    Ok(if value.is_empty() {
        piece(Quoting::Quoted, "$")
    } else {
        piece(Quoting::Variable, value)
    })
}

fn read_piece(cursor: &mut Cursor, quoted: bool) -> Parsed<Piece> {
    let char = cursor.at(cursor.position).unwrap_or_default();
    cursor.position += 1;
    match char {
        '$' => variable(cursor),
        '\\' => {
            if cursor.position == cursor.line.len() && !cursor.partial {
                return Err("Finish the escaped character.".into());
            }
            let escaped = cursor.at(cursor.position).map(String::from);
            cursor.position += 1;
            Ok(piece(Quoting::Quoted, escaped.unwrap_or_default()))
        }
        _ => Ok(piece(
            if quoted {
                Quoting::Quoted
            } else {
                Quoting::Bare
            },
            char,
        )),
    }
}

fn quoted_parts(cursor: &mut Cursor, quote: char) -> Parsed<Vec<Piece>> {
    let mut pieces = Vec::new();
    cursor.position += 1;
    while cursor.more() && cursor.at(cursor.position) != Some(quote) {
        if quote == '\'' {
            pieces.push(piece(Quoting::Quoted, cursor.line[cursor.position]));
            cursor.position += 1;
        } else {
            pieces.push(read_piece(cursor, true)?);
        }
    }
    if cursor.position == cursor.line.len() && !cursor.partial {
        return Err(format!("Close the {quote} quote and retry."));
    }
    cursor.position += 1;
    Ok(pieces)
}

fn word(cursor: &mut Cursor) -> Parsed<Word> {
    let start = cursor.position;
    let mut pieces = Vec::new();
    while let Some(char) = cursor
        .at(cursor.position)
        .filter(|c| !DELIMITERS.contains(*c))
    {
        if char == '\'' || char == '"' {
            pieces.extend(quoted_parts(cursor, char)?);
        } else {
            pieces.push(read_piece(cursor, false)?);
        }
    }
    Ok(Word { start, pieces })
}

pub fn word_text(word: &Word, env: &BTreeMap<String, String>) -> String {
    word.pieces
        .iter()
        .map(|part| match part.kind {
            Quoting::Variable => env.get(&part.value).map_or("", String::as_str),
            _ => part.value.as_str(),
        })
        .collect()
}

fn operator(cursor: &mut Cursor) -> Parsed<Operator> {
    let start = cursor.position;
    let pair = (cursor.at(start), cursor.at(start + 1));
    let double = match pair {
        (Some('&'), Some('&')) => Some(Operator::And),
        (Some('|'), Some('|')) => Some(Operator::Or),
        _ => None,
    };
    if let Some(operator) = double {
        cursor.position += 2;
        return Ok(operator);
    }
    cursor.position += 1;
    match pair.0 {
        Some(';') => Ok(Operator::Then),
        Some('|') => Err("Pipes are not supported. Use grep -c or grep -l.".into()),
        Some('&') => Err("Background jobs are unavailable. Open a second terminal.".into()),
        _ => Err("Redirection is unavailable. Use open to edit a file.".into()),
    }
}

fn skip_spaces(cursor: &mut Cursor) {
    while cursor.at(cursor.position).is_some_and(char::is_whitespace) {
        cursor.position += 1;
    }
}

pub fn parse_line(line: &str, partial: bool) -> Parsed<Vec<Statement>> {
    if line.encode_utf16().count() > 16_384 {
        return Err("Command too long. Use fewer arguments.".into());
    }
    let mut cursor = Cursor {
        line: line.chars().collect(),
        partial,
        position: 0,
    };
    let mut after = Operator::Then;
    let mut result = Vec::new();
    let mut words = Vec::new();
    skip_spaces(&mut cursor);
    while let Some(char) = cursor.at(cursor.position) {
        if DELIMITERS.contains(char) {
            if words.is_empty() {
                return Err("Type a command before the operator.".into());
            }
            result.push(Statement {
                after,
                words: std::mem::take(&mut words),
            });
            after = operator(&mut cursor)?;
        } else {
            words.push(word(&mut cursor)?);
        }
        skip_spaces(&mut cursor);
    }
    if partial || !words.is_empty() {
        result.push(Statement { after, words });
        return Ok(result);
    }
    match after {
        Operator::Then => Ok(result),
        Operator::And => Err("Type a command after &&.".into()),
        Operator::Or => Err("Type a command after ||.".into()),
    }
}
