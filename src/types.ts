import type { ProgramContext, Output } from "../../kernel/src/index.ts";
import type { ShellOptions, Binding, Settings, Shell, Patterns } from "./model.ts";

import type { FileSystem } from "../../fs/src/index.ts";

export type Operator = ";" | "&&" | "||";

export type Kind = "bare" | "quoted" | "variable";

export type Piece = Readonly<{
  kind: Kind;
  value: string;
}>;

export type Word = Readonly<{
  start: number;
  pieces: ReadonlyArray<Piece>;
}>;

export type Statement = Readonly<{
  after: Operator;
  words: ReadonlyArray<Word>;
}>;

export interface Cursor {
  readonly line: string;
  readonly isPartial: boolean;
  position: number;
}

export type Subject = Readonly<{
  name: string;
  usage: string;
  args: ReadonlyArray<string>;
}>;

export type Scope = Readonly<{
  fs: FileSystem;
  cwd: string;
  env: Readonly<Record<string, string>>;
}>;

export type Expansion = Scope & Readonly<{ patterns: Patterns }>;

export type Suggestion = Readonly<{
  value: string;
  description: string;
}>;

export type Query = Readonly<{
  context: ProgramContext;
  patterns: Patterns;
  parameters: ReadonlyArray<string>;
  bindings: ReadonlyArray<Binding>;
  prefix: string;
}>;

export interface LineEditor {
  start(): Promise<void>;
  input(data: string): Promise<void>;
  cancel(): Promise<void>;
  busy(): boolean;
}

export interface Session {
  readonly shell: Shell;
  readonly output: Output;
  readonly columns: () => number;
  line: string;
  cursor: number;
  browse: number;
  draft: string;
  prompt: string;
  isBusy: boolean;
}

export type Invocation = Readonly<{
  context: ProgramContext;
  patterns: ShellOptions["patterns"];
  bindings: ReadonlyArray<Binding>;
  settings: Settings;
  signal: AbortSignal;
}>;
