// The Agent Skills a plugin's plugin.json lists, which the build script copies
// into the plugin directory's skills/<name>/. A skill is a folder holding a
// SKILL.md whose front matter names it. The rules here mirror the Rust reader
// (`read_skill` and `skill_hash` in `crates/plugin-host/src/skills.rs`), so a
// skill the build accepts is one Celesta reads.
import { lstatSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import { basename, isAbsolute, join, relative, resolve, sep } from 'node:path';

import type { PluginSource } from './manifest.mts';

/** The file Celesta writes into a copied skill; never copied from a source. */
export const SKILL_MARKER = '.celesta-skill.json';

/** Whether `name` is a skill name: lowercase ASCII letters, digits and `-`, one to 64 characters. */
function isSkillName(name: string): boolean {
  return /^[a-z0-9-]{1,64}$/.test(name);
}

/** Whether the tree hash skips a file named `name` (`is_os_junk_name`): compared ASCII case-insensitively. */
export function isOsJunkName(name: string): boolean {
  return ['.ds_store', 'thumbs.db', 'desktop.ini'].includes(name.toLowerCase());
}

/** A front matter value: trimmed, and without one pair of surrounding quotes. */
function unquote(value: string): string {
  const trimmed = value.trim();
  for (const quote of ['"', "'"]) {
    if (trimmed.length >= 2 && trimmed.startsWith(quote) && trimmed.endsWith(quote)) return trimmed.slice(1, -1);
  }
  return trimmed;
}

/** A YAML block scalar header (`>`, `|`, `>-`, `|+2`), whose text is on the lines after it. */
const BLOCK_SCALAR = /^[>|][+-]?\d*[+-]?$/;

/**
 * The `name:` and `description:` of the front matter in a SKILL.md's `text`,
 * as `read_skill` reads them: single-line values, the last of a key winning.
 * Returns the reason it is unusable instead when it is.
 */
function frontMatter(text: string): { name: string; description: string } | string {
  const lines = text.split('\n').map((line) => (line.endsWith('\r') ? line.slice(0, -1) : line));
  if (lines[0]?.trimEnd() !== '---') return 'SKILL.md does not start with `---` front matter';
  const values: Record<string, string | undefined> = {};
  let closed = false;
  for (const line of lines.slice(1)) {
    if (line.trimEnd() === '---') {
      closed = true;
      break;
    }
    for (const key of ['name', 'description']) {
      if (line.startsWith(`${key}:`)) {
        const raw = line.slice(key.length + 1).trim();
        if (BLOCK_SCALAR.test(raw)) return `${key} must be on one line, not a block scalar (\`${raw}\`)`;
        values[key] = unquote(raw);
      }
    }
  }
  if (!closed) return 'front matter is not closed by `---`';
  if (!values.name) return 'front matter has no `name:`';
  if (!values.description) return 'front matter has no `description:`';
  return { name: values.name, description: values.description };
}

/** The path of the first symbolic link under `directory`, relative to it, if any. */
function findSymlink(directory: string, prefix = ''): string | undefined {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const key = prefix === '' ? entry.name : `${prefix}/${entry.name}`;
    if (entry.isSymbolicLink()) return key;
    if (entry.isDirectory()) {
      const found = findSymlink(join(directory, entry.name), key);
      if (found !== undefined) return found;
    }
  }
  return undefined;
}

/**
 * The skills of the plugin `plugin` in the folder `source` (its plugin.json
 * read from `sourcePath`, which errors name): each `skills` entry resolved
 * against `source`, in order, named by its folder. Every entry must be a
 * folder inside `source`, reached through no symbolic link, holding a
 * SKILL.md whose front matter has a `name` (equal to the folder's, and
 * lowercase letters, digits and `-`, at most 64 characters) and a
 * `description`, and holding no symbolic link. No two may share a name.
 */
export function skillFolders(source: string, plugin: PluginSource, sourcePath: string): { from: string; name: string }[] {
  const names = new Set<string>();
  const real = realpathSync(source);
  return (plugin.skills ?? []).map((entry) => {
    const from = resolve(source, entry);
    const inside = relative(source, from);
    if (inside === '' || inside === '..' || inside.startsWith(`..${sep}`) || isAbsolute(inside)) {
      throw new Error(`${sourcePath}: skill ${entry} is not a folder inside the plugin's folder`);
    }
    const stat = lstatSync(from, { throwIfNoEntry: false });
    if (!stat?.isDirectory() || realpathSync(from) !== join(real, inside)) {
      throw new Error(`${sourcePath}: skill ${entry} is not a folder inside the plugin's folder`);
    }
    const link = findSymlink(from);
    if (link !== undefined) throw new Error(`${sourcePath}: skill ${entry} contains a symbolic link: ${link}`);
    let text: string;
    try {
      text = readFileSync(join(from, 'SKILL.md'), 'utf8');
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === 'ENOENT') throw new Error(`${sourcePath}: skill ${entry} has no SKILL.md`);
      throw error;
    }
    const front = frontMatter(text);
    if (typeof front === 'string') throw new Error(`${sourcePath}: skill ${entry}: ${front}`);
    const folder = basename(from);
    if (!isSkillName(front.name) || front.name !== folder) {
      throw new Error(
        `${sourcePath}: skill ${entry}: name ${JSON.stringify(front.name)} must be the folder name (${JSON.stringify(folder)}), lowercase letters, digits and -, at most 64 characters`,
      );
    }
    if (names.has(front.name)) throw new Error(`${sourcePath}: two skills are named ${front.name}`);
    names.add(front.name);
    return { from, name: front.name };
  });
}
