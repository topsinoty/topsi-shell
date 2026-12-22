use crate::glob::{escape, matches};
use crate::parser::{Quoting, Word, word_text};
use crate::{Halted, Scope, usage};
use topsi_core::journal::{Journal, gather};
use topsi_core::paths::absolute;
use topsi_core::system::Kind as FileKind;

fn has_pattern(value: &str) -> bool {
    value.contains(['*', '?', '['])
}

fn append(prefix: &str, value: &str) -> String {
    let separator = if !prefix.is_empty() && !prefix.ends_with('/') {
        "/"
    } else {
        ""
    };
    format!("{prefix}{separator}{value}")
}

fn expand_part(
    journal: &mut Journal,
    prefix: &str,
    pattern: &str,
    scope: Scope,
) -> Halted<Vec<String>> {
    let path = absolute(if prefix.is_empty() { "." } else { prefix }, scope.cwd)?;
    let info = journal.stat(&path)?;
    if info.is_none_or(|info| info.kind != FileKind::Directory) {
        return Ok(vec![]);
    }
    if pattern == "." || pattern == ".." {
        return Ok(vec![append(prefix, pattern)]);
    }
    Ok(journal
        .list(&path)?
        .into_iter()
        .filter(|item| matches(&item.name, pattern))
        .map(|item| append(prefix, &item.name))
        .collect())
}

fn matches_of(journal: &mut Journal, pattern: &str, scope: Scope) -> Halted<Vec<String>> {
    let mut paths = vec![if pattern.starts_with('/') { "/" } else { "" }.to_string()];
    let parts: Vec<&str> = pattern.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() > 64 {
        return usage("Glob is too deep. Specify a folder.");
    }
    for part in parts {
        let results = gather(
            paths
                .iter()
                .map(|path| expand_part(journal, path, part, scope))
                .collect::<Vec<_>>(),
        )?;
        paths = results.concat();
        if paths.len() > 4096 {
            return usage("Too many matches. Narrow the glob.");
        }
    }
    Ok(paths)
}

fn expand(journal: &mut Journal, word: &Word, scope: Scope) -> Halted<Vec<String>> {
    let plain = word_text(word, scope.env);
    let tilde = word
        .pieces
        .first()
        .is_some_and(|piece| piece.kind == Quoting::Bare);
    let value = if tilde {
        scope.expand_home(&plain)
    } else {
        plain
    };
    let bare = |piece: &crate::parser::Piece| piece.kind == Quoting::Bare;
    if !word
        .pieces
        .iter()
        .any(|piece| bare(piece) && has_pattern(&piece.value))
    {
        return Ok(vec![value]);
    }
    let pattern: String = word
        .pieces
        .iter()
        .map(|piece| {
            if bare(piece) {
                piece.value.clone()
            } else {
                let single = Word {
                    start: 0,
                    pieces: vec![piece.clone()],
                };
                escape(&word_text(&single, scope.env))
            }
        })
        .collect();
    let pattern = if tilde {
        scope.expand_home(&pattern)
    } else {
        pattern
    };
    let results = matches_of(journal, &pattern, scope)?;
    Ok(if results.is_empty() {
        vec![value]
    } else {
        results
    })
}

pub fn expand_words(journal: &mut Journal, words: &[Word], scope: Scope) -> Halted<Vec<String>> {
    let expansions = gather(
        words
            .iter()
            .map(|word| expand(journal, word, scope))
            .collect::<Vec<_>>(),
    )?;
    Ok(expansions.concat())
}
