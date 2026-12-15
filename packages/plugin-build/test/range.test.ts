import { describe, expect, it } from 'vitest';

import { celestaIncludes, celestaRange, checkCelestaRange, isCargoRequirement, isSemver, satisfies, toNpmRange } from '../src/range.ts';

describe('isSemver', () => {
  it.each(['0.11.0', '1.2.3', '0.12.0-alpha.2', '1.0.0+build.5', '1.2.3-rc.0+meta'])('accepts %j', (v) => {
    expect(isSemver(v)).toBe(true);
  });

  it.each(['', '0.9', 'v0.9.0', '=0.9.0', ' 0.9.0', '0.09.0', '0.9.0-01', '0.9.0-alpha..1', '0.9.0-', '0.9.0+', '0.9.0+a..b'])(
    'refuses %j',
    (v) => {
      expect(isSemver(v)).toBe(false);
    },
  );
});

describe('satisfies', () => {
  it.each([
    ['0.11.0', '>=0.11.0', true],
    ['2.5.0', '>=0.11.0', true],
    ['0.10.9', '>=0.11.0', false],
    ['0.11.0', '>=0.11.0, <0.12.0', true],
    ['0.11.7', '>=0.11.0, <0.12.0', true],
    ['0.12.0', '>=0.11.0, <0.12.0', false],
    ['0.10.9', '>=0.11.0, <0.12.0', false],
    ['0.11.0', '>=0.11.0, <1.0.0', true],
    ['0.99.0', '>=0.11.0, <1.0.0', true],
    // Bare versions are caret requirements in Cargo.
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
    // Operators with wildcards drop the wildcard parts.
    ['0.11.0', '>=0.11.*', true],
    ['0.10.9', '>=0.11.*', false],
    ['0.11.5', '~0.11.x', true],
    ['0.12.0', '~0.11.x', false],
    ['0.12.0', '>0.11.*', true],
    ['0.11.5', '>0.11.*', false],
    ['0.11.5', '<=0.11.x', true],
    ['0.12.0', '<=0.11.x', false],
    ['0.10.9', '<0.11.*', true],
    ['0.11.0', '<0.11.*', false],
  ])('%s in %s: %s', (version, requirement, expected) => {
    expect(satisfies(version, requirement)).toBe(expected);
  });

  it('takes a pre-release only when a comparator names a pre-release of the same version', () => {
    expect(satisfies('0.12.0-alpha.2', '>=0.11.0, <0.13.0')).toBe(false);
    expect(satisfies('0.12.0-alpha.2', '>=0.12.0-alpha.1, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.1', '>=0.12.0-alpha.2, <0.13.0')).toBe(false);
    expect(satisfies('0.12.0-beta.1', '>=0.12.0-alpha.2, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.10', '>=0.12.0-alpha.9, <0.13.0')).toBe(true);
    expect(satisfies('0.12.0-alpha.2', '*')).toBe(false);
    expect(satisfies('0.13.0-alpha.1', '>=0.12.0-alpha.1, <0.13.0')).toBe(false);
    expect(satisfies('0.11.0-beta.2', '^0.11.0-beta.1')).toBe(true);
    expect(satisfies('0.11.1-beta.1', '^0.11.0-beta.1')).toBe(false);
    expect(satisfies('0.11.0-beta.2', '0.11.0-beta.1')).toBe(true);
    expect(satisfies('0.12.0', '>=0.12.0-alpha.2, <0.13.0')).toBe(true);
  });

  it('ignores build metadata on the version', () => {
    expect(satisfies('0.11.0+abc', '>=0.11.0, <0.12.0')).toBe(true);
  });

  it.each([
    '',
    '>=',
    '0.11.0 || 0.12.0',
    '1.2.3+build',
    '1.*.3',
    '>=1.2.*-beta',
    'v1.2.3',
    '01.2.3',
    '1.2.3.4',
    '1.2-rc.1',
    '0.11,',
    '>= 0.11.0 <0.12.0',
    '0.11.0 - 0.12.0',
    '>=0.11.0,\t<0.12.0',
    '>=0.11.0,\n<0.12.0',
    '>=0.11.0,\u00A0<0.12.0',
    '\t>=0.11.0',
  ])('refuses %j', (requirement) => {
    expect(() => toNpmRange(requirement)).toThrow(`version requirement ${JSON.stringify(requirement)}`);
    expect(isCargoRequirement(requirement)).toBe(false);
  });
});

describe('celestaIncludes', () => {
  // The same cases as celesta_range_includes in crates/plugin-host.
  it.each([
    ['>=0.11.0, <1.0', ['0.11.0', '0.11.4', '0.12.0-beta.1', '0.12.0', '0.99.0'], ['0.11.0-beta.1', '0.10.9', '1.0.0-alpha.1', '1.0.0']],
    ['>=0.11.0, <1.0.0', ['0.99.0-rc.1'], ['1.0.0-alpha.1']],
    ['>=0.12.0, <1.0', ['0.12.0'], ['0.12.0-beta.1']],
    ['>=0.12.0-beta.1, <1.0', ['0.12.0-beta.1', '0.12.0-beta.2', '0.12.0', '0.12.1-beta.1'], ['0.12.0-alpha.3']],
    ['>=0.9.0, <0.10.0', ['0.9.8-beta.1', '0.9.1+abc'], ['0.9.0-beta.1', '0.10.0-beta.1']],
    ['=0.11.0', ['0.11.0'], ['0.11.0-beta.1', '0.11.1']],
    ['=0.11', ['0.11.0-beta.1', '0.11.0', '0.11.9-rc.1'], ['0.12.0-0', '0.10.9']],
    ['>0.11.0', ['0.11.1-beta.1', '0.12.0'], ['0.11.0', '0.11.0-rc.1']],
    ['>0.11', ['0.12.0-beta.1', '0.12.0'], ['0.11.9', '0.11.9-rc.1']],
    ['>=0.11.0', ['0.11.0', '0.11.1-beta.1'], ['0.11.0-rc.1']],
    ['>=0.11', ['0.11.0-beta.1', '0.11.0'], ['0.10.9', '0.10.9-rc.1']],
    ['<0.12.0', ['0.11.9', '0.11.9-rc.1'], ['0.12.0-beta.1', '0.12.0']],
    ['<0.12.0-beta.2', ['0.12.0-beta.1'], ['0.12.0-beta.2', '0.12.0']],
    ['<0.12', ['0.11.9', '0.11.9-rc.1'], ['0.12.0-0', '0.12.0-beta.1']],
    ['<=0.12.0', ['0.12.0', '0.12.0-beta.1'], ['0.12.1-beta.1']],
    ['<=0.12', ['0.12.9-rc.1', '0.12.9'], ['0.13.0-0']],
    ['~0.11.2', ['0.11.2', '0.11.3-beta.1'], ['0.11.2-beta.1', '0.12.0-beta.1']],
    ['~0.11', ['0.11.0-beta.1', '0.11.9'], ['0.12.0-0']],
    ['^1.2.3', ['1.2.3', '1.9.0-rc.1'], ['1.2.3-rc.1', '2.0.0-alpha.1']],
    ['^0.11.0', ['0.11.0', '0.11.5-rc.1'], ['0.11.0-rc.1', '0.12.0-beta.1']],
    ['^0.11', ['0.11.0-0', '0.11.9'], ['0.12.0-0', '0.10.9']],
    ['0.11.*', ['0.11.0-beta.1', '0.11.9'], ['0.12.0-0', '0.10.9']],
    ['*', ['0.0.0-0', '9.0.0'], []],
  ] as const)('reads %j by order, pre-releases included', (range, included, leftOut) => {
    for (const version of included) expect(celestaIncludes(version, range), version).toBe(true);
    for (const version of leftOut) expect(celestaIncludes(version, range), version).toBe(false);
  });
});

describe('checkCelestaRange', () => {
  it('names what the range leaves out', () => {
    expect(() => checkCelestaRange('>=0.11.0', [['@celesta.studio/plugin-build', '0.11.2']], 'plugin.json')).not.toThrow();
    expect(() => checkCelestaRange('>=0.11.0, <0.12.0', [['@celesta.studio/plugin-build', '0.11.2']], 'plugin.json')).not.toThrow();
    expect(() => checkCelestaRange('>=0.11.0, <1.0', [['@celesta.studio/plugin-build', '0.12.0-beta.1']], 'plugin.json')).not.toThrow();
    expect(() => checkCelestaRange('>=0.12.0, <1.0', [['@celesta.studio/plugin-build', '0.12.0-beta.1']], 'plugin.json')).toThrow(
      'plugin.json: celesta is ">=0.12.0, <1.0", which leaves out @celesta.studio/plugin-build 0.12.0-beta.1',
    );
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

describe('celestaRange', () => {
  it.each([
    ['0.9.0', '>=0.9.0, <0.10.0'],
    ['0.9.3', '>=0.9.3, <0.10.0'],
    ['0.10.0-beta.1', '>=0.10.0-beta.1, <0.11.0'],
    ['1.2.3', '>=1.2.3, <2.0.0'],
    ['0.9.0+build.5', '>=0.9.0, <0.10.0'],
    ['0.0.3', '>=0.0.3, <0.0.4'],
    ['0.10.0-rc.0', '>=0.10.0-rc.0, <0.11.0'],
  ])('ranges %s as %s', (version, range) => {
    expect(celestaRange(version)).toBe(range);
  });

  it.each(['0.9', 'v0.9.0', '0.09.0', '', '0.9.0-01', '0.9.0-alpha..1', '0.9.0-', '0.9.0+', '0.9.0+a..b'])('refuses %j, which is not a semver version', (version) => {
    expect(() => celestaRange(version)).toThrow(`Celesta's version ${JSON.stringify(version)} is not a semver version`);
  });
});
