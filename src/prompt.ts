import * as z from "zod/mini";
import { invoke, type ProgramContext } from "../../kernel/src/index.ts";
import type { PromptRenderer } from "./model.ts";
import { readSettings, home } from "./settings.ts";

const workspaceSchema = z.object({
  baseRelease: z.string(),
  changes: z.number(),
  backend: z.string(),
});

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
