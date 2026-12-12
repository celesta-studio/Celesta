// Deterministic ZIP archives of a plugin directory: the same files give the
// same bytes, whoever builds them and whenever. Entries are sorted by path,
// dated 1980-01-01 00:00 (the ZIP format's first day), deflated at level 9,
// and marked as Unix regular files, mode 0755 for the plugin's programs and
// 0644 for the rest, with no directory entries and no extra fields. fflate
// writes the archive; its deflate is JavaScript, so the bytes do not change
// with the zlib a Node.js release brings.
import { lstatSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { type ZipOptions, zipSync } from 'fflate';

/**
 * 1980-01-01 00:00. fflate writes an entry's MS-DOS date from the local
 * date and time of `mtime`, so this is midnight in the local time zone.
 */
const EPOCH = new Date(1980, 0, 1);
/** Made on Unix, so readers take the modes in the external attributes. */
const UNIX = 3;

/** One file in an archive: its path inside it (with `/`) and its contents. */
export interface ZipEntry {
  path: string;
  data: Uint8Array;
  /** Whether it is a program, mode 0755 rather than 0644. */
  executable?: boolean;
}

/** A ZIP of `entries`, sorted by path, as described at the top of this file. */
export function zip(entries: ZipEntry[]): Buffer {
  const sorted = [...entries].sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  // A null-prototype object keeps the order of non-numeric keys, and a path
  // that is all digits still lands in the same place on every run.
  const files: Record<string, [Uint8Array, ZipOptions]> = Object.create(null);
  for (const { path, data, executable } of sorted) {
    const mode = executable ? 0o100755 : 0o100644;
    files[path] = [data, { level: 9, mtime: EPOCH, os: UNIX, attrs: (mode << 16) >>> 0 }];
  }
  return Buffer.from(zipSync(files));
}

/**
 * Every file under `directory`, by its path relative to it with `/`, for
 * which `include` holds. A symbolic link fails: an archive holds files
 * alone, and Celesta refuses a link that leads out of a plugin.
 */
export function directoryFiles(directory: string, include: (path: string) => boolean = () => true, prefix = ''): string[] {
  const found: string[] = [];
  for (const name of readdirSync(join(directory, prefix))) {
    const path = prefix === '' ? name : `${prefix}/${name}`;
    const stat = lstatSync(join(directory, path));
    if (stat.isSymbolicLink()) throw new Error(`A plugin archive cannot hold a symbolic link: ${join(directory, path)}`);
    if (!include(path)) continue;
    if (stat.isDirectory()) found.push(...directoryFiles(directory, include, path));
    else if (stat.isFile()) found.push(path);
  }
  return found;
}

/**
 * The plugin directory `directory` as a ZIP: its contents at the root
 * (`contentsAtRoot`, the registry's layout) or inside a folder named
 * `folder` (a download to unpack into a plugin folder). The paths in
 * `programs` are mode 0755; `include` leaves files out (another target's
 * program).
 */
export function zipPlugin(
  directory: string,
  { programs, folder, include }: { programs: readonly string[]; folder?: string; include?: (path: string) => boolean },
): Buffer {
  return zip(
    directoryFiles(directory, include).map((path) => ({
      path: folder === undefined ? path : `${folder}/${path}`,
      data: readFileSync(join(directory, ...path.split('/'))),
      executable: programs.includes(path),
    })),
  );
}
