import { escape as escapePattern, minimatch } from "minimatch";
import { normalize, sequence } from "../../foundation/src/index.ts";
import type { FileSystem } from "../../fs/src/index.ts";
import { UsageError, wordText, type Word } from "./parser.ts";

export interface Scope {
  readonly fs: FileSystem;
  readonly cwd: string;
  readonly env: Readonly<Record<string, string>>;
}

const matching = {
  nocomment: true,
  noext: true,
  noglobstar: true,
  nonegate: true,
  nobrace: true,
};

function hasPattern(value: string): boolean {
  return ["*", "?", "["].some((mark) => value.includes(mark));
}

export function resolveHome(value: string, environment: Scope["env"]): string {
  const home = environment["HOME"] ?? "/home/visitor";

  return value === "~" || value.startsWith("~/") ? home + value.slice(1) : value;
}

export function resolvePath(value: string, scope: Scope): string {
  return normalize(resolveHome(value, scope.env), scope.cwd);
}

function append(prefix: string, value: string) {
  const separator = prefix && !prefix.endsWith("/") ? "/" : "";

  return `${prefix}${separator}${value}`;
}

async function expandPart(prefix: string, pattern: string, scope: Scope): Promise<Array<string>> {
  const path = normalize(prefix || ".", scope.cwd);
  const info = await scope.fs.stat(path);

  if (info?.type !== "directory") {
    return [];
  }

  if (pattern === "." || pattern === "..") {
    return [append(prefix, pattern)];
  }

  const entries = await scope.fs.list(path);

  return entries
    .filter((item) => minimatch(item.name, pattern, matching))
    .map((item) => append(prefix, item.name));
}

async function matches(pattern: string, scope: Scope): Promise<Array<string>> {
  let paths = [pattern.startsWith("/") ? "/" : ""];
  const parts = pattern.split("/").filter(Boolean);

  if (parts.length > 64) {
    throw new UsageError("Glob is too deep. Specify a folder.");
  }

  await sequence(parts, async (part) => {
    const results = await Promise.all(paths.map((path) => expandPart(path, part, scope)));

    paths = results.flat();

    if (paths.length > 4096) {
      throw new UsageError("Too many matches. Narrow the glob.");
    }
  });

  return paths;
}

async function expand(word: Word, scope: Scope): Promise<Array<string>> {
  const plain = wordText(word, scope.env);
  const isTilde = word.pieces[0]?.kind === "bare";
  const value = isTilde ? resolveHome(plain, scope.env) : plain;

  if (word.pieces.every((piece) => !(piece.kind === "bare" && hasPattern(piece.value)))) {
    return [value];
  }

  const pattern = word.pieces
    .map((piece) =>
      piece.kind === "bare"
        ? piece.value
        : escapePattern(
            wordText(
              {
                start: 0,
                pieces: [piece],
              },
              scope.env,
            ),
          ),
    )
    .join("");

  const results = await matches(isTilde ? resolveHome(pattern, scope.env) : pattern, scope);

  return results.length > 0 ? results : [value];
}

export async function expandWords(
  words: ReadonlyArray<Word>,
  scope: Scope,
): Promise<Array<string>> {
  const expansions = await Promise.all(words.map((word) => expand(word, scope)));

  return expansions.flat();
}
