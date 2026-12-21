use crate::completion::complete;
use crate::line::Press;
use crate::run::foreground;
use crate::settings;
use crate::shell::{Job, Key, Origin, Run, Shell};
use crate::{Effect, Halt, Halted};
use topsi_core::journal::{Outcome, Stop};
use topsi_core::system::{Call, Reply};
use topsi_prompt::{Source, State as Facts, render};

pub fn now(reply: Result<Reply, Stop>) -> Halted<(f64, Option<String>)> {
    match reply {
        Ok(Reply::Clock { now, time }) => Ok((now, Some(time))),
        Err(Stop::Missing) => Err(Halt::Missing),
        _ => Ok((0.0, None)),
    }
}

impl Shell {
    pub fn write(&mut self, text: String, error: bool) {
        if !text.is_empty() {
            self.out.push(if error {
                Effect::Stderr { text }
            } else {
                Effect::Stdout { text }
            });
        }
    }

    pub fn advance(&mut self) {
        while !self.state.exited {
            self.interrupt();
            if matches!(self.state.job, Job::Idle) && !self.press() {
                return;
            }
            if self.phase() == Err(Halt::Missing) {
                let requests = self.state.journal.requests();
                let calls = requests
                    .into_iter()
                    .map(|(request, call)| Effect::Call { request, call });
                self.out.extend(calls);
                return;
            }
        }
    }

    fn interrupt(&mut self) {
        let Job::Run(run) = &self.state.job else {
            return;
        };
        if !run.aborted || run.killed {
            return;
        }
        let Some(pid) = foreground(&self.state.journal) else {
            return;
        };
        let (request, call) = self.state.journal.send_detached(Call::Kill { pid });
        self.out.push(Effect::Call { request, call });
        if let Job::Run(run) = &mut self.state.job {
            run.killed = true;
        }
    }

    fn press(&mut self) -> bool {
        let Some(key) = self.state.queue.pop_front() else {
            return false;
        };
        let editor = &mut self.state.editor;
        let job = match key {
            Key::Cancel => {
                self.write("^C\u{1b}[K\n".into(), false);
                Job::Prompt
            }
            Key::Data(key) => match editor.press(&key, &self.state.settings.history) {
                Press::Render(text) => {
                    self.write(text, false);
                    Job::Idle
                }
                Press::Complete => Job::Complete {
                    line: editor.line.clone(),
                    cursor: editor.cursor,
                    origin: Origin::Editor,
                },
                Press::Submit => {
                    let line = editor.line.clone();
                    self.write("\u{1b}[K\n".into(), false);
                    if line.trim().is_empty() {
                        Job::Prompt
                    } else {
                        Run::job(line, Origin::Editor)
                    }
                }
            },
        };
        self.state.job = job;
        true
    }

    fn phase(&mut self) -> Halted<()> {
        match self.state.job.clone() {
            Job::Idle => Ok(()),
            Job::Load => self.load(),
            Job::Prompt => self.prompt(),
            Job::Complete {
                line,
                cursor,
                origin,
            } => self.complete(&line, cursor, origin),
            Job::Run(run) => self.run(run),
        }
    }

    pub fn finish(&mut self, job: Job) {
        self.state.journal.forget();
        self.state.job = job;
    }

    fn load(&mut self) -> Halted<()> {
        match self.with_journal(|journal, state| settings::load(journal, state.scope())) {
            Err(Halt::Missing) => return Err(Halt::Missing),
            Err(Halt::Usage(error) | Halt::Failed(error)) => self.write(format!("{error}\n"), true),
            Ok(loaded) => {
                self.state.settings = loaded.settings;
                self.state.env.extend(loaded.env);
                self.write(loaded.problems, true);
            }
        }
        let env = &mut self.state.env;
        env.insert("PWD".into(), self.state.cwd.clone());
        env.entry("PATH".into())
            .or_insert_with(|| "/usr/local/bin:/usr/bin:/bin:~/.local/bin".into());
        env.entry("PS1".into()).or_insert_with(|| "\\w $ ".into());
        self.out.push(Effect::Ready);
        let job = match self.state.args.first() {
            Some(line) => Run::job(line.clone(), Origin::Args),
            None if self.state.interactive => Job::Prompt,
            None => Job::Idle,
        };
        self.finish(job);
        Ok(())
    }

    fn prompt(&mut self) -> Halted<()> {
        let (sources, workspace, clock) = self.with_journal(|journal, state| {
            let sources = settings::sources(journal, state.scope(), "prompt");
            (
                sources,
                journal.answer(Call::Workspace),
                now(journal.fetch(Call::Clock)),
            )
        });
        if sources == Err(Halt::Missing) || workspace == Err(Stop::Missing) {
            return Err(Halt::Missing);
        }
        let (_, time) = clock?;
        let sources: Vec<Source> = sources
            .unwrap_or_default()
            .into_iter()
            .map(|(path, text)| Source { path, text })
            .collect();
        if let Some(warning) = self.state.prompt.configure(&sources) {
            self.write(format!("{warning}\n"), true);
        }
        let workspace = match workspace {
            Ok(Outcome::Replied(Reply::Workspace(workspace))) => Some(workspace),
            _ => None,
        };
        let state = &self.state;
        let scope = state.scope();
        let columns = state
            .env
            .get("COLUMNS")
            .and_then(|value| value.parse().ok())
            .unwrap_or(80);
        let facts = Facts {
            cwd: &state.cwd,
            home: scope.home(),
            status: state.status,
            duration: state.duration,
            columns,
            env: &state.env,
            time: time.as_deref(),
            workspace: workspace.as_ref(),
        };
        let left = render(&state.prompt.settings, &facts).left;
        let text = self
            .state
            .editor
            .fresh(&left, columns, &self.state.settings.history);
        self.write(text, false);
        self.finish(Job::Idle);
        Ok(())
    }

    fn complete(&mut self, line: &str, cursor: usize, origin: Origin) -> Halted<()> {
        let found = self.with_journal(|journal, state| {
            let (bindings, completions) = (&state.bindings, &state.settings.completions);
            complete(journal, line, cursor, state.scope(), bindings, completions)
        });
        let candidates = match found {
            Err(Halt::Missing) => return Err(Halt::Missing),
            Err(_) => vec![],
            Ok(candidates) => candidates,
        };
        self.finish(Job::Idle);
        if origin == Origin::Caller {
            self.out.push(Effect::Completed { candidates });
            return Ok(());
        }
        let listing = self.state.editor.complete(&candidates);
        let text = listing + &self.state.editor.render(&self.state.settings.history);
        self.write(text, false);
        Ok(())
    }
}
