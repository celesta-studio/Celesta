import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { inflateRawSync } from 'node:zlib';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { zip, zipPlugin } from '../src/zip.ts';

/** The entries of a ZIP, read from its central directory: path, Unix mode, DOS date and time, contents. */
function readZip(bytes: Buffer) {
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  const count = bytes.readUInt16LE(end + 10);
  let at = bytes.readUInt32LE(end + 16);
  const entries = [];
  for (let i = 0; i < count; i++) {
    expect(bytes.readUInt32LE(at)).toBe(0x02014b50);
    const nameLength = bytes.readUInt16LE(at + 28);
    const extraLength = bytes.readUInt16LE(at + 30);
    const commentLength = bytes.readUInt16LE(at + 32);
    const local = bytes.readUInt32LE(at + 42);
    const size = bytes.readUInt32LE(at + 20);
    const path = bytes.subarray(at + 46, at + 46 + nameLength).toString('utf8');
    const localName = bytes.readUInt16LE(local + 26);
    const localExtra = bytes.readUInt16LE(local + 28);
    const data = inflateRawSync(bytes.subarray(local + 30 + localName + localExtra, local + 30 + localName + localExtra + size));
    entries.push({
      path,
      mode: bytes.readUInt32LE(at + 38) >>> 16,
      madeBy: bytes.readUInt16LE(at + 4) >> 8,
      time: bytes.readUInt16LE(at + 12),
      date: bytes.readUInt16LE(at + 14),
      extra: extraLength,
      data: data.toString('utf8'),
    });
    at += 46 + nameLength + extraLength + commentLength;
  }
  return entries;
}

let folder: string;

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'celesta-zip-'));
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

describe('zip', () => {
  it('sorts the entries, dates them 1980-01-01, and marks them as Unix files with their modes', () => {
    const bytes = zip([
      { path: 'js/index.js', data: Buffer.from('export {};\n') },
      { path: 'bin/linux-x86_64/demo', data: Buffer.from('program'), executable: true },
    ]);
    expect(readZip(bytes)).toEqual([
      { path: 'bin/linux-x86_64/demo', mode: 0o100755, madeBy: 3, time: 0, date: 33, extra: 0, data: 'program' },
      { path: 'js/index.js', mode: 0o100644, madeBy: 3, time: 0, date: 33, extra: 0, data: 'export {};\n' },
    ]);
  });

  it('gives the same bytes for the same files', () => {
    const entries = [
      { path: 'a.txt', data: Buffer.from('a'.repeat(1000)) },
      { path: 'b.txt', data: Buffer.from('b') },
    ];
    expect(zip(entries).equals(zip([...entries].reverse()))).toBe(true);
  });

  it.skipIf(spawnSync('unzip', ['-v']).status !== 0)('is read by unzip', () => {
    const path = join(folder, 'out.zip');
    writeFileSync(path, zip([{ path: 'dir/ü.txt', data: Buffer.from('hello') }]));
    const listed = spawnSync('unzip', ['-Z1', path], { encoding: 'utf8' });
    expect(listed.status, listed.stderr).toBe(0);
    expect(spawnSync('unzip', ['-tq', path], { encoding: 'utf8' }).status).toBe(0);
  });
});

describe('zipPlugin', () => {
  beforeEach(() => {
    mkdirSync(join(folder, 'demo', 'bin', 'linux-x86_64'), { recursive: true });
    mkdirSync(join(folder, 'demo', 'bin', 'macos-aarch64'), { recursive: true });
    writeFileSync(join(folder, 'demo', 'celesta-plugin.json'), '{}\n');
    writeFileSync(join(folder, 'demo', 'bin', 'linux-x86_64', 'demo'), 'linux');
    writeFileSync(join(folder, 'demo', 'bin', 'macos-aarch64', 'demo'), 'macos');
  });

  it('puts the contents at the root, or in a folder, and leaves out what include refuses', () => {
    const programs = ['bin/linux-x86_64/demo', 'bin/macos-aarch64/demo'];
    const include = (path: string) => !path.startsWith('bin/') || path.split('/')[1] === 'linux-x86_64';
    const atRoot = readZip(zipPlugin(join(folder, 'demo'), { programs, include }));
    expect(atRoot.map(({ path, mode }) => [path, mode.toString(8)])).toEqual([
      ['bin/linux-x86_64/demo', '100755'],
      ['celesta-plugin.json', '100644'],
    ]);
    const inFolder = readZip(zipPlugin(join(folder, 'demo'), { programs, folder: 'demo' }));
    expect(inFolder.map(({ path }) => path)).toEqual(['demo/bin/linux-x86_64/demo', 'demo/bin/macos-aarch64/demo', 'demo/celesta-plugin.json']);
  });

  it.skipIf(process.platform === 'win32')('refuses a symbolic link', () => {
    symlinkSync(join(folder, 'demo', 'celesta-plugin.json'), join(folder, 'demo', 'link.json'));
    expect(() => zipPlugin(join(folder, 'demo'), { programs: [] })).toThrow('A plugin archive cannot hold a symbolic link');
  });
});
