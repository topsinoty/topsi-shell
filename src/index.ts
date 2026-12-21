import { initialize } from "../build/index.js";
import { parse_command } from "../build/native.js";

export * from "../build/index.js";

export function parseCommand(...parameters: Parameters<typeof parse_command>) {
  initialize();

  return parse_command(...parameters);
}
