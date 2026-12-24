use crate::jobs::now;
use crate::parser::{Operator, parse_line};
use crate::run::{Change, statement};
use crate::settings::{HISTORY, HISTORY_LIMIT};
use crate::shell::{Job, Origin, Run, Shell, Stage};
use crate::{Effect, Halt, Halted};
use serde_bytes::ByteBuf;
use topsi_core::journal::{Outcome, Stop};
use topsi_core::system::Call;

impl Shell {
    fn report(&mut self, halt: Halt) -> i32 {
        let (text, status) = match halt {
            Halt::Usage(message) => (format!("{message}\n"), 2),
            Halt::Failed(message) => (format!("{message} Type help for available commands.\n"), 1),
            Halt::Missing => (String::new(), 1),
        };
        self.write(text, true);
        status
    }

    pub fn run(&mut self, mut run: Run) -> Halted<()> {
        match run.stage {
            Stage::Begin => self.begin(&mut run)?,
            Stage::Statement => self.statement(&mut run)?,
            Stage::End => return self.end(&run),
        }
        if !self.state.exited {
            self.finish(Job::Run(run));
        }
        Ok(())
    }

    fn begin(&mut self, run: &mut Run) -> Halted<()> {
        let settings = &self.state.settings;
        let mut history = settings.history.clone();
        let remember = !run.line.trim().is_empty() && history.last() != Some(&run.line);
        if remember {
            history.push(run.line.clone());
            let skip = history.len().saturating_sub(HISTORY_LIMIT);
            history.drain(..skip);
        }
        let save = remember && settings.save_history;
        let (clock, saved) = self.with_journal(|journal, state| {
            let clock = now(journal.fetch(Call::Clock));
            let path = state.scope().place("STATE_DIR", HISTORY).filter(|_| save);
            let bytes = ByteBuf::from(history.join("\n").into_bytes());
            let saved = path.map(|path| journal.answer(Call::Write { path, bytes }));
            (clock, saved)
        });
        if saved == Some(Err(Stop::Missing)) {
            return Err(Halt::Missing);
        }
        run.started = clock?.0;
        if let Some(Ok(Outcome::Failed(error))) = saved {
            self.write(
                format!("History was not saved: {error}. Check storage.\n"),
                true,
            );
        }
        self.state.settings.history = history;
        match parse_line(&run.line, false) {
            Ok(statements) => run.statements = statements,
            Err(message) => self.state.status = self.report(Halt::Usage(message)),
        }
        run.stage = Stage::Statement;
        Ok(())
    }

    fn statement(&mut self, run: &mut Run) -> Halted<()> {
        let Some(step) = run.statements.get(run.index).cloned() else {
            run.stage = Stage::End;
            return Ok(());
        };
        let status = self.state.status;
        let skip = match step.after {
            Operator::Then => false,
            Operator::And => status != 0,
            Operator::Or => status == 0,
        };
        if !run.aborted && !skip {
            let result = self.with_journal(|journal, state| {
                statement(
                    journal,
                    &step,
                    state.scope(),
                    &state.settings,
                    &state.bindings,
                )
            });
            self.state.status = match result {
                Err(Halt::Missing) => return Err(Halt::Missing),
                Err(halt) => self.report(halt),
                Ok(outcome) => {
                    self.write(outcome.stdout, false);
                    self.write(outcome.stderr, true);
                    self.apply(outcome.change);
                    outcome.status
                }
            };
        }
        self.state.journal.forget();
        run.index += 1;
        run.killed = false;
        Ok(())
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::None => {}
            Change::Cwd(cwd) => {
                self.state.env.insert("PWD".into(), cwd.clone());
                self.state.cwd = cwd;
            }
            Change::Completion(source) => self.state.settings.completions.push(source),
            Change::Exit => {
                self.out.push(Effect::Exit { code: 0 });
                self.state.exited = true;
            }
        }
    }

    fn end(&mut self, run: &Run) -> Halted<()> {
        let clock = self.with_journal(|journal, _| now(journal.fetch(Call::Clock)))?;
        self.state.duration = clock.0 - run.started;
        if run.aborted {
            self.state.status = 130;
        }
        let status = self.state.status;
        let job = match run.origin {
            Origin::Editor => Job::Prompt,
            Origin::Caller => {
                self.out.push(Effect::Executed { status });
                Job::Idle
            }
            Origin::Args => {
                self.out.push(Effect::Exit { code: status });
                self.state.exited = true;
                Job::Idle
            }
        };
        self.finish(job);
        Ok(())
    }
}
