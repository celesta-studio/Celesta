import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { PluginSource } from '../src/manifest.ts';
import { skillFolders } from '../src/skills.ts';

let scratch: string;
let source: string;
let sourcePath: string;
const plugin: PluginSource = { id: 'p', version: '0.1.0', cargoPackage: 'p' };

function skill(folder: string, front: string | null, body = 'Body.\n') {
  mkdirSync(join(source, folder), { recursive: true });
  if (front !== null) writeFileSync(join(source, folder, 'SKILL.md'), `---\n${front}\n---\n${body}`);
}

beforeEach(() => {
  scratch = mkdtempSync(join(tmpdir(), 'celesta-skills-'));
  source = join(scratch, 'plugins', 'p');
  sourcePath = join(source, 'plugin.json');
  mkdirSync(source, { recursive: true });
  writeFileSync(sourcePath, '{}\n');
});

afterEach(() => {
  rmSync(scratch, { recursive: true, force: true });
});

const list = (...skills: string[]) => () => skillFolders(source, { ...plugin, skills }, sourcePath);

describe('skillFolders', () => {
  it('resolves each entry against the plugin folder, in order, named by its folder', () => {
    skill('skills/b-one', 'name: b-one\ndescription: One.');
    skill('skills/a-two', 'name: "a-two"\ndescription: \'Two.\'');
    expect(list('skills/b-one', 'skills/a-two')()).toEqual([
      { from: join(source, 'skills', 'b-one'), name: 'b-one' },
      { from: join(source, 'skills', 'a-two'), name: 'a-two' },
    ]);
  });

  it('is empty without skills', () => {
    expect(skillFolders(source, plugin, sourcePath)).toEqual([]);
  });

  it('accepts CRLF line endings', () => {
    mkdirSync(join(source, 'skills', 'x'), { recursive: true });
    writeFileSync(join(source, 'skills', 'x', 'SKILL.md'), '---\r\nname: x\r\ndescription: X.\r\n---\r\nBody\r\n');
    expect(list('skills/x')()).toHaveLength(1);
  });

  it.each([['../outside'], ['/etc'], ['missing'], ['plugin.json']])('refuses %s, which is no folder inside the plugin folder', (entry) => {
    mkdirSync(join(scratch, 'plugins', 'outside'), { recursive: true });
    expect(list(entry)).toThrow(sourcePath);
  });

  it('refuses a folder without SKILL.md', () => {
    skill('skills/x', null);
    expect(list('skills/x')).toThrow(`${sourcePath}: skill skills/x has no SKILL.md`);
  });

  it.each([
    ['no front matter', null],
    ['an unclosed block', 'unclosed'],
    ['no name', 'description: D.'],
    ['an empty name', 'name:\ndescription: D.'],
    ['no description', 'name: x'],
    ['a block scalar description', 'name: x\ndescription: >-\n  long text'],
    ['a literal description', 'name: x\ndescription: |\n  long text'],
  ])('refuses %s', (_, front) => {
    mkdirSync(join(source, 'skills', 'x'), { recursive: true });
    const text =
      front === null ? 'No front matter\n' : front === 'unclosed' ? '---\nname: x\ndescription: D.\n' : `---\n${front}\n---\n`;
    writeFileSync(join(source, 'skills', 'x', 'SKILL.md'), text);
    expect(list('skills/x')).toThrow(`${sourcePath}: skill skills/x:`);
  });

  it.each([['y'], ['X'], ['has_underscore'], ['a'.repeat(65)]])('refuses the name %s', (name) => {
    skill('skills/x', `name: ${name}\ndescription: D.`);
    expect(list('skills/x')).toThrow(`${sourcePath}: skill skills/x: name`);
  });

  it('refuses a folder named other than its skill', () => {
    skill('skills/Upper', 'name: upper\ndescription: D.');
    expect(list('skills/Upper')).toThrow(`${sourcePath}: skill skills/Upper: name`);
  });

  it('refuses two skills of one name', () => {
    skill('a/x', 'name: x\ndescription: D.');
    skill('b/x', 'name: x\ndescription: D.');
    expect(list('a/x', 'b/x')).toThrow(`${sourcePath}: two skills are named x`);
  });

  it('refuses a symbolic link inside a skill', () => {
    skill('skills/x', 'name: x\ndescription: D.');
    writeFileSync(join(scratch, 'target'), 'secret\n');
    symlinkSync(join(scratch, 'target'), join(source, 'skills', 'x', 'link'));
    expect(list('skills/x')).toThrow(`${sourcePath}: skill skills/x contains a symbolic link: link`);
  });

  it('refuses a symbolic link nested deeper', () => {
    skill('skills/x', 'name: x\ndescription: D.');
    mkdirSync(join(source, 'skills', 'x', 'deep'));
    symlinkSync(join(scratch, 'target'), join(source, 'skills', 'x', 'deep', 'link'));
    expect(list('skills/x')).toThrow('contains a symbolic link: deep/link');
  });

  it('refuses an entry that is itself a symbolic link, or goes through one', () => {
    skill('real/x', 'name: x\ndescription: D.');
    symlinkSync(join(source, 'real'), join(source, 'linked'));
    expect(list('linked/x')).toThrow(sourcePath);
    mkdirSync(join(source, 'skills'));
    symlinkSync(join(source, 'real', 'x'), join(source, 'skills', 'x'));
    expect(list('skills/x')).toThrow(sourcePath);
  });
});
