// Prints the packages published to npm with Celesta's releases (npmPackages
// in version.mts: each workspace package not marked private), one a line,
// for the workflows (.github/workflows/package.yml and ci.yml): their
// folders, relative to the repository root; with --filters, pnpm's
// `--filter=<name>...` for each, which selects it and the workspace packages
// it depends on, so a job installs and builds only those; or with --packed,
// every file each package packs (npm pack, after the build), relative to the
// repository root, which the release's verify-npm job hands the npm job.
// It fails when there are no packages, so a workflow that assigns its output
// to a variable stops instead of running pnpm unfiltered.
//
//   node scripts/plugins/npm-packages.mts [--filters | --packed]
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { packedFiles } from './npm.mts';
import { npmPackages } from './version.mts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { values } = parseArgs({
  options: { filters: { type: 'boolean', default: false }, packed: { type: 'boolean', default: false } },
});
if (values.filters && values.packed) {
  console.error('npm-packages.mts: give --filters or --packed, not both');
  process.exit(1);
}

const folders = npmPackages(root);
if (folders.length === 0) {
  console.error('npm-packages.mts: npmPackages (scripts/plugins/version.mts) gives no packages');
  process.exit(1);
}

for (const folder of folders) {
  if (values.packed) {
    for (const file of packedFiles(join(root, folder))) console.log(`${folder}/${file}`);
  } else if (values.filters) {
    const { name }: { name: string } = JSON.parse(readFileSync(join(root, folder, 'package.json'), 'utf8'));
    console.log(`--filter=${name}...`);
  } else {
    console.log(folder);
  }
}
