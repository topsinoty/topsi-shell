import type { FileSystem } from "../../fs/src/index.ts";

export interface CommandResult {
  readonly code: number;
  readonly output: string;
}
export interface Shell {
  run(line: string): Promise<CommandResult>;
}

function words(line: string): Array<string> {
  const result: Array<string> = [];
  let value = "";
  let quote = "";

  for (const char of line.trim()) {
    if (char === quote) {
      quote = "";
    } else if (!quote && (char === '"' || char === "'")) {
      quote = char;
    } else if (!quote && char === " ") {
      if (value) {
        result.push(value);
        value = "";
      }
    } else {
      value += char;
    }
  }

  if (value) {
    result.push(value);
  }

  return result;
}

function success(output: string): CommandResult {
  return {
    output,
    code: 0,
  };
}

export function createShell(fs: FileSystem, initialDirectory = "/home/visitor"): Shell {
  let cwd = initialDirectory;

  return {
    async run(line) {
      const [command, ...parameters] = words(line);
      const [path = cwd] = parameters;

      switch (command) {
        case undefined: {
          return success("");
        }

        case "pwd": {
          return success(cwd);
        }

        case "echo": {
          return success(parameters.join(" "));
        }

        case "cat": {
          try {
            return success(new TextDecoder().decode(await fs.read(path)));
          } catch {
            return {
              code: 1,
              output: `cat: ${path}: not found`,
            };
          }
        }

        case "ls": {
          const entries = await fs.list(path);

          return success(entries.map((entry) => entry.name).join("  "));
        }

        case "cd": {
          cwd = path;

          return success("");
        }

        default: {
          return {
            code: 127,
            output: `${command}: command not found`,
          };
        }
      }
    },
  };
}
