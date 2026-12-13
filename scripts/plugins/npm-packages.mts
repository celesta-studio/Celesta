// Prints the packages published to npm with Celesta's releases (npmPackages
// in version.mts: each workspace package not marked private), one a line,
// for the release workflow (.github/workflows/package.yml): their folders, relative to the repository
// root, or with --filters, pnpm's `--filter=<name>...` for each, which
// selects it and the workspace packages it depends on, so a job installs and
// builds only those.
//
//   node scripts/plugins/npm-packages.mts [--filters]
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { npmPackages } from './version.mts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { values } = parseArgs({ options: { filters: { type: 'boolean', default: false } } });

for (const folder of npmPackages(root)) {
  if (!values.filters) {
    console.log(folder);
    continue;
  }
  const { name }: { name: string } = JSON.parse(readFileSync(join(root, folder, 'package.json'), 'utf8'));
  console.log(`--filter=${name}...`);
}
