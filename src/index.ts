import { initialize } from "../build/index.js";
import { parse_command, run_command } from "../build/native.js";

export * from "../build/index.js";

export function parseCommand(...parameters: Parameters<typeof parse_command>) {
  initialize();

  return parse_command(...parameters);
}

export function runCommand(...parameters: Parameters<typeof run_command>) {
  initialize();

  return run_command(...parameters);
}
