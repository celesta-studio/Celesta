// The platform a plugin's executable is for, as manifests name it: `<os>-<arch>`
// in the values of Rust's `std::env::consts::{OS, ARCH}`, which the host
// matches a manifest's `executable` keys against. rustc says them itself for
// any target (`target_os` and `target_arch` in `rustc --print cfg`), so no
// table of triples is kept here.
import { spawnSync } from 'node:child_process';

export interface Platform {
  /** `std::env::consts::OS` of the target, such as `macos`. */
  os: string;
  /** `std::env::consts::ARCH` of the target, such as `aarch64`. */
  arch: string;
}

/** The OS and the architecture in the output of `rustc --print cfg`. */
export function parseRustcCfg(output: string): Platform {
  const values: Record<string, string> = {};
  for (const line of output.split(/\r?\n/)) {
    const match = /^target_(os|arch)="(.*)"$/.exec(line);
    if (match) values[match[1]] = match[2];
  }
  const { os, arch } = values;
  if (os === undefined) throw new Error('rustc --print cfg named no target_os');
  if (arch === undefined) throw new Error('rustc --print cfg named no target_arch');
  return { os, arch };
}

/**
 * The platform rustc builds for: the host's, or `target`'s. It runs
 * `$RUSTC` (or `rustc`) in `cwd`, so a `rust-toolchain.toml` there picks the
 * toolchain.
 */
export function rustPlatform({ target, cwd }: { target?: string; cwd?: string } = {}): Platform {
  return parseRustcCfg(rustcCfg({ target, cwd }));
}

/**
 * The cfg values of the target rustc builds for (the host's, or `target`'s),
 * one per line of `rustc --print cfg`, such as `windows` and
 * `target_os="windows"`; with `flags`, those that the flags give, such as
 * `target_feature="crt-static"` with `-C target-feature=+crt-static`.
 */
export function rustCfg({ target, cwd, flags = [] }: { target?: string; cwd?: string; flags?: readonly string[] } = {}): Set<string> {
  return new Set(rustcCfg({ target, cwd, flags }).split(/\r?\n/).filter((line) => line !== ''));
}

function rustcCfg({ target, cwd, flags = [] }: { target?: string; cwd?: string; flags?: readonly string[] }): string {
  const rustc = process.env.RUSTC ?? 'rustc';
  const args = ['--print', 'cfg', ...(target === undefined ? [] : ['--target', target]), ...flags];
  const command = `${rustc} ${args.join(' ')}`;
  const result = spawnSync(rustc, args, { cwd, encoding: 'utf8' });
  if (result.error) throw new Error(`${command} failed: ${result.error.message}`);
  if (result.status !== 0) {
    const reason = result.status === null ? `signal ${result.signal}` : `exit code ${result.status}`;
    throw new Error(`${command} failed (${reason}): ${result.stderr.trim()}`);
  }
  return result.stdout;
}

/** The host's target triple in the output of `rustc -vV` (its `host:` line). */
export function parseRustcHost(output: string): string {
  const match = /^host:\s*(\S+)\s*$/m.exec(output);
  if (match === null) throw new Error('rustc -vV named no host');
  return match[1]!;
}

/**
 * The target triple rustc builds for: `target` when given, or else the
 * host's, from `$RUSTC -vV` (or `rustc`) run in `cwd`.
 */
export function rustTriple({ target, cwd }: { target?: string; cwd?: string } = {}): string {
  if (target !== undefined) return target;
  const rustc = process.env.RUSTC ?? 'rustc';
  const result = spawnSync(rustc, ['-vV'], { cwd, encoding: 'utf8' });
  if (result.error) throw new Error(`${rustc} -vV failed: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`${rustc} -vV failed: ${result.stderr.trim()}`);
  return parseRustcHost(result.stdout);
}
