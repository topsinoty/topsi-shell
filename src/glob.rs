enum Token {
    Literal(char),
    One,
    Star,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

pub fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|char| {
            let special = "?*()[]".contains(char);
            special.then_some('\\').into_iter().chain([char])
        })
        .collect()
}

fn class(chars: &[char], start: usize) -> Option<(Token, usize)> {
    let mut index = start + 1;
    let negated = matches!(chars.get(index), Some('!' | '^'));
    if negated {
        index += 1;
    }
    let mut ranges = Vec::new();
    let first = index;
    loop {
        let mut low = *chars.get(index)?;
        if low == ']' && index > first {
            return Some((Token::Class { negated, ranges }, index + 1));
        }
        if low == '\\' {
            index += 1;
            low = *chars.get(index)?;
        }
        index += 1;
        let high = match (chars.get(index), chars.get(index + 1)) {
            (Some('-'), Some(&high)) if high != ']' => {
                index += 2;
                high
            }
            _ => low,
        };
        ranges.push((low, high));
    }
}

fn tokens(pattern: &str) -> Vec<Token> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut result = Vec::new();
    let mut index = 0;
    while let Some(&char) = chars.get(index) {
        index += 1;
        result.push(match char {
            '*' => Token::Star,
            '?' => Token::One,
            '\\' if let Some(&escaped) = chars.get(index) => {
                index += 1;
                Token::Literal(escaped)
            }
            '[' => match class(&chars, index - 1) {
                Some((token, next)) => {
                    index = next;
                    token
                }
                None => Token::Literal('['),
            },
            _ => Token::Literal(char),
        });
    }
    result
}

fn accepts(token: &Token, char: char) -> bool {
    match token {
        Token::Literal(literal) => *literal == char,
        Token::One | Token::Star => true,
        Token::Class { negated, ranges } => {
            ranges
                .iter()
                .any(|(low, high)| (*low..=*high).contains(&char))
                != *negated
        }
    }
}

fn walk(tokens: &[Token], name: &[char]) -> bool {
    match tokens.split_first() {
        None => name.is_empty(),
        Some((Token::Star, rest)) => {
            (0..=name.len()).any(|skip| name.get(skip..).is_some_and(|tail| walk(rest, tail)))
        }
        Some((token, rest)) => name
            .split_first()
            .is_some_and(|(char, tail)| accepts(token, *char) && walk(rest, tail)),
    }
}

pub fn matches(name: &str, pattern: &str) -> bool {
    let tokens = tokens(pattern);
    let hidden = name.starts_with('.');
    if hidden && !matches!(tokens.first(), Some(Token::Literal('.'))) {
        return false;
    }
    walk(&tokens, &name.chars().collect::<Vec<_>>())
}
