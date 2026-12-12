// What a plugin's Cargo configuration (`.cargo/config.toml`) says about its
// build, read as Cargo reads it from the folder it runs in: the files in that
// folder's `.cargo/` and every parent's, and in `$CARGO_HOME`, the nearer
// winning. The build reads two things from it:
//
// - `build.target`, so that it looks for the program where Cargo puts it and
//   names its platform after the target it was built for;
//
// Files may `include` others, which Cargo reads before the including file.
// - where the flags for rustc come from, so that it adds `crt-static` to
//   those, not beside them. Cargo takes rustflags from one place only: the
//   environment (`CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`), else the target's
//   (`target.<triple>.rustflags`, `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, and those
//   of each `target.'cfg(…)'` that holds), else `build.rustflags`. Given on
//   the command line (`--config`), a value of the same key joins the
//   configuration's when both are arrays and replaces it when it is a string.
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

import { parse } from 'smol-toml';

/** One configuration file and what it holds. */
export interface CargoConfig {
  path: string;
  table: Record<string, unknown>;
}

/**
 * The configuration files Cargo reads when it runs in `cwd`, from the one
 * that gives way to the others (`$CARGO_HOME`'s, a relative one taken from
 * `cwd` as Cargo takes it) to the nearest. In each folder Cargo reads
 * `config` over `config.toml`. With `include` (Cargo 1.94 and later, where
 * the key is stable; an earlier Cargo ignores it), each file comes after the
 * files it includes.
 */
export function cargoConfigs(
  cwd: string,
  env: NodeJS.ProcessEnv = process.env,
  { include = true }: { include?: boolean } = {},
): CargoConfig[] {
  const folders: string[] = [];
  for (let folder = cwd; ; folder = dirname(folder)) {
    folders.unshift(join(folder, '.cargo'));
    if (dirname(folder) === folder) break;
  }
  folders.unshift(env.CARGO_HOME ? resolve(cwd, env.CARGO_HOME) : join(homedir(), '.cargo'));
  const files: { path: string; real: string }[] = [];
  for (const folder of folders) {
    const path = [join(folder, 'config'), join(folder, 'config.toml')].find((file) => existsSync(file));
    if (path === undefined) continue;
    const real = realpathSync(path);
    // $CARGO_HOME may also be a parent's .cargo: Cargo reads it once, as the nearer.
    const seen = files.findIndex((file) => file.real === real);
    if (seen !== -1) files.splice(seen, 1);
    files.push({ path, real });
  }
  return files.flatMap(({ path, real }) => (include ? withIncludes(path, real, []) : [{ path, table: own(read(path)) }]));
}

/**
 * Whether the Cargo that `cargo --version` printed `version` reads `include`:
 * 1.94 and later do. An answer that does not name a version counts as yes.
 */
export function readsIncludes(version: string): boolean {
  const match = /^cargo (\d+)\.(\d+)\./.exec(version.trim());
  if (match === null) return true;
  const [major, minor] = [Number(match[1]), Number(match[2])];
  return major > 1 || (major === 1 && minor >= 94);
}

function read(path: string): Record<string, unknown> {
  try {
    return parse(readFileSync(path, 'utf8')) as Record<string, unknown>;
  } catch (error) {
    throw new Error(`${path} is not TOML Cargo can read: ${(error as Error).message}`);
  }
}

/** A file's table without `include`, which names other files rather than settings. */
function own(table: Record<string, unknown>): Record<string, unknown> {
  const { include: _, ...rest } = table;
  return rest;
}

/**
 * The file at `path` after the files its `include` names, each after those
 * it includes: an including file wins over what it includes, and a later
 * include over an earlier one. Paths are relative to the folder the
 * including file was found in, as Cargo takes them: a linked file's includes
 * come from beside the link. `{ path, optional = true }` may be missing.
 * `real` is the file the path leads to, to find a file that includes itself.
 */
function withIncludes(path: string, real: string, including: readonly string[]): CargoConfig[] {
  if (including.includes(real)) throw new Error(`${path} includes itself, through ${including.join(', ')}`);
  const table = read(path);
  const { include } = table;
  const included: CargoConfig[] = [];
  if (include !== undefined) {
    if (!Array.isArray(include)) throw new Error(`${path}: include is a list of paths or of { path, optional } tables`);
    for (const entry of include) {
      const { path: name, optional } =
        typeof entry === 'string' ? { path: entry, optional: false } : (entry as { path?: unknown; optional?: unknown });
      if (typeof name !== 'string') throw new Error(`${path}: include is a list of paths or of { path, optional } tables`);
      const file = resolve(dirname(path), name);
      if (!existsSync(file)) {
        if (optional === true) continue;
        throw new Error(`${path} includes ${file}, which is not there`);
      }
      included.push(...withIncludes(file, realpathSync(file), [...including, real]));
    }
  }
  return [...included, { path, table: own(table) }];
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
 * The target `build.target` names, if any, as Cargo merges it: the lists of
 * every file joined, a string in place of what is below it. Several targets
 * or a target specification file fail: the build builds one target, by
 * name. `host-tuple` is returned as it is, for the caller to resolve.
 */
export function configuredTarget(configs: readonly CargoConfig[]): string | undefined {
  let targets: unknown[] | undefined;
  let from: string[] = [];
  for (const { path, table } of configs) {
    const value = get(table, ['build', 'target']);
    if (value === undefined) continue;
    if (Array.isArray(value)) {
      targets = [...(targets ?? []), ...value];
      from = [...from, path];
    } else {
      targets = [value];
      from = [path];
    }
  }
  if (targets === undefined) return undefined;
  const distinct = [...new Set(targets)];
  if (distinct.length !== 1 || typeof distinct[0] !== 'string') {
    throw new Error(`${from.join(', ')}: build.target names ${JSON.stringify(distinct)}; pass --target with the one target to build`);
  }
  const target = distinct[0];
  if (target.endsWith('.json')) {
    throw new Error(`${from.join(', ')}: build.target is the target specification ${target}; pass --target with a target name`);
  }
  return target;
}

/** The flags of a rustflags string, split on whitespace as Cargo splits it. */
function words(text: string): string[] {
  return text.split(/\s+/).filter(Boolean);
}

/**
 * The flags `keys` gives, merged across the files as Cargo merges them: the
 * lists joined, a string in place of what is below it.
 */
function mergedFlags(configs: readonly CargoConfig[], keys: readonly string[]): string[] {
  let flags: string[] = [];
  for (const { table } of configs) {
    const value = get(table, keys);
    if (Array.isArray(value)) flags = [...flags, ...value.map(String)];
    else if (typeof value === 'string') flags = words(value);
  }
  return flags;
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
 * from, in the form the configuration writes them in. `cfg` gives the
 * target's cfg values with `flags` added, and is called only when a
 * `target.'cfg(…)'` table gives rustflags.
 */
export function addedRustflags(
  configs: readonly CargoConfig[],
  triple: string,
  flags: readonly string[],
  { env = process.env, cfg }: { env?: NodeJS.ProcessEnv; cfg: () => ReadonlySet<string> },
): string[] {
  // Cargo takes the target's flags only when, joined, they are not empty:
  // `rustflags = []` or an empty CARGO_TARGET_<TRIPLE>_RUSTFLAGS leaves
  // build.rustflags in use. The cfg tables are matched with the flags added
  // (`cfg` gives the values with them): one that the flags themselves bring
  // in, as `cfg(target_feature = "crt-static")` does, makes Cargo take the
  // target's flags, so flags put in build.rustflags would be dropped.
  const fromCfg = (): boolean => {
    let values: ReadonlySet<string> | undefined;
    const keys = new Set<string>();
    for (const { table } of configs) {
      const targets = get(table, ['target']);
      if (typeof targets === 'object' && targets !== null) for (const key of Object.keys(targets)) keys.add(key);
    }
    for (const key of keys) {
      const match = /^cfg\((.*)\)$/s.exec(key.trim());
      if (match === null || mergedFlags(configs, ['target', key, 'rustflags']).length === 0) continue;
      values ??= cfg();
      if (cfgHolds(match[1]!, values)) return true;
    }
    return false;
  };
  const targetKey = ['target', triple, 'rustflags'];
  const fromTarget =
    words(env[targetRustflagsVariable(triple)] ?? '').length > 0 || mergedFlags(configs, targetKey).length > 0 || fromCfg();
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
