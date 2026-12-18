// Builds Celesta's own plugins, and those beside its checkout, into plugin
// directories Celesta loads, with the build of @celesta.studio/plugin-build
// (packages/plugin-build/src/build.ts), which a plugin kept elsewhere runs
// from npm as `celesta-plugin-build`. This script gives that build what it
// takes from this checkout: the manifests' `celesta` range, the runtime's
// project types, tsc and esbuild, and the FFmpeg plugins' environment and
// checks. For each plugin it writes its manifest
// (celesta-plugin.json), its process when it has one, the component module
// entries import as `@celesta-plugin/<id>` and that module's declarations
// (js/index.d.ts and the files it imports from) when it has one, and the license files it lists, under licenses/, and the Agent Skill folders it lists, under skills/. Each
// plugin's plugin.json says what it has, its version and roles included. A
// plugin with a process gives the same version in its Cargo package, and one
// whose versions differ is refused before that plugin is built. Every
// plugin.json is checked first, so a plugin with a key plugin.json may not
// have, nothing to build, components but no module, no version, a license
// file that is not there, two license files sharing a name, or, with
// --skip-js, a module no earlier run built, fails the run before anything is
// built. The manifest's `celesta` range comes from `--celesta` or plugin.json's
// `celesta`, or falls back to the Celesta this script belongs to (its root
// Cargo.toml's version) when omitted.
//
// A plugin's plugin.json may name a hooks module (`hooks`), which is
// type-checked against the runtime's project types and built into
// js/hooks.mjs with everything but Node's built-in modules bundled in, after
// the module (whose build replaces js/); and ambient declarations
// (`ambientTypes`, a .d.ts file in a folder of its own below the plugin's
// folder), which are type-checked and whose folder's .d.ts files replace
// types/, names kept. A plugin may have hooks and nothing else. An <out>
// whose types/ overlaps that folder fails the run before anything is built,
// and --skip-js reuses js/hooks.mjs and types/ as it reuses the module.
//
// A plugin's plugin.json may list the plugins whose modules its module
// imports (`@celesta-plugin/<id>`) as `dependencies`, which the manifest
// carries. Those imports stay imports, and the module is checked against each
// dependency's declarations: those of the plugin folder named after it beside
// the plugin's folder (plugins/voicevox for plugins/sharevox), emitted first,
// or else those of the plugin directory with its id in a folder on
// CELESTA_PLUGIN_PATH (an installed copy). A dependency found in neither
// fails the run before anything is built. `"workspace"` for a dependency,
// which only the first-party plugins that follow Celesta's version
// (FOLLOWS_CELESTA in version.mts) give for one another, becomes the
// manifest's `celesta` range.
//
//   node scripts/plugins/build.mts <plugin directory>...
//                                  [--out <dir>] [--target <triple>] [--celesta <range>]
//                                  [--skip-js] [--distribution]
//                                  [--features <features>] [--no-default-features]
//
// Each plugin directory resolves against the current directory, as does
// --out. Run `pnpm install --filter "@celesta.studio/plugin-build..."` first so
// the build's dependencies are installed; when a plugin has a module and
// --skip-js is not given, run `pnpm install && pnpm run build:runtime` at the
// repository root so the runtime supplies the declarations of `react` and
// `@celesta.studio/*`, `tsc`, and `esbuild`. A plugin directory goes to
// <out>/<id>, where <out> is by default the dist/ folder beside the plugin's
// folder (plugins/ffmpeg goes to plugins/dist/ffmpeg, examples/plugins/flag to
// examples/plugins/dist/flag); put <out> on CELESTA_PLUGIN_PATH or pass it as
// the exporter's --plugin-dir.
//
// Each run adds this platform's (or --target's) executable and keeps the
// others' whose files are still there, so builds on several platforms can
// fill one directory; the JavaScript is the same everywhere, so later builds
// may pass --skip-js. Both hold only while the earlier run wrote the same
// `celesta` range: a run for another range drops the other executables, and
// refuses --skip-js. Each run replaces licenses/ with the files plugin.json
// lists, and skills/ with the skill folders it lists, so an <out> whose
// skills/ overlaps one of those folders (--out plugins for plugins/voicevox)
// fails the run before anything is built.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { BuildError, buildPlugins, run } from '../../packages/plugin-build/src/build.ts';
import { celestaRange } from '../../packages/plugin-build/src/manifest.ts';
import { rustPlatform } from '../../packages/plugin-build/src/platform.ts';
import { ffmpegEnvironment, isFfmpegPackage } from './ffmpeg.mts';
import { pluginModulePackages } from './inputs.mts';
import { followerIds, workspaceVersion } from './version.mts';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..', '..');

const usage = `Usage: node scripts/plugins/build.mts <plugin directory>... [options]

Options:
  --out <dir>         Write plugins under this directory (default: dist/ beside each plugin).
  --target <triple>   Build for this Rust target (default: CARGO_BUILD_TARGET or the host).
  --celesta <range>   Override the manifest's celesta version requirement.
  --skip-js           Reuse a previously built JavaScript module.
  --distribution      Verify native FFmpeg builds meet distribution license requirements.
  --features <features>
                      Build each program with these Cargo features (comma- or space-separated).
  --no-default-features
                      Build each program without its package's default features.
  -h, --help          Show this help.

FFmpeg build environment:
  Standard: PKG_CONFIG_PATH (Unix); VCPKG_ROOT and VCPKGRS_TRIPLET (Windows).
  x264: FFMPEG_X264_PKG_CONFIG_PATH (Unix); FFMPEG_X264_VCPKG_ROOT and
        FFMPEG_X264_VCPKGRS_TRIPLET (Windows). Unset overrides use the standard variables.

Dependencies:
  A module that imports another plugin's (@celesta-plugin/<id>) is checked against
  the plugin folder <id> beside the plugin's folder, or else the plugin directory
  whose manifest has that id in a folder on CELESTA_PLUGIN_PATH.

Examples (Unix):
  PKG_CONFIG_PATH=/opt/ffmpeg-standard/lib/pkgconfig node scripts/plugins/build.mts plugins/ffmpeg
  FFMPEG_X264_PKG_CONFIG_PATH=/opt/ffmpeg-x264/lib/pkgconfig node scripts/plugins/build.mts plugins/ffmpeg-x264`;

function usageError(message: string): never {
  console.error(`build.mts: ${message}\nRun node scripts/plugins/build.mts --help for usage.`);
  process.exit(2);
}

function parseBuildArgs() {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        help: { type: 'boolean', short: 'h' },
        out: { type: 'string' },
        target: { type: 'string' },
        celesta: { type: 'string' },
        'skip-js': { type: 'boolean', default: false },
        distribution: { type: 'boolean', default: false },
        features: { type: 'string', multiple: true },
        'no-default-features': { type: 'boolean', default: false },
      },
    });
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    usageError(error.message.split('. To specify a positional argument')[0]);
  }
}

const { values, positionals } = parseBuildArgs();
if (values.help) {
  console.log(usage);
  process.exit(0);
}
if (positionals.length === 0) usageError('expected at least one plugin directory');
// Cargo accepts this without --target; use it for validation and output paths too.
values.target ??= process.env.CARGO_BUILD_TARGET;

function fail(message: string): never {
  console.error(`build.mts: ${message}`);
  process.exit(1);
}

function orFail<T>(step: () => T): T {
  try {
    return step();
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
}

// The Celesta the plugins are built against, and the range its manifests give.
const celestaVersion = orFail(() => workspaceVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8')));
const range = orFail(() => celestaRange(celestaVersion));
// The plugins that may give "workspace" for a dependency on one another.
const followers = orFail(() => followerIds(root));

// The runtime supplies the declarations of `react` and `@celesta.studio/*`, tsc, and esbuild.
const runtime = join(root, 'packages', 'cli');
const projectTypes = join(runtime, 'dist', 'project-types');
const fromRuntime = createRequire(join(runtime, 'package.json'));

try {
  await buildPlugins({
    directories: positionals,
    out: values.out,
    target: values.target,
    skipJs: values['skip-js'],
    celesta: { override: values.celesta, default: range, versions: { Celesta: celestaVersion }, followers },
    projectTypes: {
      tsconfig: join(projectTypes, 'tsconfig.json'),
      missing: `${projectTypes} is missing; run pnpm install && pnpm run build:runtime in ${root}`,
    },
    tools: {
      tsc: () => fromRuntime.resolve('typescript/bin/tsc'),
      esbuild: async () => fromRuntime('esbuild'),
      pluginKit: () => fromRuntime.resolve('@celesta.studio/plugin-kit'),
    },
    // The packages the first-party plugins' modules are made from, bundled into them.
    bundled: pluginModulePackages(root),
    cargoFeatures: { features: values.features, noDefaultFeatures: values['no-default-features'] },
    cargo: {
      environment: ffmpegEnvironment,
      beforeBuild(cargoPackage, source) {
        if (!isFfmpegPackage(cargoPackage) || !values.distribution || isNative(source)) return;
        fail('FFmpeg distribution validation must run on the target OS and architecture; cross-compiled distributions cannot be staged');
      },
      afterBuild(cargoPackage, built, source) {
        if (!isFfmpegPackage(cargoPackage) || !isNative(source)) return;
        // Every native build opens its encoders (--check-build), so a build whose
        // FFmpeg lacks one fails here. Only a distribution also checks the
        // licence (--check-license): local builds may use a system GPL FFmpeg.
        run(built, ['--check-build']);
        if (values.distribution) run(built, ['--check-license']);
      },
    },
  });
} catch (error) {
  if (!(error instanceof BuildError)) throw error;
  fail(error.message);
}

/** Whether the plugin in `source` is built for the host's OS and architecture. */
function isNative(source: string): boolean {
  const target = rustPlatform({ target: values.target, cwd: source });
  const host = rustPlatform({ cwd: source });
  return host.os === target.os && host.arch === target.arch;
}
