use crate::{Binding, CompletionSource, Halted, Scope, usage};
use topsi_core::paths::parent;

const BUILTINS: [(&str, &str, &str, &str); 6] = [
    ("cd", "cd [folder]", "Change directory", "dirs"),
    ("clear", "clear", "Clear the terminal", ""),
    (
        "complete",
        "complete -c command -a source -d description",
        "Add a completion source",
        "",
    ),
    (
        "help",
        "help [command]",
        "Show available commands",
        "commands",
    ),
    ("exit", "exit", "Close this shell", ""),
    ("logout", "logout", "Leave the desktop", ""),
];

pub fn builtins() -> Vec<Binding> {
    BUILTINS
        .iter()
        .map(|(name, usage, description, source)| Binding {
            name: (*name).into(),
            usage: (*usage).into(),
            description: (*description).into(),
            package: "shell".into(),
            path: format!("builtin:{name}"),
            graphical: false,
            flags: None,
            subcommands: None,
            sources: Some(*source)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .into_iter()
                .collect(),
        })
        .collect()
}

pub fn locate(command: &str, bindings: &[Binding], scope: Scope) -> Halted<Option<Binding>> {
    if command.contains('/') {
        let path = scope.resolve(command)?;
        let script = format!("{path}.ts");
        return Ok(bindings
            .iter()
            .find(|item| item.path == path || item.path == script)
            .cloned());
    }
    if let Some(internal) = builtins().into_iter().find(|item| item.name == command) {
        return Ok(Some(internal));
    }
    let search = scope.env.get("PATH").map_or("", String::as_str);
    for prefix in search.split(':').filter(|prefix| !prefix.is_empty()) {
        let directory = scope.resolve(prefix)?;
        let target = bindings
            .iter()
            .find(|item| item.name == command && parent(&item.path) == directory);
        if let Some(target) = target {
            return Ok(Some(target.clone()));
        }
    }
    Ok(None)
}

pub fn describe(binding: &Binding) -> String {
    let mut options = binding.subcommands.clone().unwrap_or_default();
    options.extend(binding.flags.clone().unwrap_or_default());
    let head = [
        binding.usage.clone(),
        binding.description.clone(),
        format!("{} · {}", binding.package, binding.path),
    ];
    head.into_iter()
        .chain(
            options
                .iter()
                .map(|(name, value)| format!("  {name}  {value}")),
        )
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn help(bindings: &[Binding], command: Option<&str>, scope: Scope) -> Halted<String> {
    if let Some(command) = command {
        return match locate(command, bindings, scope)? {
            Some(target) => Ok(format!("{}\n", describe(&target))),
            None => usage("Unknown command. Type help to see all commands."),
        };
    }
    let list: Vec<String> = builtins()
        .iter()
        .chain(bindings)
        .map(|item| format!("{:<12}{}", item.name, item.description))
        .collect();
    Ok(format!("{}\n", list.join("\n")))
}

pub fn completion(parameters: &[String]) -> Halted<CompletionSource> {
    let value = |flag: &str| -> Halted<String> {
        let index = parameters.iter().position(|item| item == flag);
        match index.and_then(|index| parameters.get(index + 1)) {
            Some(argument) if !argument.is_empty() => Ok(argument.clone()),
            _ => usage("Use complete -c command -a source -d description"),
        }
    };
    Ok(CompletionSource {
        command: value("-c")?,
        source: value("-a")?,
        description: value("-d")?,
    })
}
