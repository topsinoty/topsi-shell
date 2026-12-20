import type { FsAdapter, FsSnapshot } from '../../fs/src/index.ts';

export interface CommandResult {
  readonly output: string;
  readonly code: number;
}

export interface Shell {
  run(line: string): Promise<CommandResult>;
}

function parse(line: string): string[] {
  const words: string[] = [];
  let word = '';
  let quote: string | undefined;
  for (const char of line.trim()) {
    if (char === '"' || char === "'") {
      quote = quote === char ? undefined : (quote ?? char);
      continue;
    }
    if (char === ' ' && !quote) {
      if (word) {
        words.push(word);
      }
      word = '';
      continue;
    }
    word += char;
  }
  if (word) {
    words.push(word);
  }
  return words;
}

function decode(value: Uint8Array | undefined): string {
  return value ? new TextDecoder().decode(value) : '';
}

export function createShell(fs: FsAdapter, initialDirectory = '/home/visitor'): Shell {
  let cwd = initialDirectory;
  let currentSnapshot: FsSnapshot | undefined;

  const snapshot = async (): Promise<FsSnapshot> => {
    currentSnapshot ??= await fs.snapshot();
    return currentSnapshot;
  };

  return {
    async run(line) {
      const [command, ...arguments_] = parse(line);
      if (!command) {
        return { output: '', code: 0 };
      }
      const store = await snapshot();
      if (command === 'pwd') {
        return { output: cwd, code: 0 };
      }
      if (command === 'echo') {
        return { output: arguments_.join(' '), code: 0 };
      }
      if (command === 'cat') {
        const path = arguments_[0] ?? '';
        const value = store.read(path);
        return value
          ? { output: decode(value), code: 0 }
          : { output: `cat: ${path}: not found`, code: 1 };
      }
      if (command === 'ls') {
        const prefix = arguments_[0] ?? cwd;
        const entries = store
          .entries()
          .map(([path]) => path)
          .filter((path) => path.startsWith(`${prefix}/`));
        return {
          output: entries
            .map((path) => path.slice(prefix.length + 1).split('/', 1)[0] ?? '')
            .filter((value, index, list) => list.indexOf(value) === index)
            .toSorted((a, b) => a.localeCompare(b))
            .join('  '),
          code: 0,
        };
      }
      if (command === 'cd') {
        cwd = arguments_[0] ?? '/home/visitor';
        return { output: '', code: 0 };
      }
      return { output: `${command}: command not found`, code: 127 };
    },
  };
}
