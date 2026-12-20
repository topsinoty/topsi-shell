import * as patterns from "minimatch";
import assert from "node:assert/strict";
import { test } from "node:test";
import { encode } from "../../core/src/index.ts";
import { createFs } from "../../fs/src/index.ts";
import { parseLine, expandWords } from "../src/index.ts";

const directory = "/home/visitor";

const scope = {
  patterns,
  fs: createFs({
    "/home/visitor/files/first.md": encode("one"),
    "/home/visitor/files/second.md": encode("two"),
    "/home/visitor/files/.hidden.md": encode("hidden"),
    "/home/visitor/files/else.txt": encode("other"),
  }),
  cwd: directory,
  env: {
    HOME: directory,
    VALUE: "a; echo injected && *",
  },
};

void test("variables and quoted metacharacters stay data, including empty and adjacent quotes", async () => {
  const variable = "HOME";
  const [call] = parseLine(`echo "$VALUE" '$VALUE' '' a"b"c \${${variable}}/file ~ '$HOME' "*"`);

  assert.ok(call);
  const words = await expandWords(call.words, scope);

  assert.deepEqual(words, [
    "echo",
    scope.env.VALUE,
    "$VALUE",
    "",
    "abc",
    `${directory}/file`,
    directory,
    "$HOME",
    "*",
  ]);
});

void test("operators compose commands without re-parsing arguments", () => {
  const steps = parseLine("bad && echo skipped ||echo 'a||b';echo ok;");

  assert.deepEqual(
    steps.map((step) => step.after),
    [";", "&&", "||", ";"],
  );

  assert.throws(() => parseLine("a | b"), {
    message: "Pipes are not supported. Use grep -c or grep -l.",
  });

  for (const line of [
    "echo x > y",
    "echo x &",
    ";x",
    "a &&",
    "echo ${",
    "echo 'bad",
    "a ||;b",
    "echo $(date)",
  ]) {
    assert.throws(() => parseLine(line));
  }
});

void test("glob expansion walks the virtual filesystem with quote and dotfile semantics", async () => {
  const [step] = parseLine(
    "ls files/*.md files/[sf]*.md fi?es/*.txt files/nothing* 'files/*.md' files/.*",
  );

  assert.ok(step);

  assert.deepEqual(await expandWords(step.words, scope), [
    "ls",
    "files/first.md",
    "files/second.md",
    "files/first.md",
    "files/second.md",
    "files/else.txt",
    "files/nothing*",
    "files/*.md",
    "files/.hidden.md",
  ]);
});
