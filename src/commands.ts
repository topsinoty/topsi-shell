import { csi, normalize, parentOf } from "../../foundation/src/index.ts";
import { describeFailure } from "./failure.ts";
import type { Program, ProgramContext, Registration } from "../../kernel/src/index.ts";
import { resolvePath, type Scope } from "./expand.ts";
import { UsageError } from "./parser.ts";
import type { Binding, Command, CompletionSource, Settings } from "./model.ts";
import { home } from "./settings.ts";

export { escapeCode } from "../../foundation/src/index.ts";
export const clearScreen = `${csi}2J`;

const builtinSpecs = [
  ["cd", "cd [folder]", "Change directory", "dirs"],
  ["clear", "clear", "Clear the terminal"],
  ["complete", "complete -c command -a source -d description", "Add a completion source"],
  ["help", "help [command]", "Show available commands", "commands"],
  ["exit", "exit", "Close this shell"],
  ["logout", "logout", "Leave the desktop"],
];

export const builtins: ReadonlyArray<Binding> = builtinSpecs.map(
  ([name = "", usage = "", description = "", source]) => ({
    name,
    usage,
    description,
    package: "shell",
    path: `builtin:${name}`,
    sources: source ? [source] : [],
  }),
);

export function locate(
  command: string,
  bindings: ReadonlyArray<Binding>,
  scope: Scope,
): Binding | undefined {
  if (command.includes("/")) {
    const path = resolvePath(command, scope);

    return bindings.find((item) => item.path === path || item.path === `${path}.ts`);
  }

  const internal = builtins.find((item) => item.name === command);

  if (internal) {
    return internal;
  }

  const search = (scope.env["PATH"] ?? "").split(":").filter(Boolean);

  for (const prefix of search) {
    const directory = resolvePath(prefix, scope);

    const target = bindings.find(
      (item) => item.name === command && parentOf(item.path) === directory,
    );

    if (target) {
      return target;
    }
  }

  return undefined;
}

function completion(parameters: ReadonlyArray<string>): CompletionSource {
  function value(flag: string) {
    const index = parameters.indexOf(flag);
    const argument = parameters[index + 1];

    if (index === -1 || !argument) {
      throw new UsageError("Use complete -c command -a source -d description");
    }

    return argument;
  }

  return {
    command: value("-c"),
    source: value("-a"),
    description: value("-d"),
  };
}

export function describe(binding: Binding) {
  const { usage, description, path, flags, subcommands } = binding;

  const rows = Object.entries({
    ...subcommands,
    ...flags,
  }).map(([name, value]) => `  ${name}  ${value}`);

  return [usage, description, `${binding.package} · ${path}`, ...rows].join("\n");
}

function help(context: ProgramContext, bindings: ReadonlyArray<Binding>, command?: string) {
  if (command) {
    const target = locate(command, bindings, context);

    if (!target) {
      throw new UsageError("Unknown command. Type help to see all commands.");
    }

    context.stdout.write(`${describe(target)}\n`);

    return;
  }

  const list = [...builtins, ...bindings].map(
    (item) => `${item.name.padEnd(12)}${item.description}`,
  );

  context.stdout.write(`${list.join("\n")}\n`);
}

export async function builtin(
  command: string,
  parameters: ReadonlyArray<string>,
  context: ProgramContext,
  settings: Settings,
  bindings: ReadonlyArray<Binding>,
): Promise<number> {
  const [first] = parameters;

  switch (command) {
    case "cd": {
      if (parameters.length > 1) {
        throw new UsageError("Use cd [folder].");
      }

      const path = first ? resolvePath(first, context) : home;

      await context.sys.chdir(path);
      context.env["PWD"] = context.cwd;
      break;
    }

    case "clear": {
      context.stdout.write(clearScreen);
      break;
    }

    case "complete": {
      settings.completions.push(completion(parameters));
      break;
    }

    case "help": {
      help(context, bindings, first);
      break;
    }

    case "exit": {
      context.exit(0);
      break;
    }

    case "logout": {
      const handle = await context.request("session@1");

      try {
        await handle.call("execute", {
          name: "logout",
          args: [],
        });
      } finally {
        handle.close();
      }

      break;
    }

    default: {
      throw new UsageError("Type help for available commands.");
    }
  }

  return 0;
}

export function commandProgram(command: Command): Program {
  const { spec } = command;

  return {
    async start(context) {
      context.ready();

      try {
        const code = await command.run(context.args, context);

        context.exit(code);
      } catch (error) {
        context.stderr.write(
          `${describeFailure(error, {
            name: spec.name,
            usage: spec.usage,
            args: context.args,
          })}\n`,
        );

        context.exit(error instanceof UsageError ? 2 : 1);
      }
    },
    stop: () => undefined,
  };
}

export function commandDefinition(binding: Binding, version: string): Registration {
  return {
    name: normalize(binding.path),
    package: binding.package,
    version,
    kind: "command",
    system: true,
    read: ["/"],
    ...binding.grants,
  };
}

export function commandRegistration(binding: Binding, command: Command): Registration {
  return {
    ...commandDefinition(binding, "local"),
    create: () => commandProgram(command),
  };
}
