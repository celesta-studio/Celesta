// Cargo version requirements (`semver::VersionReq`), validated against Cargo's
// syntax (comma-separated comparators, bare versions as caret, no `||`, hyphen
// ranges, or build metadata) and evaluated with npm's `semver`.
import semver, { type SemVer } from 'semver';

const WILDCARD = /^[*xX]$/;
// Match Cargo's VersionReq / registry schema ($defs.requirement): ASCII spaces only (no tabs, newlines, or NBSP).
const COMPARATOR = /^ *(=|<=|>=|<|>|~|\^)? *([^\s]+) *$/;
const NUMBER = /^(0|[1-9]\d{0,18})$/;
const PRE_ID = /^(0|[1-9]\d*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)$/;
const MAX_COMPARATORS = 32;

/** Whether `text` is a strict SemVer 2.0.0 version (no leading `v`, `=`, or spaces). */
export function isSemver(text: string): boolean {
  return parseStrict(text) !== null;
}

/** Parses `text` as a strict SemVer 2.0.0 version, or returns `null` when it is not one. */
function parseStrict(text: string): SemVer | null {
  return /^\d/.test(text) && !/\s/.test(text) ? semver.parse(text) : null;
}

/** Parses a strict SemVer 2.0.0 version such as `0.11.0` or `0.12.0-alpha.2+build`. */
export function parseVersion(text: string): SemVer {
  const parsed = parseStrict(text);
  if (parsed === null) throw new Error(`${JSON.stringify(text)} is not a semver version`);
  return parsed;
}

/**
 * Translates a Cargo version requirement (such as `>=0.11.0`, `>=0.11.0, <0.12.0`,
 * `0.11`, `~0.11.2`, `0.11.*`, or `*`) into an npm `semver` range string,
 * rejecting npm-only syntax (`||`, hyphen ranges, space-separated comparators,
 * build metadata, or more than 32 comparators).
 */
export function toNpmRange(requirement: string): string {
  const what = `version requirement ${JSON.stringify(requirement)}`;
  const text = requirement.replace(/^ +| +$/g, '');
  if (text === '') throw new Error(`${what} is empty`);
  if (WILDCARD.test(text)) return '*';
  const parts = text.split(',');
  if (parts.length > MAX_COMPARATORS) throw new Error(`${what} has more than ${MAX_COMPARATORS} comparators`);
  const converted = parts.map((part) => {
    const match = COMPARATOR.exec(part);
    if (match === null) throw new Error(`${what}: ${JSON.stringify(part.trim())} is not a comparator`);
    // Group 2 is not optional, so `raw` is always set; `split` always yields a first element.
    const [, given, raw = ''] = match;
    const dash = raw.indexOf('-');
    const numbers = dash < 0 ? raw : raw.slice(0, dash);
    const pre = dash < 0 ? undefined : raw.slice(dash + 1);
    if (raw.includes('+')) throw new Error(`${what}: build metadata is not allowed`);
    const [majorText = '', minorText, patchText, ...rest] = numbers.split('.');
    if (rest.length > 0) throw new Error(`${what}: ${JSON.stringify(raw)} has more than three numbers`);
    if (!NUMBER.test(majorText)) throw new Error(`${what}: ${JSON.stringify(majorText)} is not a number`);
    const wildMinor = minorText !== undefined && WILDCARD.test(minorText);
    const wildPatch = patchText !== undefined && WILDCARD.test(patchText);
    if (wildMinor && patchText !== undefined && !wildPatch) throw new Error(`${what}: a number follows a wildcard`);
    if (minorText !== undefined && !wildMinor && !NUMBER.test(minorText)) {
      throw new Error(`${what}: ${JSON.stringify(minorText)} is not a number`);
    }
    if (patchText !== undefined && !wildPatch && !NUMBER.test(patchText)) {
      throw new Error(`${what}: ${JSON.stringify(patchText)} is not a number`);
    }
    if (pre !== undefined) {
      if (patchText === undefined || wildMinor || wildPatch) {
        throw new Error(`${what}: a pre-release needs all three numbers`);
      }
      if (!pre.split('.').every((id) => PRE_ID.test(id))) {
        throw new Error(`${what}: ${JSON.stringify(pre)} is not a pre-release`);
      }
    }
    if (wildMinor || wildPatch) {
      // Bare wildcard (`0.11.*`, `1.x`) is an X-range; with an operator (`>=0.11.*`), drop the wildcard parts.
      if (given === undefined) return `${majorText}${minorText === undefined ? '' : `.${wildMinor ? '*' : minorText}`}${patchText === undefined ? '' : '.*'}`;
      return `${given}${majorText}${minorText === undefined || wildMinor ? '' : `.${minorText}`}`;
    }
    return `${given ?? '^'}${raw}`;
  });
  const range = converted.join(' ');
  if (semver.validRange(range) === null) throw new Error(`${what} is not a valid range`);
  return range;
}

/** Whether `requirement` is a valid Cargo version requirement. */
export function isCargoRequirement(requirement: string): boolean {
  try {
    toNpmRange(requirement);
    return true;
  } catch {
    return false;
  }
}

/**
 * Whether `version` satisfies the Cargo version requirement `requirement`,
 * with Cargo's gate on pre-releases. A `celesta` range is read with
 * {@link celestaIncludes} instead.
 *
 * Evaluated via npm `semver`: matches Cargo for standard ranges (such as
 * `>=0.12.0`, `>=0.12.0, <0.13.0`, `^0.12.0`, `>=0.12.0-alpha.1, <0.13.0`),
 * though combinations of a pre-release bound with a partial-version comparator
 * (such as `>=0.11.0-alpha.1, <=0.11` or `>=1.5.0-beta.1, 1.*`) follow npm
 * `semver` rules rather than Rust's `semver` crate.
 */
export function satisfies(version: string, requirement: string): boolean {
  const parsed = parseVersion(version.trim());
  const range = toNpmRange(requirement);
  return semver.satisfies(parsed, range);
}

/**
 * Whether Celesta `version` is in the `celesta` range `requirement`, as
 * `celesta_range_includes` in `crates/plugin-host` reads it: a pre-release by
 * semver order, without Cargo's gate (npm's `includePrerelease`), so
 * `>=1.2.0, <2.0` includes `1.3.0-beta.1` and `>=1.3.0` does not. As in
 * Cargo, `<X.Y.Z` leaves out the pre-releases of `X.Y.Z`. A pre-release
 * inside a partial version's own line (`1.2.0-rc.1` against `>=1.2` or
 * `1.2.*`) follows npm `semver` rather than Rust's `semver` crate.
 */
export function celestaIncludes(version: string, requirement: string): boolean {
  const parsed = parseVersion(version.trim());
  const range = toNpmRange(requirement).replace(/(^| )<(\d+\.\d+\.\d+)(?= |$)/g, '$1<$2-0');
  return semver.satisfies(parsed, range, { includePrerelease: true });
}

/**
 * Fails unless each of `versions`, a list of what a version is (such as
 * `"@celesta.studio/plugin-build"`) and the version, is in the `celesta`
 * range `range` from `sourcePath`.
 */
export function checkCelestaRange(range: string, versions: ReadonlyArray<readonly [string, string]>, sourcePath: string): void {
  for (const [what, version] of versions) {
    let holds: boolean;
    try {
      holds = celestaIncludes(version, range);
    } catch (error) {
      throw new Error(`${sourcePath}: celesta: ${(error as Error).message}`);
    }
    if (!holds) {
      throw new Error(`${sourcePath}: celesta is ${JSON.stringify(range)}, which leaves out ${what} ${version}`);
    }
  }
}

/**
 * The default `celesta` range for a plugin built against Celesta `version`:
 * that version (without build metadata) up to the next breaking release
 * (`>=0.9.0, <0.10.0`), matching `celesta_range_for` in `crates/plugin-host`.
 */
export function celestaRange(version: string): string {
  const v = parseStrict(version);
  if (v === null) throw new Error(`Celesta's version ${JSON.stringify(version)} is not a semver version`);
  const next =
    v.major === 0 && v.minor === 0
      ? `0.0.${v.patch + 1}`
      : v.major === 0
        ? `0.${v.minor + 1}.0`
        : `${v.major + 1}.0.0`;
  const pre = v.prerelease.length > 0 ? `-${v.prerelease.join('.')}` : '';
  return `>=${v.major}.${v.minor}.${v.patch}${pre}, <${next}`;
}
