use super::{Prompt, Source, State, render};
use std::collections::BTreeMap;
use topsi_core::system::{Backend, Workspace};

fn defaults() -> Source {
    Source {
        path: "/etc/prompt.toml".into(),
        text: include_str!("../../../../../os/etc/prompt.toml").into(),
    }
}

fn workspace() -> Workspace {
    Workspace {
        base_release: "abcdef01234567".into(),
        backend: Backend::Memory,
        changes: 2,
    }
}

fn state<'a>(env: &'a BTreeMap<String, String>, workspace: &'a Workspace) -> State<'a> {
    State {
        cwd: "/home/visitor/one/two/three/four",
        home: "/home/visitor",
        status: 1,
        duration: 2200.0,
        env,
        time: None,
        workspace: Some(workspace),
    }
}

fn env() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("PROFILE".into(), "curious".into()),
        ("ACCOUNT".into(), "user".into()),
    ])
}

#[test]
fn prompt_uses_only_facts_from_this_invocation_and_merges_overrides_by_key() {
    let mut prompt = Prompt::default();
    let local = Source {
        path: "~/.config/prompt.toml".into(),
        text: "[directory]\ntruncation_length = 2".into(),
    };
    assert_eq!(prompt.configure(&[defaults(), local]), None);
    let (env, workspace) = (env(), workspace());
    let result = render(&prompt.settings, &state(&env, &workspace));
    assert_eq!(
        result,
        "…/three/four ✎2 curious 1 2.2s \u{1b}[31m$\u{1b}[0m "
    );
    let empty = BTreeMap::new();
    let small = render(
        &prompt.settings,
        &State {
            cwd: "/home/visitor/$status",
            status: 0,
            duration: 100.0,
            env: &empty,
            workspace: None,
            ..state(&env, &workspace)
        },
    );
    assert_eq!(small, "~/$status \u{1b}[32m$\u{1b}[0m ");
}

#[test]
fn bad_settings_report_the_source_and_line_once_and_retain_the_last_good_prompt() {
    let mut prompt = Prompt::default();
    assert_eq!(prompt.configure(&[defaults()]), None);
    let (env, workspace) = (env(), workspace());
    let original = render(&prompt.settings, &state(&env, &workspace));
    let bad = Source {
        path: "/home/visitor/.config/prompt.toml".into(),
        text: "[changes]\nsymbol=5".into(),
    };
    let report = prompt.configure(std::slice::from_ref(&bad));
    assert!(report.unwrap().contains(&format!("{}:2", bad.path)));
    assert_eq!(prompt.configure(std::slice::from_ref(&bad)), None);
    assert_eq!(render(&prompt.settings, &state(&env, &workspace)), original);
    let broken = Source {
        text: "[bad".into(),
        ..bad
    };
    assert!(prompt.configure(&[broken]).is_some());
}

#[test]
fn prompt_renders_fast_for_repeated_input() {
    let mut prompt = Prompt::default();
    prompt.configure(&[defaults()]);
    let (env, workspace) = (env(), workspace());
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        render(&prompt.settings, &state(&env, &workspace));
    }
    assert!(start.elapsed().as_millis() / 1000 < 5);
}
