use super::{System, drive, shell, text};
use crate::line::split_keys;
use crate::{Message, Shell};
use topsi_core::terminal::{DOWN, FORWARD_DELETE, LEFT, RIGHT, RUBOUT, UP, control_key};

const CAT: &str = "echo /srv/site/content/site.json";

fn session() -> (Shell, System) {
    let mut system = System::new(&[
        ("/home/visitor/profile", "x"),
        ("/home/visitor/profiles/a", "y"),
    ]);
    let shell = shell(&mut system, true);
    (shell, system)
}

fn input(shell: &mut Shell, system: &mut System, data: &str) -> String {
    text(&drive(shell, system, Message::Data { data: data.into() }))
}

fn executed(system: &System) -> Vec<String> {
    system
        .spawned
        .iter()
        .map(|args| args[1..].join(" "))
        .map(|args| format!("echo {args}"))
        .collect()
}

#[test]
fn keys_are_split_into_characters_and_complete_escape_sequences() {
    assert_eq!(
        split_keys(&format!("ab{UP}{FORWARD_DELETE}é")),
        ["a", "b", UP, FORWARD_DELETE, "é"]
    );
}

#[test]
fn the_line_editor_edits_submits_and_browses_history() {
    let (mut shell, mut system) = session();
    input(
        &mut shell,
        &mut system,
        &format!("echo  xy{LEFT}{LEFT}{RUBOUT}Z\r"),
    );
    assert_eq!(executed(&system), ["echo Zxy"]);
    input(&mut shell, &mut system, &format!("echo b\r{UP}{UP}\r"));
    assert_eq!(executed(&system), ["echo Zxy", "echo b", "echo Zxy"]);
    let (start, kill) = (control_key('a'), control_key('k'));
    input(
        &mut shell,
        &mut system,
        &format!("{UP}{DOWN}tail{start}{kill}echo c\r"),
    );
    assert_eq!(executed(&system).last().map(String::as_str), Some("echo c"));
}

#[test]
fn a_suggestion_is_accepted_with_the_right_arrow() {
    let (mut shell, mut system) = session();
    input(&mut shell, &mut system, &format!("{CAT}\r"));
    let shown = input(&mut shell, &mut system, "ec");
    assert!(shown.contains("\u{1b}[2mho /srv/site/content/site.json"));
    input(&mut shell, &mut system, &format!("{RIGHT}\r"));
    assert_eq!(executed(&system), [CAT, CAT]);
}

#[test]
fn tab_completes_one_candidate_a_shared_prefix_or_lists_choices() {
    let (mut shell, mut system) = session();
    input(&mut shell, &mut system, "ech\t\r");
    assert_eq!(executed(&system), ["echo "]);
    input(&mut shell, &mut system, "echo p\t");
    let listed = input(&mut shell, &mut system, "\t");
    assert!(listed.contains("profile  profiles/"), "{listed}");
}

#[test]
fn cancel_abandons_the_line() {
    let (mut shell, mut system) = session();
    input(&mut shell, &mut system, "echo partial");
    let cancelled = text(&drive(&mut shell, &mut system, Message::Interrupt));
    assert!(cancelled.starts_with("^C"));
    input(&mut shell, &mut system, "\r");
    assert!(system.spawned.is_empty());
}
