#!/usr/bin/env node
// celesta-plugin-build: builds a Celesta plugin into the plugin directory
// Celesta loads, and optionally into registry/download ZIP archives.
//
//   celesta-plugin-build [<plugin folder>...] [--out <dir>] [--target <triple>]
//                        [--celesta <range>] [--skip-js] [--targets <os-arch>,...]
//                        [--features <features>] [--no-default-features]
//                        [--registry <dir>] [--download <dir>]
import { readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { BuildError, buildPlugins } from './build.ts';

const { name, version } = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')) as {
  name: string;
  version: string;
};

const usage = `Usage: celesta-plugin-build [<plugin folder>...] [options]

Builds each plugin folder (one holding plugin.json; the current folder by
default) into <out>/<id>, the plugin directory Celesta loads.

Options:
  --out <dir>             Write plugins under this directory (default: dist).
  --target <triple>       Build for this Rust target (default: CARGO_BUILD_TARGET or the host).
  --celesta <range>       Override the manifest's celesta version requirement (such as ">=0.11.0").
  --skip-js               Reuse the JavaScript an earlier run built.
  --features <features>   Build the program with these Cargo features (comma- or
                          space-separated), as cargo build --features does.
  --no-default-features   Build the program without its package's default features.
  --targets <os-arch>,... Every target the plugin is released for, such as
                          linux-x86_64,macos-aarch64,windows-x86_64: the manifest names
                          each one's program, so every target's archive carries the same one.
  --registry <dir>        Also write the registry's archive, <dir>/<id>/<target>.zip.
  --download <dir>        Also write a download, <dir>/<name>-<version>-<target>.zip.
  -v, --version           Show this package's version, the Celesta it belongs to.
  -h, --help              Show this help.

plugin.json (or --celesta) gives the manifest's celesta range, which must include
${version} (this package's version) and the celesta-plugin crate in Cargo.lock.
The module is checked against the @celesta.studio/* packages the plugin installs.`;

function usageError(message: string): never {
  console.error(`celesta-plugin-build: ${message}\nRun celesta-plugin-build --help for usage.`);
  process.exit(2);
}

function parse() {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        help: { type: 'boolean', short: 'h' },
        version: { type: 'boolean', short: 'v' },
        out: { type: 'string', default: 'dist' },
        target: { type: 'string' },
        celesta: { type: 'string' },
        'skip-js': { type: 'boolean', default: false },
        features: { type: 'string', multiple: true },
        'no-default-features': { type: 'boolean', default: false },
        targets: { type: 'string' },
        registry: { type: 'string' },
        download: { type: 'string' },
      },
    });
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    usageError(error.message.split('. To specify a positional argument')[0]!);
  }
}

const { values, positionals } = parse();
if (values.help) {
  console.log(usage);
  process.exit(0);
}
if (values.version) {
  console.log(version);
  process.exit(0);
}

try {
  await buildPlugins({
    directories: positionals.length > 0 ? positionals : ['.'],
    out: values.out,
    target: values.target ?? process.env.CARGO_BUILD_TARGET,
    skipJs: values['skip-js'],
    celesta: { override: values.celesta, versions: { [name]: version } },
    cargoFeatures: { features: values.features, noDefaultFeatures: values['no-default-features'] },
    rustLicenses: true,
    npmLicenses: true,
    targets: values.targets?.split(/[\s,]+/).filter(Boolean),
    registry: values.registry,
    download: values.download,
  });
} catch (error) {
  if (!(error instanceof BuildError)) throw error;
  console.error(`celesta-plugin-build: ${error.message}`);
  process.exit(1);
}
