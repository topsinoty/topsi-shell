import assert from "node:assert/strict";
import { test } from "node:test";
import { createFs } from "../../fs/src/index.ts";
import { createShell } from "../src/index.ts";

void test("shell runs commands against the fs contract", async () => {
  const fs = createFs({ "/home/visitor/readme.txt": new TextEncoder().encode("hello") });
  const shell = createShell(fs);

  const pwd = await shell.run("pwd");

  assert.equal(pwd.output, "/home/visitor");
  const cat = await shell.run("cat /home/visitor/readme.txt");

  assert.equal(cat.output, "hello");
  const ls = await shell.run("ls /home/visitor");

  assert.equal(ls.output, "readme.txt");
});

void test("shell returns a command error without changing the fs", async () => {
  const fs = createFs();
  const shell = createShell(fs);
  const result = await shell.run("unknown-command");

  assert.equal(result.code, 127);
  assert.equal(result.output, "unknown-command: command not found");
});
