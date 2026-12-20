import type * as minimatch from "minimatch";
import type { Grants, ProgramContext } from "../../kernel/src/index.ts";
import type { Prompt } from "../../prompt/src/index.ts";
import type { Word } from "./parser.ts";

export type CommandSpec = Readonly<{
  grants?: Grants;
  globals?: ReadonlyArray<string>;
  name: string;
  description: string;
  usage: string;
  flags?: Readonly<Record<string, string>>;
  subcommands?: Readonly<Record<string, string>>;
  sources?: ReadonlyArray<string>;
}>;
export type Binding = CommandSpec &
  Readonly<{
    package: string;
    path: string;
    graphical?: boolean;
  }>;
export type Command = Readonly<{
  spec: CommandSpec;
  run: (parameters: ReadonlyArray<string>, context: ProgramContext) => Promise<number> | number;
}>;
export type Candidate = Readonly<{
  value: string;
  description: string;
  start: number;
}>;
export type CompletionSource = Readonly<{
  command: string;
  source: string;
  description: string;
}>;
export type PromptRenderer = (
  state: Parameters<Prompt["render"]>[0],
  sources: Parameters<Prompt["configure"]>[0],
) => Promise<ReturnType<Prompt["render"]>>;
export type Patterns = Pick<typeof minimatch, "escape" | "minimatch">;

export type ShellOptions = Readonly<{
  patterns: Patterns;
  commands(): ReadonlyArray<Binding>;
  connected?(pid: number, shell: Shell): void;
  prompt?: PromptRenderer;
  now?: () => number;
  interactive?: boolean;
}>;
export interface Shell {
  execute(line: string): Promise<number>;
  complete(line: string, cursor: number): Promise<ReadonlyArray<Candidate>>;
  interrupt(): void;
  suggest(prefix: string): string;
  history(): ReadonlyArray<string>;
  prompt(): Promise<{ left: string; right: string }>;
}
export type Settings = Readonly<{
  aliases: Map<string, ReadonlyArray<Word>>;
  history: Array<string>;
  completions: Array<CompletionSource>;
  shouldSave: boolean;
}>;
