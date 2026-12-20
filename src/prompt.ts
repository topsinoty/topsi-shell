import { workspaceSchema } from "./schema.ts";
import { invoke, type ProgramContext } from "../../kernel/src/index.ts";
import type { PromptRenderer } from "./model.ts";
import { inHome, readSettings } from "./settings.ts";

async function workspaceState(context: ProgramContext) {
  try {
    return workspaceSchema.parse(await invoke(context, "workspace@1", "status"));
  } catch {
    return undefined;
  }
}

export async function renderPrompt(
  context: ProgramContext,
  prompt: PromptRenderer | undefined,
  status: number,
  duration: number,
) {
  const { cwd, env } = context;
  const home = inHome(context, "~");

  if (!prompt) {
    const pattern = env["PS1"] ?? "\\w $ ";
    const folder = cwd === home || cwd.startsWith(`${home}/`) ? `~${cwd.slice(home.length)}` : cwd;

    return {
      left: pattern.replaceAll("\\w", () => folder),
      right: "",
    };
  }

  const sources = await readSettings(context, "prompt");

  const workspace = await workspaceState(context);

  return prompt(
    {
      cwd,
      env,
      status,
      duration,
      home,
      columns: Number(env["COLUMNS"] ?? 80),
      time: new Date().toTimeString().slice(0, 5),
      ...(workspace && { workspace }),
    },
    sources,
  );
}
