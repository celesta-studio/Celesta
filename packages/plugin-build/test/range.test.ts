import { describe, expect, it } from 'vitest';

import { checkCelestaRange, parseRequirement, satisfies } from '../src/range.ts';

describe('satisfies', () => {
  // Each case as the semver crate (and so Celesta) answers it.
  it.each([
    ['0.11.0', '>=0.11.0, <0.12.0', true],
    ['0.11.7', '>=0.11.0, <0.12.0', true],
    ['0.12.0', '>=0.11.0, <0.12.0', false],
    ['0.10.9', '>=0.11.0, <0.12.0', false],
    ['0.11.0', '>=0.11.0, <1.0.0', true],
    ['0.99.0', '>=0.11.0, <1.0.0', true],
    // A bare version is a caret requirement: ^0.11 is >=0.11.0, <0.12.0.
    ['0.11.3', '0.11', true],
    ['0.12.0', '0.11', false],
    ['1.4.0', '1.2', true],
    ['2.0.0', '1.2', false],
    ['0.0.3', '^0.0.3', true],
    ['0.0.4', '^0.0.3', false],
    ['0.11.5', '~0.11.2', true],
    ['0.12.0', '~0.11.2', false],
    ['0.11.1', '~0.11.2', false],
    ['1.9.0', '~1', true],
    ['0.11.4', '=0.11.4', true],
    ['0.11.5', '=0.11.4', false],
    ['0.11.5', '0.11.*', true],
    ['0.12.0', '0.11.*', false],
    ['3.0.0', '*', true],
    ['0.11.0', '>0.10', true],
    ['0.10.9', '>0.10', false],
    ['0.10.0', '<=0.10', true],
    ['0.11.0', '<=0.10', false],
    ['0.11.9', '~0.11', true],
    ['0.11.9', '<0.12', true],
    ['0.11.4', '=0.11', true],
    ['0.12.0', '=0.11', false],
    ['0.11.4', '0.11.x', true],
    ['0.11.4', '0.11, <0.11.5', true],
    ['0.11.5', '0.11, <0.11.5', false],
  ])('%s in %s: %s', (version, requirement, expected) => {
    expect(satisfies(version, requirement)).toBe(expected);
  });

  it('takes a pre-release only when a bound names a pre-release of the same version', () => {
    expect(satisfies('0.12.0-alpha.2', '>=0.11.0, <0.13.0')).toBe(false);
    expect(satisfies('0.12.0-alpha.2', '>=0.12.0-alpha.1, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.1', '>=0.12.0-alpha.2, <0.13.0')).toBe(false);
    expect(satisfies('0.12.0-beta.1', '>=0.12.0-alpha.2, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.10', '>=0.12.0-alpha.9, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.2', '*')).toBe(false);
    expect(satisfies('0.13.0-alpha.1', '>=0.12.0-alpha.1, <0.13.0')).toBe(false);
  });

  // Answers of the semver crate (VersionReq::matches) where npm's semver differs:
  // a partial version's comparator treats pre-releases its own way.
  it.each([
    ['0.11.0-alpha.1', '>=0.11.0-alpha.1, <=0.11', false],
    ['0.11.3-beta.2', '>=0.11.3-beta.1, ~0.11', false],
    ['0.12.0-alpha.2', '>0.11, >=0.12.0-alpha.1', true],
    ['0.11.0-alpha.2', '>=0.11.0-alpha.1, ^0.11', true],
    ['1.5.0-beta.2', '>=1.5.0-beta.1, 1.*', false],
    ['0.12.0-alpha.2', '>=0.12.0-alpha.1, <0.13', true],
    ['0.13.0-alpha.1', '>=0.12.0-alpha.1, <0.13', false],
  ])('%s in %s with a partial version: %s', (version, requirement, expected) => {
    expect(satisfies(version, requirement)).toBe(expected);
    expect(satisfies('0.11.0-beta.2', '^0.11.0-beta.1')).toBe(true);
    expect(satisfies('0.11.1-beta.1', '^0.11.0-beta.1')).toBe(false);
    expect(satisfies('0.11.0-beta.2', '0.11.0-beta.1')).toBe(true);
    // A release is above every pre-release of itself.
    expect(satisfies('0.12.0', '>=0.12.0-alpha.2, <0.13.0')).toBe(true);
  });

  // An operator with a wildcard, as the semver crate reads it (VersionReq::matches),
  // against 0.10.9, 0.11.0-alpha.1, 0.11.0, 0.11.5, 0.12.0-alpha.1, 0.12.0, 1.0.0, 1.3.0.
  it.each([
    ['>=0.11.*', '00110111'],
    ['~0.11.x', '00110000'],
    ['>0.11.*', '00000111'],
    ['<=0.11.x', '10110000'],
    ['=0.11.*', '00110000'],
    ['^0.11.*', '00110000'],
    ['<0.11.*', '10000000'],
    ['>=0.*', '10110111'],
    ['~0.*.*', '10110100'],
    ['>=0.11.0-alpha.1, <=0.11.*', '00110000'],
    ['^1.x.x', '00000011'],
  ])('reads %s as the semver crate does', (requirement, expected) => {
    const versions = ['0.10.9', '0.11.0-alpha.1', '0.11.0', '0.11.5', '0.12.0-alpha.1', '0.12.0', '1.0.0', '1.3.0'];
    expect(versions.map((version) => (satisfies(version, requirement) ? '1' : '0')).join('')).toBe(expected);
  });

  it('orders numeric pre-release identifiers past 2^53 exactly', () => {
    expect(satisfies('1.0.0-9007199254740993', '>=1.0.0-9007199254740992, <1.0.0')).toBe(true);
    expect(satisfies('1.0.0-9007199254740992', '>1.0.0-9007199254740992, <1.0.0')).toBe(false);
    expect(satisfies('1.0.0-10000000000000000000', '>1.0.0-9999999999999999999, <1.0.0')).toBe(true);
  });

  it('ignores build metadata on the version', () => {
    expect(satisfies('0.11.0+abc', '>=0.11.0, <0.12.0')).toBe(true);
  });

  it.each(['', '>=', '0.11.0 || 0.12.0', '1.2.3+build', '1.*.3', '>=1.2.*-beta', 'v1.2.3', '01.2.3', '1.2.3.4', '1.2-rc.1', '0.11,', '>= 0.11.0 <0.12.0', '0.11.0 - 0.12.0'])(
    'refuses %j',
    (requirement) => {
      expect(() => parseRequirement(requirement)).toThrow();
    },
  );
});

describe('checkCelestaRange', () => {
  it('names what the range leaves out', () => {
    expect(() => checkCelestaRange('>=0.11.0, <0.12.0', [['@celesta.studio/plugin-build', '0.11.2']], 'plugin.json')).not.toThrow();
    expect(() =>
      checkCelestaRange(
        '>=0.11.0, <0.12.0',
        [
          ['@celesta.studio/plugin-build', '0.11.2'],
          ['the celesta-plugin crate', '0.11.0'],
          ['the celesta-plugin crate', '0.10.1'],
        ],
        'plugin.json',
      ),
    ).toThrow('plugin.json: celesta is ">=0.11.0, <0.12.0", which leaves out the celesta-plugin crate 0.10.1');
  });

  it('names the file whose range it cannot read', () => {
    expect(() => checkCelestaRange('0.11.0 - 0.12.0', [['@celesta.studio/plugin-build', '0.11.2']], 'plugin.json')).toThrow(
      /^plugin\.json: celesta: version requirement/,
    );
  });
});
