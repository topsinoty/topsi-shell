type Operator = ";" | "&&" | "||";
type Kind = "bare" | "quoted" | "variable";
interface Piece {
  readonly kind: Kind;
  readonly value: string;
}
export interface Word {
  readonly start: number;
  readonly pieces: ReadonlyArray<Piece>;
}
export interface Statement {
  readonly after: Operator;
  readonly words: ReadonlyArray<Word>;
}
interface Cursor {
  readonly line: string;
  readonly isPartial: boolean;
  position: number;
}
export class UsageError extends Error {}
const letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_";

function variableName(cursor: Cursor) {
  const { line } = cursor;
  const start = cursor.position;
  const key = line.at(start);

  if (key && letters.includes(key)) {
    cursor.position += 1;

    while (
      cursor.position < line.length &&
      `${letters}0123456789`.includes(line.charAt(cursor.position))
    ) {
      cursor.position += 1;
    }
  }

  return line.slice(start, cursor.position);
}

function variable(cursor: Cursor): Piece {
  const { line } = cursor;
  const begin = cursor.position;
  const first = line.at(begin);

  if (first === "(") {
    throw new UsageError("Command substitution is unavailable. Type the value directly.");
  }

  const isBraces = first === "{";

  if (isBraces) {
    cursor.position += 1;
  }

  const value = variableName(cursor);

  if (isBraces) {
    if (!value || line.at(cursor.position) !== "}") {
      throw new UsageError("Close the variable name with }.");
    }

    cursor.position += 1;
  }

  return value
    ? {
        value,
        kind: "variable",
      }
    : {
        kind: "quoted",
        value: "$",
      };
}

function readPiece(cursor: Cursor, isQuoted: boolean): Piece {
  const character = cursor.line.charAt(cursor.position);

  cursor.position += 1;

  if (character === "$") {
    return variable(cursor);
  }

  if (character === "\\") {
    if (cursor.position === cursor.line.length && !cursor.isPartial) {
      throw new UsageError("Finish the escaped character.");
    }

    const escaped = cursor.line.charAt(cursor.position);

    cursor.position += 1;

    return {
      kind: "quoted",
      value: escaped,
    };
  }

  return {
    kind: isQuoted ? "quoted" : "bare",
    value: character,
  };
}

function quotedParts(cursor: Cursor, quote: string): Array<Piece> {
  const pieces: Array<Piece> = [];

  cursor.position += 1;

  while (cursor.position < cursor.line.length && cursor.line.at(cursor.position) !== quote) {
    if (quote === "'") {
      pieces.push({
        kind: "quoted",
        value: cursor.line.charAt(cursor.position),
      });

      cursor.position += 1;
    } else {
      pieces.push(readPiece(cursor, true));
    }
  }

  if (cursor.position === cursor.line.length && !cursor.isPartial) {
    throw new UsageError(`Close the ${quote} quote and retry.`);
  }

  cursor.position += 1;

  return pieces;
}

const delimiters = " \t\r\n;|&<>";

function word(cursor: Cursor): Word {
  const start = cursor.position;
  const pieces: Array<Piece> = [];

  while (
    cursor.position < cursor.line.length &&
    !delimiters.includes(cursor.line.charAt(cursor.position))
  ) {
    const character = cursor.line.charAt(cursor.position);

    if (character === "'" || character === '"') {
      pieces.push(...quotedParts(cursor, character));
    } else {
      pieces.push(readPiece(cursor, false));
    }
  }

  return {
    start,
    pieces,
  };
}

export function wordText(input: Word, environment: Readonly<Record<string, string>>): string {
  return input.pieces
    .map((part) =>
      part.kind === "variable" && Object.hasOwn(environment, part.value)
        ? environment[part.value]
        : literal(part),
    )
    .join("");
}

function literal(part: Piece) {
  return part.kind === "variable" ? "" : part.value;
}

function operator(cursor: Cursor): Operator {
  const start = cursor.position;
  const { line } = cursor;
  const pair = line.slice(start, start + 2);

  if (pair === "&&" || pair === "||") {
    cursor.position += 2;

    return pair;
  }

  cursor.position += 1;

  switch (line.charAt(start)) {
    case ";": {
      return ";";
    }

    case "|": {
      throw new UsageError("Pipes are not supported. Use grep -c or grep -l.");
    }

    case "&": {
      throw new UsageError("Background jobs are unavailable. Open a second terminal.");
    }

    default: {
      throw new UsageError("Redirection is unavailable. Use open to edit a file.");
    }
  }
}

function skipSpaces(cursor: Cursor) {
  while (cursor.position < cursor.line.length && !cursor.line.charAt(cursor.position).trim()) {
    cursor.position += 1;
  }
}

export function parseLine(line: string, isPartial = false): Array<Statement> {
  if (line.length > 16_384) {
    throw new UsageError("Command too long. Use fewer arguments.");
  }

  const cursor: Cursor = {
    line,
    isPartial,
    position: 0,
  };

  let after: Operator = ";";
  const result: Array<Statement> = [];
  let words: Array<Word> = [];

  skipSpaces(cursor);

  while (cursor.position < line.length) {
    if (delimiters.includes(line.charAt(cursor.position))) {
      if (words.length === 0) {
        throw new UsageError("Type a command before the operator.");
      }

      result.push({
        after,
        words,
      });

      after = operator(cursor);
      words = [];
    } else {
      words.push(word(cursor));
    }

    skipSpaces(cursor);
  }

  if (isPartial || words.length > 0) {
    result.push({
      after,
      words,
    });

    return result;
  }

  if (after !== ";") {
    throw new UsageError(`Type a command after ${after}.`);
  }

  return result;
}
