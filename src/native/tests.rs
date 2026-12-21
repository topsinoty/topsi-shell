mod editing;
mod language;
mod steps;

use crate::{Binding, Config, Effect, Message, Shell};
use serde_bytes::ByteBuf;
use std::collections::{BTreeMap, VecDeque};
use topsi_core::Package;
use topsi_core::system::{Call, DirectoryEntry, FileInfo, Kind, Reply};

pub const HOME: &str = "/home/visitor";

#[derive(Default)]
pub struct System {
    pub files: BTreeMap<String, String>,
    pub spawned: Vec<Vec<String>>,
    pub held: Vec<(u32, u32)>,
    pub hold: bool,
    pub clock: f64,
}

fn directory(files: &BTreeMap<String, String>, path: &str) -> bool {
    let prefix = if path == "/" {
        "/".to_string()
    } else {
        format!("{path}/")
    };
    files.keys().any(|key| key.starts_with(&prefix))
}

impl System {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
            ..Self::default()
        }
    }

    fn info(&self, path: &str) -> Option<FileInfo> {
        let file = self.files.get(path).map(|text| FileInfo {
            kind: Kind::File,
            size: text.len(),
        });
        file.or_else(|| {
            directory(&self.files, path).then_some(FileInfo {
                kind: Kind::Directory,
                size: 0,
            })
        })
    }

    fn list(&self, path: &str) -> Vec<DirectoryEntry> {
        let prefix = if path == "/" {
            "/".to_string()
        } else {
            format!("{path}/")
        };
        let mut names: Vec<String> = self
            .files
            .keys()
            .filter_map(|key| key.strip_prefix(&prefix))
            .map(|rest| rest.split('/').next().unwrap_or_default().to_string())
            .collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .map(|name| {
                let info = self.info(&format!("{prefix}{name}")).unwrap();
                DirectoryEntry {
                    name,
                    kind: info.kind,
                    size: info.size,
                }
            })
            .collect()
    }

    pub fn answer(&mut self, request: u32, call: &Call) -> Option<Message> {
        let reply = match call {
            Call::Stat { path } => Ok(Reply::Info(self.info(path))),
            Call::List { path } => Ok(Reply::Entries(self.list(path))),
            Call::Read { path } => self
                .files
                .get(path)
                .map(|text| Reply::Bytes(ByteBuf::from(text.as_bytes())))
                .ok_or("NOT_FOUND"),
            Call::Write { path, bytes } => {
                self.files
                    .insert(path.clone(), String::from_utf8_lossy(bytes).into());
                Ok(Reply::Revision(1))
            }
            Call::Clock => {
                self.clock += 1000.0;
                Ok(Reply::Clock {
                    now: self.clock,
                    time: "12:00".into(),
                })
            }
            Call::Spawn { path, args, .. } => {
                self.spawned
                    .push([path.clone()].into_iter().chain(args.clone()).collect());
                Ok(Reply::Spawned {
                    pid: self.spawned.len() as u32 + 1,
                    ready: None,
                })
            }
            Call::Wait { pid } if self.hold => {
                self.held.push((request, *pid));
                return None;
            }
            Call::Wait { .. } => Ok(Reply::Exited { code: 0 }),
            Call::Kill { .. } => Ok(Reply::Exited { code: 130 }),
            Call::Chdir { path } if self.info(path).is_some() => Ok(Reply::Cwd(path.clone())),
            Call::Logout => Ok(Reply::Done),
            _ => Err("NOT_FOUND"),
        };
        Some(match reply {
            Ok(reply) => Message::Replied { request, reply },
            Err(error) => Message::Failed {
                request,
                error: error.into(),
            },
        })
    }
}

pub fn drive(shell: &mut Shell, system: &mut System, message: Message) -> Vec<Effect> {
    let mut queue = VecDeque::from([message]);
    let mut seen = Vec::new();
    while let Some(message) = queue.pop_front() {
        for effect in shell.step(message).unwrap() {
            match &effect {
                Effect::Call { request, call } => queue.extend(system.answer(*request, call)),
                _ => seen.push(effect),
            }
        }
    }
    seen
}

pub fn text(effects: &[Effect]) -> String {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Stdout { text } | Effect::Stderr { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

pub fn binding(name: &str) -> Binding {
    Binding {
        name: name.into(),
        description: format!("Run {name}"),
        usage: name.into(),
        package: "fixture".into(),
        path: format!("/bin/{name}.ts"),
        graphical: false,
        flags: None,
        subcommands: None,
        sources: vec!["files".into()],
    }
}

pub fn shell(system: &mut System, interactive: bool) -> Shell {
    let env = BTreeMap::from([
        ("HOME".to_string(), HOME.to_string()),
        ("PATH".to_string(), "/bin".to_string()),
    ]);
    let config = Config {
        cwd: HOME.into(),
        env,
        args: vec![],
        bindings: vec![binding("echo"), binding("wait")],
        interactive,
    };
    let mut shell = Shell::new(config).unwrap();
    let ready = drive(&mut shell, system, Message::Start);
    assert!(ready.contains(&Effect::Ready));
    shell
}
