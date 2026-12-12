// Cargo version requirements (`semver::VersionReq`), which Celesta reads a
// manifest's `celesta` range with: parsed and matched here as the semver
// crate does, so the build tells whether a Celesta version is in a range as
// Celesta will. npm's semver cannot stand in for it: a comparator with a
// partial version (`<=0.11`, `~0.11`, `1.*`, `>0.11`) treats pre-releases
// differently there, which a range that names a pre-release exposes
// (`>=0.11.0-alpha.1, <=0.11` holds 0.11.0-alpha.1 for npm, not for Cargo).

/** A comparator's operator; a bare version is `^`, and `1.*` is `=` with the parts left out. */
type Op = '=' | '>' | '>=' | '<' | '<=' | '~' | '^';

interface Comparator {
  op: Op;
  major: number;
  minor?: number;
  patch?: number;
  /** The pre-release's identifiers; empty for none. */
  pre: string[];
}

/** A parsed version: its numbers and its pre-release identifiers (build metadata dropped). */
interface Version {
  major: number;
  minor: number;
  patch: number;
  pre: string[];
}

const NUMBER = /^(0|[1-9]\d*)$/;
const IDENTIFIER = /^[0-9A-Za-z-]+$/;
const WILDCARD = /^[*xX]$/;

function number(text: string, what: string): number {
  if (!NUMBER.test(text)) throw new Error(`${what}: ${JSON.stringify(text)} is not a number`);
  return Number(text);
}

function prerelease(text: string | undefined, what: string): string[] {
  if (text === undefined) return [];
  const parts = text.split('.');
  for (const part of parts) {
    if (!IDENTIFIER.test(part) || (/^\d+$/.test(part) && !NUMBER.test(part))) {
      throw new Error(`${what}: ${JSON.stringify(text)} is not a pre-release`);
    }
  }
  return parts;
}

/** A semver version such as `0.11.0` or `0.12.0-alpha.2+build`. */
export function parseVersion(text: string): Version {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-([^+]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(text.trim());
  if (match === null) throw new Error(`${JSON.stringify(text)} is not a semver version`);
  const [, major, minor, patch, pre] = match;
  const what = `version ${text}`;
  return { major: number(major!, what), minor: number(minor!, what), patch: number(patch!, what), pre: prerelease(pre, what) };
}

/**
 * The comparators of `requirement`, a Cargo version requirement such as
 * `>=0.11.0, <0.12.0`, `0.11`, `~0.11.2`, or `1.*`; a lone `*` has none.
 */
export function parseRequirement(requirement: string): Comparator[] {
  const what = `version requirement ${JSON.stringify(requirement)}`;
  const text = requirement.trim();
  if (text === '') throw new Error(`${what} is empty`);
  if (WILDCARD.test(text)) return [];
  return text.split(',').map((part) => {
    const match = /^\s*(=|>=|>|<=|<|~|\^)?\s*([^\s]+)\s*$/.exec(part);
    if (match === null) throw new Error(`${what}: ${JSON.stringify(part.trim())} is not a comparator`);
    const [, given, version] = match;
    const [numbers, pre] = splitOnce(version!, '-');
    if (numbers.includes('+') || pre?.includes('+')) throw new Error(`${what}: build metadata is not allowed`);
    const [majorText, minorText, patchText, ...rest] = numbers.split('.');
    if (rest.length > 0) throw new Error(`${what}: ${JSON.stringify(version)} has more than three numbers`);
    const major = number(majorText!, what);
    const wildMinor = minorText !== undefined && WILDCARD.test(minorText);
    const wildPatch = patchText !== undefined && WILDCARD.test(patchText);
    if (wildMinor && patchText !== undefined && !wildPatch) throw new Error(`${what}: a number follows a wildcard`);
    const minor = minorText === undefined || wildMinor ? undefined : number(minorText, what);
    const patch = patchText === undefined || wildPatch ? undefined : number(patchText, what);
    if (pre !== undefined && patch === undefined) throw new Error(`${what}: a pre-release needs all three numbers`);
    // A wildcard leaves its parts out: `>=0.11.*` is `>=0.11`, and a bare `0.11.*` is `=0.11`.
    const op: Op = (given as Op | undefined) ?? (wildMinor || wildPatch ? '=' : '^');
    return { op, major, minor, patch, pre: prerelease(pre, what) };
  });
}

function splitOnce(text: string, separator: string): [string, string | undefined] {
  const at = text.indexOf(separator);
  return at < 0 ? [text, undefined] : [text.slice(0, at), text.slice(at + 1)];
}

/** Semver's order of pre-releases: none sorts after any, numeric identifiers before others. */
function comparePre(a: string[], b: string[]): number {
  if (a.length === 0 || b.length === 0) return (a.length === 0 ? 1 : 0) - (b.length === 0 ? 1 : 0);
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    const [x, y] = [a[i]!, b[i]!];
    if (x === y) continue;
    const [xn, yn] = [/^\d+$/.test(x), /^\d+$/.test(y)];
    // Compared as digits, not as numbers, which lose precision past 2^53; neither has a leading zero.
    if (xn && yn) return x.length !== y.length ? x.length - y.length : x < y ? -1 : 1;
    if (xn !== yn) return xn ? -1 : 1;
    return x < y ? -1 : 1;
  }
  return a.length - b.length;
}

function matchesExact(c: Comparator, v: Version): boolean {
  if (v.major !== c.major) return false;
  if (c.minor !== undefined && v.minor !== c.minor) return false;
  if (c.patch !== undefined && v.patch !== c.patch) return false;
  return comparePre(v.pre, c.pre) === 0;
}

function matchesGreater(c: Comparator, v: Version): boolean {
  if (v.major !== c.major) return v.major > c.major;
  if (c.minor === undefined) return false;
  if (v.minor !== c.minor) return v.minor > c.minor;
  if (c.patch === undefined) return false;
  if (v.patch !== c.patch) return v.patch > c.patch;
  return comparePre(v.pre, c.pre) > 0;
}

function matchesLess(c: Comparator, v: Version): boolean {
  if (v.major !== c.major) return v.major < c.major;
  if (c.minor === undefined) return false;
  if (v.minor !== c.minor) return v.minor < c.minor;
  if (c.patch === undefined) return false;
  if (v.patch !== c.patch) return v.patch < c.patch;
  return comparePre(v.pre, c.pre) < 0;
}

function matchesTilde(c: Comparator, v: Version): boolean {
  if (v.major !== c.major) return false;
  if (c.minor !== undefined && v.minor !== c.minor) return false;
  if (c.patch !== undefined && v.patch !== c.patch) return v.patch > c.patch;
  return comparePre(v.pre, c.pre) >= 0;
}

function matchesCaret(c: Comparator, v: Version): boolean {
  if (v.major !== c.major) return false;
  if (c.minor === undefined) return true;
  if (c.patch === undefined) return c.major > 0 ? v.minor >= c.minor : v.minor === c.minor;
  if (c.major > 0) {
    if (v.minor !== c.minor) return v.minor > c.minor;
    if (v.patch !== c.patch) return v.patch > c.patch;
  } else if (c.minor > 0) {
    if (v.minor !== c.minor) return false;
    if (v.patch !== c.patch) return v.patch > c.patch;
  } else if (v.minor !== c.minor || v.patch !== c.patch) {
    return false;
  }
  return comparePre(v.pre, c.pre) >= 0;
}

function matches(c: Comparator, v: Version): boolean {
  switch (c.op) {
    case '=':
      return matchesExact(c, v);
    case '>':
      return matchesGreater(c, v);
    case '>=':
      return matchesExact(c, v) || matchesGreater(c, v);
    case '<':
      return matchesLess(c, v);
    case '<=':
      return matchesExact(c, v) || matchesLess(c, v);
    case '~':
      return matchesTilde(c, v);
    case '^':
      return matchesCaret(c, v);
  }
}

/**
 * Whether `version` is in the Cargo version requirement `requirement`, as
 * Celesta reads a manifest's `celesta` range: every comparator matches, and
 * a pre-release only when a comparator names a pre-release of the same
 * major, minor, and patch.
 */
export function satisfies(version: string, requirement: string): boolean {
  const v = parseVersion(version);
  const comparators = parseRequirement(requirement);
  if (!comparators.every((c) => matches(c, v))) return false;
  if (v.pre.length === 0) return true;
  return comparators.some((c) => c.major === v.major && c.minor === v.minor && c.patch === v.patch && c.pre.length > 0);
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
      holds = satisfies(version, range);
    } catch (error) {
      throw new Error(`${sourcePath}: celesta: ${(error as Error).message}`);
    }
    if (!holds) {
      throw new Error(`${sourcePath}: celesta is ${JSON.stringify(range)}, which leaves out ${what} ${version}`);
    }
  }
}
