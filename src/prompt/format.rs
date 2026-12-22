use super::{MODULES, Setting, Settings, State, styled};

fn text(settings: &Settings, key: &str) -> String {
    match settings.get(key) {
        Some(Setting::Text(value)) => value.clone(),
        Some(Setting::Number(value)) => value.to_string(),
        Some(Setting::Flag(value)) => value.to_string(),
        None => String::new(),
    }
}

fn number(settings: &Settings, key: &str) -> u64 {
    match settings.get(key) {
        Some(Setting::Number(value)) => *value,
        _ => 0,
    }
}

fn directory(state: &State, length: usize) -> String {
    let (home, cwd) = (state.home, state.cwd);
    let path = match cwd.strip_prefix(home) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => cwd.into(),
    };
    let parts: Vec<&str> = path.split('/').collect();
    if length > 0 && parts.len() > length {
        format!(
            "…/{}",
            parts
                .get(parts.len() - length..)
                .unwrap_or_default()
                .join("/")
        )
    } else {
        path
    }
}

fn value(name: &str, state: &State, settings: &Settings) -> String {
    let workspace = state.workspace;
    let env = |key: &str| state.env.get(key).cloned().unwrap_or_default();
    match name {
        "directory" => directory(
            state,
            number(settings, "directory.truncation_length") as usize,
        ),
        "changes" => workspace
            .filter(|workspace| workspace.changes > 0)
            .map(|workspace| format!("{}{}", text(settings, "changes.symbol"), workspace.changes))
            .unwrap_or_default(),
        "release" => workspace
            .map(|workspace| workspace.base_release.chars().take(8).collect())
            .unwrap_or_default(),
        "storage" => workspace
            .filter(|workspace| workspace.backend == topsi_core::system::Backend::Memory)
            .map(|_| "memory only".into())
            .unwrap_or_default(),
        "profile" => Some(env("PROFILE"))
            .filter(|profile| profile != "recruiter")
            .unwrap_or_default(),
        "status" if state.status != 0 => state.status.to_string(),
        "duration" if state.duration > number(settings, "duration.min_ms") as f64 => {
            format!("{:.1}s", state.duration / 1000.0)
        }
        "account" => env("ACCOUNT"),
        "time" if settings.get("time.disabled") != Some(&Setting::Flag(true)) => {
            state.time.unwrap_or_default().into()
        }
        "character" => {
            let key = if state.status == 0 {
                "character.success_symbol"
            } else {
                "character.error_symbol"
            };
            let symbol = text(settings, key);
            styled(&symbol).unwrap_or(symbol)
        }
        _ => String::new(),
    }
}

fn format(pattern: &str, state: &State, settings: &Settings) -> String {
    let mut result = String::new();
    for part in pattern.split('$') {
        let Some(name) = MODULES.iter().find(|key| part.starts_with(*key)) else {
            result.push_str(part);
            continue;
        };
        let value = value(name, state, settings);
        if !value.is_empty() {
            if !result.is_empty() && !result.ends_with(' ') {
                result.push(' ');
            }
            result.push_str(&value);
        }
        result.push_str(&part[name.len()..]);
    }
    result
}

pub fn render(settings: &Settings, state: &State) -> String {
    format!("{} ", format(&text(settings, "format"), state, settings))
}
