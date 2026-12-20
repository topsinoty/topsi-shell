import { encode, messageOf, sequence } from "../../core/src/index.ts";
import type { Program, ProgramContext, Registration } from "../../kernel/src/index.ts";
import { builtin, locate } from "./commands.ts";
import { completeInput } from "./completion.ts";
import { createLineEditor } from "./line.ts";
import { expandWords, resolvePath } from "./expand.ts";
import type { Binding, Settings, Shell, ShellOptions } from "./model.ts";
import { parseLine, wordText, UsageError, type Statement } from "./parser.ts";
import { renderPrompt } from "./prompt.ts";
import { historyPath, shellSettings } from "./settings.ts";

function shouldRun(step: Statement, status: number): boolean {
  return step.after === ";" || (step.after === "&&" ? status === 0 : status !== 0);
}

function report(context: ProgramContext, error: unknown): number {
  if (context.signal.aborted) {
    return 130;
  }

  const hint = error instanceof UsageError ? "" : " Type help for available commands.";

  context.stderr.write(`${messageOf(error)}${hint}\n`);

  return error instanceof UsageError ? 2 : 1;
}

function parametersFor(step: Statement, { context, settings, patterns }: Invocation) {
  const [first, ...rest] = step.words;
  const name = first ? wordText(first, context.env) : "";
  const alias = settings.aliases.get(name);

  return expandWords(alias ? [...alias, ...rest] : step.words, {
    fs: context.fs,
    cwd: context.cwd,
    env: context.env,
    patterns,
  });
}

type Invocation = Readonly<{
  context: ProgramContext;
  patterns: ShellOptions["patterns"];
  bindings: ReadonlyArray<Binding>;
  settings: Settings;
  signal: AbortSignal;
}>;

async function run(step: Statement, input: Invocation): Promise<number> {
  const { context, bindings, settings, signal } = input;
  const [name, ...parameters] = await parametersFor(step, input);

  if (!name) {
    return 0;
  }

  const command = locate(name, bindings, context);

  if (!command) {
    const exists = name.includes("/") && (await context.fs.stat(resolvePath(name, context)));

    context.stderr.write(
      `${name}: ${exists ? "not executable" : "command not found"}. Type help to list commands.\n`,
    );

    return exists ? 126 : 127;
  }

  if (command.path.startsWith("builtin:")) {
    return builtin(name, parameters, context, settings, bindings);
  }

  const { cwd, env, stdin, stdout, stderr } = context;

  const ticket = await context.sys.spawn(command.path, parameters, {
    cwd,
    env,
    stdin,
    stdout,
    stderr,
    ...(!command.graphical && { signal }),
  });

  if (command.graphical) {
    return (await ticket.ready) ? 0 : 1;
  }

  const outcome = await context.sys.wait(ticket.pid);

  return outcome.code;
}

async function remember(line: string, settings: Settings, context: ProgramContext) {
  if (!line.trim() || settings.history.at(-1) === line) {
    return;
  }

  settings.history.push(line);

  if (settings.history.length > 500) {
    settings.history.shift();
  }

  if (settings.shouldSave) {
    try {
      await context.fs.write(historyPath, encode(settings.history.join("\n")));
    } catch (error) {
      context.stderr.write(`History was not saved: ${messageOf(error)}. Check storage.\n`);
    }
  }
}

export async function createShell(context: ProgramContext, options: ShellOptions): Promise<Shell> {
  const settings = await shellSettings(context);
  const now = options.now ?? Date.now;
  const { prompt } = options;
  const foreground: { job?: AbortController } = {};
  let status = 0;
  let duration = 0;

  async function execute(line: string) {
    if (foreground.job) {
      throw new Error("BUSY");
    }

    const job = new AbortController();

    foreground.job = job;
    const start = now();

    try {
      await remember(line, settings, context);
      const steps = parseLine(line);

      await sequence(steps, async (step) => {
        if (context.signal.aborted || job.signal.aborted || !shouldRun(step, status)) {
          return;
        }

        try {
          status = await run(step, {
            context,
            settings,
            patterns: options.patterns,
            bindings: options.commands(),
            signal: job.signal,
          });
        } catch (error) {
          status = report(context, error);
        }
      });
    } catch (error) {
      status = report(context, error);
    } finally {
      duration = now() - start;
      delete foreground.job;
    }

    if (job.signal.aborted) {
      status = 130;
    }

    return status;
  }

  return {
    execute,
    complete: (line, cursor) =>
      completeInput(
        line,
        cursor,
        context,
        options.patterns,
        options.commands(),
        settings.completions,
      ),
    interrupt: () => {
      foreground.job?.abort();
    },
    history: () => [...settings.history],
    suggest(prefix) {
      return prefix
        ? (settings.history.findLast((line) => line.startsWith(prefix) && line !== prefix) ?? "")
        : "";
    },
    prompt: () => renderPrompt(context, prompt, status, duration),
  };
}

export function shellProgram(options: ShellOptions): Program {
  let session: Shell | undefined;

  return {
    async start(context) {
      const shell = await createShell(context, options);

      session = shell;
      options.connected?.(context.pid, shell);

      const editor =
        options.interactive && context.args.length === 0
          ? createLineEditor(shell, context.stdout, () => Number(context.env["COLUMNS"] ?? "80"))
          : undefined;

      context.stdin.onInterrupt(() => {
        if (editor && !editor.busy()) {
          void editor.cancel();
        } else {
          shell.interrupt();
        }
      });

      context.stdin.onResize((columns, rows) => {
        context.env["COLUMNS"] = String(columns);
        context.env["LINES"] = String(rows);
      });

      context.ready();

      if (editor) {
        context.stdin.onData((data) => {
          void editor.input(data);
        });

        await editor.start();
      }

      const [line] = context.args;

      if (line !== undefined) {
        context.exit(await shell.execute(line));
      }
    },
    stop() {
      session?.interrupt();
    },
  };
}

export function shellDefinition(version: string): Registration {
  return {
    version,
    name: "sh",
    package: "shell",
    kind: "session",
    system: true,
    canSpawn: true,
    canChdir: true,
    read: ["/"],
    write: [historyPath],
    uses: ["desktop@1", "workspace@1", "prompt@1"],
  };
}

export function shellRegistration(options: ShellOptions): Registration {
  return {
    ...shellDefinition("local"),
    create: () => shellProgram(options),
  };
}
