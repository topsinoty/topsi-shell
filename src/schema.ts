import * as z from "zod/mini";

export const fields = z.record(z.string(), z.string());

export const completion = z.strictObject({
  command: z.string(),
  source: z.string(),
  description: z.string(),
});

export const config = z.strictObject({
  save_history: z.optional(z.boolean()),
  env: z.optional(fields),
  alias: z.optional(fields),
  complete: z.optional(z.array(completion)),
});

export const workspaceSchema = z.object({
  baseRelease: z.string(),
  changes: z.number(),
  backend: z.string(),
});
