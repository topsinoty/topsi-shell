import type { ProgramContext } from "../../kernel/src/index.ts";
import type { Prompt } from "../../prompt/src/index.ts";
import type { Word } from "./parser.ts";

export interface CommandSpec {
  readonly name: string;
  readonly description: string;
  readonly usage: string;
  readonly flags?: Readonly<Record<string, string>>;
  readonly subcommands?: Readonly<Record<string, string>>;
  readonly sources?: ReadonlyArray<string>;
}
export interface Binding extends CommandSpec {
  readonly package: string;
  readonly path: string;
  readonly graphical?: boolean;
}
export interface Command {
  readonly spec: CommandSpec;
  readonly run: (
    parameters: ReadonlyArray<string>,
    context: ProgramContext,
  ) => Promise<number> | number;
}
export interface Candidate {
  readonly value: string;
  readonly description: string;
  readonly start: number;
}
export interface CompletionSource {
  readonly command: string;
  readonly source: string;
  readonly description: string;
}
export interface ShellOptions {
  commands(): ReadonlyArray<Binding>;
  connected?(pid: number, shell: Shell): void;
  prompt?(): Prompt;
  readonly now?: () => number;
  readonly interactive?: boolean;
}
export interface Shell {
  execute(line: string): Promise<number>;
  complete(line: string, cursor: number): Promise<ReadonlyArray<Candidate>>;
  interrupt(): void;
  suggest(prefix: string): string;
  history(): ReadonlyArray<string>;
  prompt(): Promise<{ left: string; right: string }>;
}
export interface Settings {
  readonly aliases: Map<string, ReadonlyArray<Word>>;
  readonly history: Array<string>;
  readonly completions: Array<CompletionSource>;
  readonly shouldSave: boolean;
}
