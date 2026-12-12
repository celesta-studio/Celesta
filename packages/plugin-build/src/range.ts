// Cargo version requirements (`semver::VersionReq`), which Celesta reads a
// manifest's `celesta` range with, matched with npm's semver. The two read a
// requirement's comparators the same way but write them differently, so a
// Cargo requirement is checked here and rewritten for npm: comparators are
// separated by commas rather than spaces, and a bare version is a caret
// requirement (`0.11` is `^0.11` in Cargo and `0.11.x` in npm). The rest
// carries over: `~`, `^`, the bounds, wildcards, and the rule that a
// pre-release is in a range only when a comparator names a pre-release of
// the same major, minor, and patch.
import semver from 'semver';

const COMPARATOR = /^\s*(=|>=|>|<=|<|~|\^)?\s*(\S+)\s*$/;
const WILDCARD = /^[*xX]$/;

/**
 * `requirement`, a Cargo version requirement such as `>=0.11.0, <0.12.0`,
 * `0.11`, `~0.11.2`, `1.*`, or `*`, as an npm range; it fails on one Cargo
 * does not take.
 */
export function parseRequirement(requirement: string): semver.Range {
  const what = `version requirement ${JSON.stringify(requirement)}`;
  const text = requirement.trim();
  if (text === '') throw new Error(`${what} is empty`);
  if (WILDCARD.test(text)) return new semver.Range('*');
  const comparators = text.split(',').map((part) => {
    const match = COMPARATOR.exec(part);
    if (match === null) throw new Error(`${what}: ${JSON.stringify(part.trim())} is not a comparator`);
    const [, op, version] = match as unknown as [string, string | undefined, string];
    // npm would take these; Cargo does not.
    if (!/^\d/.test(version)) throw new Error(`${what}: ${JSON.stringify(version)} does not start with a number`);
    if (version.includes('+')) throw new Error(`${what}: build metadata is not allowed`);
    const parts = version.split('-')[0]!.split('.');
    const wildcard = parts.findIndex((p) => WILDCARD.test(p));
    if (wildcard >= 0) {
      if (parts.slice(wildcard).some((p) => !WILDCARD.test(p))) throw new Error(`${what}: a number follows a wildcard`);
      if (op !== undefined && op !== '=') throw new Error(`${what}: a wildcard version takes no operator but =`);
    }
    return `${op ?? (wildcard >= 0 ? '' : '^')}${version}`;
  });
  let range: semver.Range;
  try {
    range = new semver.Range(comparators.join(' '));
  } catch {
    throw new Error(`${what} is not a Cargo version requirement`);
  }
  if (range.set.length !== 1) throw new Error(`${what} is not a Cargo version requirement`);
  return range;
}

/**
 * Whether `version` is in the Cargo version requirement `requirement`, as
 * Celesta reads a manifest's `celesta` range.
 */
export function satisfies(version: string, requirement: string): boolean {
  if (semver.valid(version) === null) throw new Error(`${JSON.stringify(version)} is not a semver version`);
  return parseRequirement(requirement).test(version);
}

/**
 * Fails unless each of `versions` (by what it is, such as
 * `"@celesta.studio/plugin-build"`) is in the `celesta` range `range` from
 * `sourcePath`.
 */
export function checkCelestaRange(range: string, versions: Record<string, string>, sourcePath: string): void {
  for (const [what, version] of Object.entries(versions)) {
    if (!satisfies(version, range)) {
      throw new Error(`${sourcePath}: celesta is ${JSON.stringify(range)}, which leaves out ${what} ${version}`);
    }
  }
}
