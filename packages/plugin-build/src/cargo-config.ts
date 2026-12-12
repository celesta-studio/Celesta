// What a plugin's Cargo configuration (`.cargo/config.toml`) says about its
// build, read as Cargo reads it from the folder it runs in: the files in that
// folder's `.cargo/` and every parent's, and in `$CARGO_HOME`, the nearer
// winning. The build reads two things from it:
//
// - `build.target`, so that it looks for the program where Cargo puts it and
//   names its platform after the target it was built for;
// - where the flags for rustc come from, so that it adds `crt-static` to
//   those, not beside them. Cargo takes rustflags from one place only: the
//   environment (`CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`), else the target's
//   (`target.<triple>.rustflags`, `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, and those
//   of each `target.'cfg(…)'` that holds), else `build.rustflags`. Given on
//   the command line (`--config`), a value of the same key joins the
//   configuration's when both are arrays and replaces it when it is a string.
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';

import { parse } from 'smol-toml';

/** One configuration file and what it holds. */
export interface CargoConfig {
  path: string;
  table: Record<string, unknown>;
}

/**
 * The configuration files Cargo reads when it runs in `cwd`, from the one
 * that gives way to the others (`$CARGO_HOME`'s) to the nearest. In each
 * folder Cargo reads `config` over `config.toml`.
 */
export function cargoConfigs(cwd: string, env: NodeJS.ProcessEnv = process.env): CargoConfig[] {
  const folders: string[] = [];
  for (let folder = cwd; ; folder = dirname(folder)) {
    folders.unshift(join(folder, '.cargo'));
    if (dirname(folder) === folder) break;
  }
  folders.unshift(env.CARGO_HOME ?? join(homedir(), '.cargo'));
  const seen = new Set<string>();
  const configs: CargoConfig[] = [];
  for (const folder of folders) {
    const path = [join(folder, 'config'), join(folder, 'config.toml')].find((file) => existsSync(file));
    if (path === undefined) continue;
    const real = realpathSync(path);
    // $CARGO_HOME may also be a parent's .cargo: Cargo reads it once, as the nearer.
    if (seen.has(real)) configs.splice(configs.findIndex((config) => config.path === real), 1);
    seen.add(real);
    let table: Record<string, unknown>;
    try {
      table = parse(readFileSync(path, 'utf8')) as Record<string, unknown>;
    } catch (error) {
      throw new Error(`${path} is not TOML Cargo can read: ${(error as Error).message}`);
    }
    configs.push({ path: real, table });
  }
  return configs;
}

function get(table: Record<string, unknown>, keys: readonly string[]): unknown {
  let value: unknown = table;
  for (const key of keys) {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) return undefined;
    value = (value as Record<string, unknown>)[key];
  }
  return value;
}

/** The value of `keys` in the nearest file that gives it, with that file. */
function nearest(configs: readonly CargoConfig[], keys: readonly string[]): { value: unknown; path: string } | undefined {
  for (const { path, table } of [...configs].reverse()) {
    const value = get(table, keys);
    if (value !== undefined) return { value, path };
  }
  return undefined;
}

/**
 * The target `build.target` names, if any. A list of several targets or a
 * target specification file fails: the build builds one target, by name.
 */
export function configuredTarget(configs: readonly CargoConfig[]): string | undefined {
  const found = nearest(configs, ['build', 'target']);
  if (found === undefined) return undefined;
  const targets = Array.isArray(found.value) ? found.value : [found.value];
  if (targets.length !== 1 || typeof targets[0] !== 'string') {
    throw new Error(`${found.path}: build.target names ${JSON.stringify(found.value)}; pass --target with the one target to build`);
  }
  const target = targets[0];
  if (target.endsWith('.json')) {
    throw new Error(`${found.path}: build.target is the target specification ${target}; pass --target with a target name`);
  }
  return target;
}

/** The environment variable that gives `target.<triple>.rustflags`. */
function targetRustflagsVariable(triple: string): string {
  return `CARGO_TARGET_${triple.toUpperCase().replace(/[-.]/g, '_')}_RUSTFLAGS`;
}

/**
 * Whether the `cfg(…)` expression `expression` (without `cfg(` and `)`)
 * holds for a target with the cfg values `cfg` (`rustc --print cfg`'s lines,
 * such as `windows` and `target_os="windows"`).
 */
export function cfgHolds(expression: string, cfg: ReadonlySet<string>): boolean {
  const tokens = expression.match(/"(?:[^"\\]|\\.)*"|[A-Za-z_][A-Za-z0-9_]*|[(),=]/g) ?? [];
  let at = 0;
  const next = (): string => {
    const token = tokens[at++];
    if (token === undefined) throw new Error(`cfg(${expression}) ends too early`);
    return token;
  };
  const expect = (token: string): void => {
    if (next() !== token) throw new Error(`cfg(${expression}) is not a cfg expression`);
  };
  const predicate = (): boolean => {
    const name = next();
    if (['all', 'any', 'not'].includes(name) && tokens[at] === '(') {
      expect('(');
      const values: boolean[] = [];
      while (tokens[at] !== ')') {
        values.push(predicate());
        if (tokens[at] === ',') at++;
      }
      expect(')');
      if (name === 'not') {
        if (values.length !== 1) throw new Error(`cfg(${expression}): not() takes one predicate`);
        return !values[0];
      }
      return name === 'all' ? values.every(Boolean) : values.some(Boolean);
    }
    if (!/^[A-Za-z_]/.test(name)) throw new Error(`cfg(${expression}) is not a cfg expression`);
    if (tokens[at] === '=') {
      at++;
      return cfg.has(`${name}=${next()}`);
    }
    return cfg.has(name);
  };
  const holds = predicate();
  if (at !== tokens.length) throw new Error(`cfg(${expression}) is not a cfg expression`);
  return holds;
}

/**
 * How to add `flags` to the flags Cargo gives rustc for `triple`, when the
 * environment gives none (`CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`): the
 * `--config` arguments that add them where the configuration's flags come
 * from, in the form the configuration writes them in. `cfg` is called for
 * the target's cfg values only when a `target.'cfg(…)'` table gives
 * rustflags.
 */
export function addedRustflags(
  configs: readonly CargoConfig[],
  triple: string,
  flags: readonly string[],
  { env = process.env, cfg }: { env?: NodeJS.ProcessEnv; cfg: () => ReadonlySet<string> },
): string[] {
  const fromCfg = (): boolean => {
    let values: ReadonlySet<string> | undefined;
    for (const { table } of configs) {
      const targets = get(table, ['target']);
      if (typeof targets !== 'object' || targets === null) continue;
      for (const [key, value] of Object.entries(targets as Record<string, unknown>)) {
        const match = /^cfg\((.*)\)$/s.exec(key.trim());
        if (match === null || get(value as Record<string, unknown>, ['rustflags']) === undefined) continue;
        values ??= cfg();
        if (cfgHolds(match[1]!, values)) return true;
      }
    }
    return false;
  };
  const targetKey = ['target', triple, 'rustflags'];
  const fromTarget =
    env[targetRustflagsVariable(triple)] !== undefined || nearest(configs, targetKey) !== undefined || fromCfg();
  const keys = fromTarget ? targetKey : ['build', 'rustflags'];
  const name = /^[A-Za-z0-9_-]+$/.test(triple) ? triple : JSON.stringify(triple);
  const key = fromTarget ? `target.${name}.rustflags` : 'build.rustflags';
  // A string is replaced by the nearer one, so it is given again with the
  // flags; an array is joined, so the flags alone are given. The
  // environment's value (CARGO_BUILD_RUSTFLAGS, CARGO_TARGET_*_RUSTFLAGS)
  // is added by Cargo either way.
  const given = nearest(configs, keys);
  if (typeof given?.value === 'string') {
    return ['--config', `${key}=${JSON.stringify([given.value, ...flags].join(' ').trim())}`];
  }
  return ['--config', `${key}=${JSON.stringify(flags)}`];
}
