import * as patterns from "minimatch";
import assert from "node:assert/strict";
import { test } from "node:test";
import { encode } from "../../core/src/index.ts";
import { createFs } from "../../fs/src/index.ts";
import { createKernel } from "../../kernel/src/index.ts";
import {
  commandRegistration,
  shellRegistration,
  type Command,
  type Shell,
  type Binding,
} from "../src/index.ts";

const directory = "/home/visitor";
const content = `${directory}/docs/data.json`;
const settings = "/etc/shell.toml";

const echo: Command = {
  spec: {
    name: "echo",
    usage: "echo [text]",
    description: "Print text",
    sources: ["files"],
  },
  run(parameters, context) {
    context.stdout.write(`${parameters.join(" ")}\n`);

    return 0;
  },
};

const waitForInput: Command = {
  spec: {
    name: "wait",
    usage: "wait",
    description: "Wait for input",
  },
  async run(_, context) {
    await new Promise<undefined>((resolve) => {
      context.signal.addEventListener(
        "abort",
        () => {
          resolve(undefined);
        },
        { once: true },
      );
    });

    return 0;
  },
};

function fixture() {
  const fs = createFs({
    [content]: encode('{"person":{"name":"Fixture"}}'),
    [settings]: encode('[alias]\nsay = "echo yes"\n[env]\nVALUE = "hi; echo wrong"'),
  });

  const specs: Array<Binding> = [];

  const programs = [echo, waitForInput].map((command) => {
    const binding = {
      ...command.spec,
      path: `/bin/${command.spec.name}.ts`,
      package: "fixture",
    };

    specs.push(binding);

    return commandRegistration(binding, command);
  });

  const shells = new Map<number, Shell>();

  const host = shellRegistration({
    patterns,
    commands: () => specs,
    connected(pid, shell) {
      shells.set(pid, shell);
    },
  });

  const kernel = createKernel({
    fs,
    programs: [host, ...programs],
  });

  const output: Array<string> = [];

  const write = (text: string) => {
    output.push(text);
  };

  async function open() {
    const ticket = kernel.spawn("sh", [], {
      stdout: { write },
      stderr: { write },
      cwd: directory,
    });

    assert.ok(await ticket.ready);
    const shell = shells.get(ticket.pid);

    assert.ok(shell);
    output.length = 0;

    return shell;
  }

  return {
    open,
    kernel,
    output,
    fs,
  };
}

void test("the shell runs registered commands as children and honors short-circuit and usage statuses", async () => {
  const { kernel, open, output } = fixture();

  try {
    const shell = await open();

    assert.equal(await shell.execute('missing && echo skipped || say "$VALUE"; /bin/echo done'), 0);
    const text = output.join("");

    assert.ok(text.includes("missing"));
    assert.ok(!text.includes("skipped"));
    assert.ok(text.includes("yes hi; echo wrong\ndone\n"));
    assert.equal(await shell.execute("bad"), 127);
    assert.equal(await shell.execute("echo hi > file"), 2);
    assert.equal(await shell.execute(content), 126);
    assert.equal(kernel.ps().length, 2);
  } finally {
    await kernel.shutdown();
  }
});

void test("shell directories, completion sources and ephemeral history are per session", async () => {
  const { kernel, open, fs, output } = fixture();

  try {
    const first = await open();
    const second = await open();

    await first.execute("cd docs;echo $PWD");
    await second.execute("echo $PWD");
    assert.equal(output.join(""), `${directory}/docs\n${directory}\n`);
    const files = await first.complete("echo da", 7);

    assert.equal(files[0]?.value, "data.json");
    await first.execute("complete -c echo -a commands -d Programs");
    const commands = await first.complete("echo wa", 7);

    assert.equal(commands[0]?.value, "wait");
    const separate = await second.complete("echo wa", 7);

    assert.equal(separate.length, 0);
    assert.equal(first.suggest("cd"), "cd docs;echo $PWD");
    assert.equal(second.suggest("cd"), "");
    assert.ok((await fs.stat(`${directory}/.history`)) === null);
  } finally {
    await kernel.shutdown();
  }
});

void test("interrupt aborts the foreground process and preserves the parent shell", async () => {
  const { kernel, open } = fixture();

  try {
    const shell = await open();
    const running = Promise.withResolvers<undefined>();

    const unsubscribe = kernel.subscribe((event) => {
      if (event.kind === "running") {
        running.resolve(undefined);
      }
    });

    const pending = shell.execute("wait");

    await running.promise;
    shell.interrupt();
    assert.equal(await pending, 130);
    assert.equal(await shell.execute("echo alive"), 0);
    assert.equal(kernel.ps().length, 2);
    unsubscribe();
  } finally {
    await kernel.shutdown();
  }
});
