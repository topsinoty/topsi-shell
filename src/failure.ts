import { messageOf, parentOf } from "../../foundation/src/index.ts";
import { UsageError } from "./parser.ts";

interface Subject {
  readonly name: string;
  readonly usage: string;
  readonly args: ReadonlyArray<string>;
}

const explanations = new Map<string, (target: string, subject: Subject) => string>([
  [
    "NOT_FOUND",
    (target, subject) =>
      subject.name === "kill"
        ? `No process ${target}. Type ps to list processes.`
        : `${target} does not exist. Type ls ${parentOf(target)} to see what is there.`,
  ],
  [
    "PERMISSION_DENIED",
    (target) => `${target} cannot be changed here. Your own files live in /home/visitor and /srv.`,
  ],
  [
    "READ_ONLY",
    (target) => `${target} is read-only. Your own files live in /home/visitor and /srv.`,
  ],
  ["IS_DIRECTORY", (target) => `${target} is a folder. Type ls ${target} to see inside.`],
  [
    "NOT_DIRECTORY",
    (target) => `${target} is a file, not a folder. Type cat ${target} to read it.`,
  ],
  ["ALREADY_EXISTS", (target) => `${target} already exists. Type open ${target} to edit it.`],
  ["NOT_EMPTY", (target) => `${target} is not empty. Remove the files inside first.`],
  [
    "INVALID_PATH",
    (target) => `${target} is not a valid path. Use letters, digits, dots and slashes.`,
  ],
  ["ROOT_DIRECTORY", () => "The root folder cannot be removed."],
  ["CONFLICT", () => "Another change landed first. Run the command again."],
  ["REVISION_CONFLICT", () => "Another tab saved first. Run the command again."],
  ["REVISION_LOCKED", () => "Another tab is editing your files. Close it or keep working there."],
  ["UNAVAILABLE", () => "Storage is unavailable. Type export --zip to keep your changes."],
  ["CANCELLED", () => "Cancelled."],
  ["BUSY", () => "That is busy right now. Try again in a moment."],
]);

export function describeFailure(error: unknown, subject: Subject) {
  const message = messageOf(error);

  if (error instanceof UsageError) {
    return message.startsWith("Use ")
      ? `${subject.name}: ${message}`
      : `${subject.name}: ${message}. Use ${subject.usage}`;
  }

  const explain = explanations.get(message);
  const target = subject.args.findLast((value) => !value.startsWith("-")) ?? "";

  return explain
    ? `${subject.name}: ${explain(target, subject)}`
    : `${subject.name}: ${message}. Type man ${subject.name} for help.`;
}
