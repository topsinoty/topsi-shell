import assert from "node:assert/strict";
import { test } from "node:test";
import { controlKey, cursorKeys, rubout } from "../../foundation/src/index.ts";
import { createLineEditor, splitKeys, type Candidate, type Shell } from "../src/index.ts";

const { up, down, left, right, forwardDelete } = cursorKeys;
const catLine = "cat /srv/site/content/site.json";

function fixture(candidates: ReadonlyArray<Candidate> = []) {
  const executed: Array<string> = [];
  const history: Array<string> = [];
  const written: Array<string> = [];

  const shell: Shell = {
    execute(line) {
      executed.push(line);
      history.push(line);

      return Promise.resolve(0);
    },
    complete: () => Promise.resolve(candidates),
    interrupt: () => undefined,
    suggest: (prefix) =>
      history.findLast((line) => line.startsWith(prefix) && line !== prefix) ?? "",
    history: () => history,
    prompt: () =>
      Promise.resolve({
        left: "dir\n$ ",
        right: "",
      }),
  };

  const editor = createLineEditor(shell, {
    write(value) {
      written.push(value);
    },
  });

  return {
    editor,
    executed,
    written,
  };
}

void test("keys are split into characters and complete escape sequences", () => {
  assert.deepEqual(splitKeys(`ab${up}${forwardDelete}é`), ["a", "b", up, forwardDelete, "é"]);
});

void test("the line editor edits, submits and browses history", async () => {
  const { editor, executed, written } = fixture();

  await editor.start();
  assert.ok(written[0]?.endsWith("dir\n"));
  await editor.input(`echo xy${left}${left}${rubout}Z\r`);
  assert.deepEqual(executed, ["echoZxy"]);
  await editor.input(`ls\r${up}${up}\r`);
  assert.deepEqual(executed, ["echoZxy", "ls", "echoZxy"]);
  await editor.input(`${up}${down}tail${controlKey("a")}${controlKey("k")}pwd\r`);
  assert.deepEqual(executed.at(-1), "pwd");
});

void test("a fish style suggestion is accepted with the right arrow", async () => {
  const { editor, executed, written } = fixture();

  await editor.start();
  await editor.input(`${catLine}\r`);
  await editor.input("ca");
  assert.ok(written.at(-1)?.includes("[2mt /srv/site/content/site.json"));
  await editor.input(`${right}\r`);

  assert.deepEqual(executed, [catLine, catLine]);
});

void test("tab completes one candidate, a shared prefix, or lists choices", async () => {
  const single = fixture([
    {
      value: "check",
      description: "",
      start: 0,
    },
  ]);

  await single.editor.input("ch\t\r");
  assert.deepEqual(single.executed, ["check "]);

  const many = fixture([
    {
      value: "profile",
      description: "",
      start: 0,
    },
    {
      value: "profiles/",
      description: "",
      start: 0,
    },
  ]);

  await many.editor.input("p\t");
  await many.editor.input("\t");
  assert.ok(many.written.some((value) => value.includes("profile  profiles/")));
});

void test("cancel abandons the line and input during a command is left to the command", async () => {
  const { editor, executed, written } = fixture();

  await editor.start();
  await editor.input("partial");
  await editor.cancel();
  assert.ok(written.some((value) => value.startsWith("^C")));
  await editor.input("\r");
  assert.deepEqual(executed, []);
});
