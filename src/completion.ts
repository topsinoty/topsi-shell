import * as z from "zod/mini";
import type { Patterns, Binding, Candidate, CompletionSource } from "./model.ts";
import { decode } from "../../core/src/index.ts";
import type { ProgramContext } from "../../kernel/src/index.ts";
import { parseLine, wordText } from "./parser.ts";
import { resolvePath } from "./expand.ts";
import { builtins, locate } from "./commands.ts";

type Suggestion = Readonly<{
  value: string;
  description: string;
}>;
type Query = Readonly<{
  context: ProgramContext;
  patterns: Patterns;
  parameters: ReadonlyArray<string>;
  bindings: ReadonlyArray<Binding>;
  prefix: string;
}>;
const profiles = "/srv/site/content/profiles";

function keys(value: unknown, base = "", depth = 0): Array<Suggestion> {
  if (!value || typeof value !== "object" || depth > 10) {
    return [];
  }

  const entries: Array<[string, unknown]> = Object.entries(value);

  return entries.flatMap(([key, item]) => {
    const path = base ? `${base}.${key}` : key;

    return [
      {
        value: path,
        description: typeof item,
      },
      ...keys(item, path, depth + 1),
    ];
  });
}

async function paths(query: Query, source: string) {
  const { context, prefix } = query;
  const start = prefix.slice(0, prefix.lastIndexOf("/") + 1);
  const directory = resolvePath(start || ".", context);
  const entries = await context.fs.list(directory);
  const [, glob] = source.split(":", 2);

  return entries
    .filter(
      (item) =>
        item.type === "directory" ||
        (source !== "dirs" && (!glob || query.patterns.minimatch(item.name, glob))),
    )
    .map((item) => ({
      value: `${start}${item.name}${item.type === "directory" ? "/" : ""}`,
      description: item.type,
    }));
}

async function sections(query: Query): Promise<Array<Suggestion>> {
  const directory = await query.context.fs.list(profiles);

  const values = await Promise.all(
    directory.map(async (item) => {
      const bytes = await query.context.fs.read(`${profiles}/${item.name}`);

      return z.object({ sections: z.array(z.string()) }).parse(JSON.parse(decode(bytes))).sections;
    }),
  );

  return [...new Set(values.flat())].map((value) => ({
    value,
    description: "Section",
  }));
}

async function fromSource(source: string, query: Query): Promise<Array<Suggestion>> {
  const { context, bindings, parameters } = query;

  switch (source) {
    case "commands": {
      return [...builtins, ...bindings].map((item) => ({
        value: item.name,
        description: item.description,
      }));
    }

    case "pids": {
      const entries = await context.fs.list("/proc");

      return Promise.all(
        entries.map(async (item) => ({
          value: item.name,
          description: decode(await context.fs.read(`/proc/${item.name}/cmdline`)),
        })),
      );
    }

    case "profiles": {
      const entries = await context.fs.list(profiles);

      return entries
        .filter((item) => item.name.endsWith(".json"))
        .map((item) => ({
          value: item.name.slice(0, -5),
          description: "CV profile",
        }));
    }

    case "sections": {
      return sections(query);
    }

    case "json-paths": {
      const path = parameters.find((item) => item.endsWith(".json"));

      if (!path) {
        return [];
      }

      const bytes = await context.fs.read(resolvePath(path, context));

      return keys(JSON.parse(decode(bytes)));
    }

    default: {
      return paths(query, source);
    }
  }
}

function staticSuggestions(binding: Binding, query: Query): Array<Suggestion> {
  const { prefix, parameters } = query;
  const options = prefix.startsWith("-") ? binding.flags : binding.subcommands;

  return options === undefined || (!prefix.startsWith("-") && parameters.length > 0)
    ? []
    : Object.entries(options).map(([value, description]) => ({
        value,
        description,
      }));
}

async function choices(
  command: string,
  query: Query,
  completions: ReadonlyArray<CompletionSource>,
) {
  const binding = locate(command, query.bindings, query.context);

  if (!binding) {
    return [];
  }

  const custom = completions.filter((item) => item.command === command);
  const source = binding.sources?.[query.parameters.length];
  const suggestions = staticSuggestions(binding, query);

  if (source) {
    suggestions.push(...(await fromSource(source, query)));
  }

  const additions = await Promise.all(
    custom.map(async (item) => {
      const extra = await fromSource(item.source, query);

      return extra.map((result) => ({
        value: result.value,
        description: item.description,
      }));
    }),
  );

  return [...suggestions, ...additions.flat()];
}

export async function completeInput(
  line: string,
  cursor: number,
  context: ProgramContext,
  patterns: Patterns,
  bindings: ReadonlyArray<Binding>,
  completions: ReadonlyArray<CompletionSource>,
): Promise<Array<Candidate>> {
  try {
    const input = line.slice(0, cursor);
    const last = parseLine(input, true).at(-1);
    const words = [...(last?.words ?? [])];
    const word = input.trimEnd() === input ? words.pop() : undefined;
    const start = word?.start ?? cursor;
    const prefix = word ? wordText(word, context.env) : "";
    const [command, ...parameters] = words.map((item) => wordText(item, context.env));

    const query = {
      context,
      patterns,
      prefix,
      bindings,
      parameters,
    };

    const values = command
      ? await choices(command, query, completions)
      : await fromSource("commands", query);

    const result = new Map<string, Candidate>();

    for (const item of values) {
      if (item.value.startsWith(prefix)) {
        result.set(item.value, {
          start,
          ...item,
        });
      }
    }

    return result.values().toArray();
  } catch {
    return [];
  }
}
