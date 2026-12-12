/** The scope the Celesta packages had before `@celesta.studio`. */
const LEGACY_SCOPE = '@celesta/';

/**
 * @internal `specifier` with the legacy `@celesta/` scope renamed to
 * `@celesta.studio/`, so entries written before the packages moved still
 * import the runtime's; any other specifier unchanged.
 */
export function currentPackageName(specifier: string): string {
  return specifier.startsWith(LEGACY_SCOPE) ? `@celesta.studio/${specifier.slice(LEGACY_SCOPE.length)}` : specifier;
}

/**
 * The packages that became first-party registry plugins, by their
 * `@celesta.studio` name, with the plugin's id. Celesta still serves the
 * packages, so entries that import them keep working, and warns that they
 * moved.
 */
const MOVED_TO_PLUGINS: ReadonlyMap<string, string> = new Map([
  ['@celesta.studio/aivis-speech', 'aivis-speech'],
  ['@celesta.studio/code', 'code'],
  ['@celesta.studio/components', 'components'],
  ['@celesta.studio/lottie', 'lottie'],
  ['@celesta.studio/voicevox', 'voicevox'],
]);

/**
 * The first-party plugins whose package is itself named `@celesta-plugin/<id>`
 * (plugins/<id>/js), so the plugin's import names the package.
 */
const PLUGIN_NAMED: ReadonlySet<string> = new Set(['code', 'components', 'score']);

/**
 * @internal The id of the plugin the package `specifier` names (by its
 * current name, see {@link currentPackageName}) became, such as `code` for
 * `@celesta.studio/code`; undefined for any other specifier.
 */
export function movedToPlugin(specifier: string): string | undefined {
  return MOVED_TO_PLUGINS.get(specifier);
}

/**
 * @internal The name of the package the runtime holds `specifier` (a current
 * name, see {@link currentPackageName}) under: `@celesta-plugin/code` for
 * `@celesta.studio/code`, whose package took its plugin's name; `specifier`
 * itself for any other.
 */
export function runtimePackageName(specifier: string): string {
  const id = MOVED_TO_PLUGINS.get(specifier);
  return id !== undefined && PLUGIN_NAMED.has(id) ? `@celesta-plugin/${id}` : specifier;
}

/**
 * @internal The package the first-party plugin import `specifier`
 * (`@celesta-plugin/code`) is served from by a runtime that serves the
 * packages in place of installed plugins (the web editor, or the CLI when no
 * such plugin is installed): the package of that name
 * (`@celesta-plugin/code`), or the one it was made from
 * (`@celesta.studio/voicevox` for `@celesta-plugin/voicevox`); undefined for
 * any other specifier.
 */
export function packageOfPlugin(specifier: string): string | undefined {
  const id = /^@celesta-plugin\/([^/]+)$/.exec(specifier)?.[1];
  if (id === undefined) return undefined;
  if (PLUGIN_NAMED.has(id)) return specifier;
  for (const [name, moved] of MOVED_TO_PLUGINS) {
    if (moved === id) return name;
  }
  return undefined;
}
