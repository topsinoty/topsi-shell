import {
  backspaceKey,
  controlKey,
  csi,
  cursorKeys,
  rubout,
  escapeCode,
  messageOf,
  sequence,
} from "../../foundation/src/index.ts";
import type { Output } from "../../kernel/src/index.ts";
import type { Candidate, Shell } from "./model.ts";

export interface LineEditor {
  start(): Promise<void>;
  input(data: string): Promise<void>;
  cancel(): Promise<void>;
  busy(): boolean;
}

interface Session {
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

function isFinal(char: string) {
  return char >= "@" && char <= "~";
}

function sequenceEnd(data: string, start: number) {
  let end = start + 2;

  while (end < data.length && !isFinal(data.charAt(end))) {
    end += 1;
  }

  return end + 1;
}

export function splitKeys(data: string): Array<string> {
  const result: Array<string> = [];
  let index = 0;

  while (index < data.length) {
    const next = data.slice(index, index + 2);

    if (next === csi || next === `${escapeCode}O`) {
      const end = sequenceEnd(data, index);

      result.push(data.slice(index, end));
      index = end;
    } else {
      const char = String.fromCodePoint(data.codePointAt(index) ?? 0);

      result.push(char);
      index += char.length;
    }
  }

  return result;
}

function isPrintable(value: string) {
  return value >= " " && value !== rubout && !value.startsWith(escapeCode);
}

function commonPrefix(values: ReadonlyArray<string>) {
  const [first = ""] = values;
  let length = first.length;

  for (const value of values) {
    while (!value.startsWith(first.slice(0, length))) {
      length -= 1;
    }
  }

  return first.slice(0, length);
}

function suggestion(session: Session) {
  const { line, cursor, shell } = session;

  return line !== "" && cursor === line.length ? shell.suggest(line).slice(line.length) : "";
}

function render(session: Session) {
  const rest = suggestion(session);
  const back = session.line.length - session.cursor + rest.length;
  const hint = rest ? `${csi}2m${rest}${csi}0m` : "";
  const move = back > 0 ? `${csi}${String(back)}D` : "";

  session.output.write(`\r${csi}K${session.prompt}${session.line}${hint}${move}`);
}

function replace(session: Session, line: string, cursor = line.length) {
  session.line = line;
  session.cursor = cursor;
}

function insert(session: Session, text: string) {
  const { line, cursor } = session;

  replace(session, line.slice(0, cursor) + text + line.slice(cursor), cursor + text.length);
}

function erase(session: Session, start: number, end: number) {
  const { line } = session;

  replace(session, line.slice(0, start) + line.slice(end), start);
}

async function fresh(session: Session) {
  const { left } = await session.shell.prompt();
  const split = left.lastIndexOf("\n");
  const pad = " ".repeat(Math.max(session.columns() - 1, 0));

  session.output.write(`${csi}2m%${csi}0m${pad}\r${csi}K${left.slice(0, split + 1)}`);
  session.prompt = left.slice(split + 1);
  session.browse = -1;
  session.draft = "";
  replace(session, "");
  render(session);
}

function history(session: Session, step: number) {
  const entries = session.shell.history();
  const browse = Math.min(Math.max(session.browse + step, -1), entries.length - 1);

  if (browse === session.browse) {
    return;
  }

  if (session.browse === -1) {
    session.draft = session.line;
  }

  session.browse = browse;
  replace(session, browse === -1 ? session.draft : (entries.at(-1 - browse) ?? ""));
}

function apply(session: Session, candidate: Candidate) {
  const { line, cursor } = session;
  const { value, start } = candidate;
  const tail = value.endsWith("/") ? "" : " ";

  replace(
    session,
    line.slice(0, start) + value + tail + line.slice(cursor),
    start + value.length + tail.length,
  );
}

async function complete(session: Session) {
  const candidates = await session.shell.complete(session.line, session.cursor);
  const [first] = candidates;

  if (!first) {
    return;
  }

  if (candidates.length === 1) {
    apply(session, first);

    return;
  }

  const values = candidates.map((item) => item.value);
  const prefix = commonPrefix(values);
  const current = session.line.slice(first.start, session.cursor);

  if (prefix.length > current.length) {
    insert(session, prefix.slice(current.length));
  } else {
    session.output.write(`\n${values.join("  ")}\n`);
  }
}

async function submit(session: Session) {
  const { line, shell, output } = session;

  output.write(`${csi}K\n`);

  if (line.trim()) {
    session.isBusy = true;

    try {
      await shell.execute(line);
    } finally {
      session.isBusy = false;
    }
  }

  await fresh(session);
}

function right(session: Session) {
  const rest = suggestion(session);

  if (rest) {
    insert(session, rest);
  } else {
    session.cursor = Math.min(session.cursor + 1, session.line.length);
  }
}

function toStart(session: Session) {
  session.cursor = 0;
}

function toEnd(session: Session) {
  session.cursor = session.line.length;
}

const edits = new Map<string, (session: Session) => void>([
  [
    cursorKeys.up,
    (session) => {
      history(session, 1);
    },
  ],
  [
    cursorKeys.down,
    (session) => {
      history(session, -1);
    },
  ],
  [cursorKeys.right, right],
  [
    cursorKeys.left,
    (session) => {
      session.cursor = Math.max(session.cursor - 1, 0);
    },
  ],
  [cursorKeys.home, toStart],
  [cursorKeys.end, toEnd],
  [controlKey("a"), toStart],
  [controlKey("e"), toEnd],
  [
    cursorKeys.forwardDelete,
    (session) => {
      erase(session, session.cursor, session.cursor + 1);
    },
  ],
  [
    rubout,
    (session) => {
      erase(session, Math.max(session.cursor - 1, 0), session.cursor);
    },
  ],
  [
    backspaceKey,
    (session) => {
      erase(session, Math.max(session.cursor - 1, 0), session.cursor);
    },
  ],
  [
    controlKey("k"),
    (session) => {
      erase(session, session.cursor, session.line.length);
    },
  ],
  [
    controlKey("u"),
    (session) => {
      erase(session, 0, session.cursor);
    },
  ],
  [
    controlKey("l"),
    (session) => {
      session.output.write(`${csi}2J${csi}H`);
    },
  ],
]);

async function press(session: Session, value: string) {
  if (value === "\r" || value === "\n") {
    await submit(session);

    return;
  }

  if (value === "\t") {
    await complete(session);
  } else if (isPrintable(value)) {
    insert(session, value);
  } else {
    edits.get(value)?.(session);
  }

  render(session);
}

export function createLineEditor(
  shell: Shell,
  output: Output,
  columns: () => number = () => 80,
): LineEditor {
  const session: Session = {
    shell,
    output,
    columns,
    line: "",
    cursor: 0,
    browse: -1,
    draft: "",
    prompt: "",
    isBusy: false,
  };

  let queue = Promise.resolve();

  async function chain(previous: Promise<void>, task: () => Promise<void>) {
    await previous;

    try {
      await task();
    } catch (error) {
      output.write(`\n${messageOf(error)}\n`);
    }
  }

  async function enqueue(task: () => Promise<void>) {
    queue = chain(queue, task);
    await queue;
  }

  return {
    start: async () => enqueue(async () => fresh(session)),
    busy: () => session.isBusy,
    async input(data) {
      if (!session.isBusy) {
        await enqueue(async () =>
          sequence(splitKeys(data), async (value) => press(session, value)),
        );
      }
    },
    cancel: async () =>
      enqueue(async () => {
        output.write(`^C${csi}K\n`);
        await fresh(session);
      }),
  };
}
