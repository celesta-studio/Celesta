// Lists the first-party plugins (plugins/*/plugin.json) a change affects, for
// CI to test those alone. A plugin is affected when a changed path is one of
// its inputs (its folder, the local Cargo packages its lockfile reaches, the
// workspace packages its js/ package uses and the root paths turbo.json gives
// their tasks, its license files) or a path every plugin shares (inputs.mts's
// SHARED_INPUTS), unless it is documentation (changes.mts). Without --base
// every plugin is affected, as on pushes to main. Anything the dependency graphs cannot place fails the
// run rather than shrinking the list.
//
//   node scripts/plugins/affected.mts [--base <rev>] [--head <rev>] [--github-output]
//
// The changed paths are `git diff --name-only --no-renames <base> <head>`
// (<head> is HEAD by default; a moved file's old path counts too). It prints
// one JSON line, {"plugins": [...]}, each entry's `because` naming the first
// changed path that affects it. --github-output also appends the step
// outputs any, plugins, directories, js, and cargo to $GITHUB_OUTPUT.
// Locally, after committing:
//
//   node scripts/plugins/affected.mts --base "$(git merge-base origin/main HEAD)"
import { appendFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { fail, readChangeRequest } from '../changes.mts';
import { affectedPlugins, githubOutputs, repositoryPlugins } from './inputs.mts';
import type { Affected } from './inputs.mts';

const script = 'scripts/plugins/affected.mts';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { changed, output } = readChangeRequest(script);

let affected: Affected[];
try {
  affected = affectedPlugins(repositoryPlugins(root), changed);
} catch (error) {
  fail(script, error instanceof Error ? error.message : String(error));
}

console.log(JSON.stringify({ plugins: affected }));
if (output !== null) appendFileSync(output, githubOutputs(affected));
