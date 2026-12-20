import { parse } from "smol-toml";
import * as z from "zod/mini";
import { decode, messageOf } from "../../core/src/index.ts";
import type { ProgramContext } from "../../kernel/src/index.ts";
import { parseLine } from "./parser.ts";
import type { Word } from "./types.ts";
import type { CompletionSource, Settings } from "./model.ts";

export const home = "/home/visitor";
export const historyPath = `${home}/.history`;
const fields = z.record(z.string(), z.string());

const completion = z.strictObject({
  command: z.string(),
  source: z.string(),
  description: z.string(),
});

const config = z.strictObject({
  save_history: z.optional(z.boolean()),
  env: z.optional(fields),
  alias: z.optional(fields),
  complete: z.optional(z.array(completion)),
});

export async function readSettings(context: ProgramContext, name: string) {
  const paths = [`/etc/${name}.toml`, `${home}/.config/${name}.toml`];

  const sources = await Promise.all(
    paths.map(async (path) => {
      const info = await context.fs.stat(path);

      return info
        ? {
            path,
            text: decode(await context.fs.read(path)),
          }
        : undefined;
    }),
  );

  return sources.filter(Boolean);
}

function aliasesFor(entries: Record<string, string>) {
  const aliases = new Map<string, ReadonlyArray<Word>>();

  for (const [name, value] of Object.entries(entries)) {
    const [first, second] = parseLine(value);

    if (!first || second) {
      throw new Error(`Invalid alias ${name}. Use a single command.`);
    }

    aliases.set(name, first.words);
  }

  return aliases;
}

async function loadHistory(context: ProgramContext) {
  if (!(await context.fs.stat(historyPath))) {
    return [];
  }

  const history = decode(await context.fs.read(historyPath));

  return history.split("\n").filter(Boolean).slice(-500);
}

export async function shellSettings(context: ProgramContext): Promise<Settings> {
  const { env } = context;
  const completions: Array<CompletionSource> = [];
  const aliases = new Map<string, ReadonlyArray<Word>>();
  let shouldSave = false;
  const sources = await readSettings(context, "shell");

  for (const file of sources) {
    try {
      const values = config.parse(parse(file.text));
      const added = aliasesFor(values.alias ?? {});

      for (const [name, words] of added) {
        aliases.set(name, words);
      }

      Object.assign(env, values.env);
      completions.push(...(values.complete ?? []));
      shouldSave = values.save_history ?? shouldSave;
    } catch (error) {
      context.stderr.write(`${file.path}: ${messageOf(error)}. Check the TOML settings.\n`);
    }
  }

  env["HOME"] = home;
  env["PWD"] = context.cwd;
  env["PATH"] ??= "/usr/local/bin:/usr/bin:/bin:~/.local/bin";
  env["PS1"] ??= "\\w $ ";
  const history = shouldSave ? await loadHistory(context) : [];

  return {
    history,
    aliases,
    completions,
    shouldSave,
  };
}
