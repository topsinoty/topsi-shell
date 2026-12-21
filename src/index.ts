import { initSync, parse_command } from "../build/native.js";
import image from "../build/image.json" with { type: "json" };

export * from "../build/index.js";

let ready = false;

export function parseCommand(...args: Parameters<typeof parse_command>) {
  if (!ready) {
    initSync({ module: Uint8Array.fromBase64(image) });
    ready = true;
  }

  return parse_command(...args);
}
