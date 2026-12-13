import { Console } from 'node:console';
import * as fs from 'node:fs';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { pathToFileURL } from 'node:url';
import { packRects } from './packed-rects';

import { listProjectProperties } from '@celesta.studio/react';
import type {
  ComponentPropertySchema,
  CompositionConfig,
  CompositionInfo,
  Layer,
  ProjectPropertyField,
  Scene,
  SceneErrorReport,
  TextMetrics,
  Time,
} from '@celesta.studio/react';
import {
  createResolver,
  currentPackageName,
  holdProjectPropertyValues,
  listComponentSchemas,
  listPrimitiveProperties,
  mount,
  movedToPlugin,
  packageOfPlugin,
  prepareDependencies,
  runtimePackageName,
  setAudioDecoder,
  setMediaProbe,
  setNondeterminismSource,
  setProjectPropertyValues,
  setTextMeasurer,
  setUnusableSourceFile,
  takeNondeterministicCalls,
  trackPrepareDependency,
} from '@celesta.studio/react/internal';
import type {
  AudioClipDescriptor,
  ComponentResolutionRequest,
  ComponentResolutions,
  DecodedAudio,
  EntryComponent,
  LayerSourceReport,
  MeasureTextRequest,
  MountedComposition,
  NondeterministicApi,
  OccurrenceIndex,
  PrepareDependency,
  ProbedMediaInfo,
  ProjectFrame,
  PropOverride,
  ResolutionRuntime,
  Resolver,
  SubtitleDescriptor,
  WirePropertyTable,
} from '@celesta.studio/react/internal';

import { ProtocolLines, requestQueue } from './channel';
import { applyBundlerHooks, reportSlowHooks } from './hooks';
import type { HookResult } from './hooks';
import {
  PLUGIN_SPECIFIER,
  WAITING_IMPORTS_ENV,
  WAITING_PLUGIN_PATH_ENV,
  findPlugins,
  hookPlugins,
  isWithin,
  readProjectPlugins,
  realOrResolved,
  resolvePluginImport,
  standInSource,
  undeclaredRunHints,
} from './plugins';
import type { Plugins, ProjectPlugins, StandIn } from './plugins';
import {
  NODE_REQUIRE_NAMESPACE,
  packageDirectory,
  packageFileFormat,
  requireSource,
  shareRuntimeModules,
} from './node-packages';
import { resolvePropertyInputs } from './property-inputs';
import type { PropertyInputLayer, PropertyIssue } from './property-inputs';

// stdout is the JSON request/response channel the Rust bridge
// (crates/react-bridge) parses one message at a time; anything else written
// there corrupts the protocol and fails the export. Route every `console`
// method to stderr — which the bridge inherits straight to the user's
// terminal — so a `console.log` left in a composition is evaluated and
// printed to the console instead of breaking the run. A `Console` lacks the
// global console's inspector-only methods (`timeStamp`, `createTask`, ...),
// which write nothing to either stream; React's development build calls
// `console.timeStamp` on every render, so those are kept.
globalThis.console = Object.assign(
  Object.create(console) as Console,
  new Console({ stdout: process.stderr, stderr: process.stderr }),
);
// The same for anything else written to `process.stdout`: a worker's
// `console` (a package's worker, say) writes to the worker's stdout, which
// Node.js pipes into this process's `process.stdout`. The protocol writes
// to file descriptor 1 directly (`writeLine`), so it is unaffected.
// `process.stdout` itself is replaced, not just its `write`: creating the
// stream would put a pipe's descriptor 1 in non-blocking mode, and
// `writeLine`'s synchronous writes of a large message would fail with EAGAIN.
Object.defineProperty(process, 'stdout', { configurable: true, get: () => process.stderr });

// The protocol's messages are exported for the tests that drive the built CLI.

export interface FrameRequest {
  time: Time;
  project?: ProjectFrame;
  /**
   * Sent by bridges that fill omitted fields with their defaults: transform
   * fields, an opacity of 1, and a rect's corner radius of 0.
   */
  compactTransforms?: boolean;
  /** Internal transport opt-in from the video export bridge. */
  packedRects?: boolean;
  /**
   * Sent by bridges that keep `<Static>` subtrees: refer to them by key.
   * `decoded` is the `seq` of the last frame the bridge decoded.
   */
  statics?: { decoded: number };
  /**
   * Evaluate a frame past the end as if the video went on (inspect.mjs
   * --loop). The response echoes `openEnd: true`, so a caller can tell an
   * older runtime that ignored it.
   */
  openEnd?: boolean;
  /** Draw debug guides, for PNG exports with `--debug-guides`. */
  debugGuides?: boolean;
  /**
   * Sent only by the editor's preview: `useIsPreview()` is true. Absent from
   * exports, inspection and older bridges.
   */
  preview?: boolean;
  /**
   * Sent only by the editor's preview while a layer is dragged: values the
   * elements written at these positions take for this frame (see
   * `PropOverride`). Needs `--source-locations`; absent or empty means none.
   */
  propOverrides?: PropOverride[];
}

export interface ResolveRequest {
  components: ComponentResolutionRequest[];
  /** Absent from older bridges; resolved components then see frame 0. */
  runtime?: ResolutionRuntime;
}

/** Asks which JSX produced a layer; see `MountedComposition.layerSource`. */
export interface LayerSourceRequest {
  layerSource: string;
  time: Time;
  preview?: boolean;
}

/** Asks for the subtitles of `frames` frames from `from`; see `MountedComposition.collectSubtitles`. */
export interface CollectSubtitlesRequest {
  collectSubtitles: { from: number; frames: number };
}

/** Asks where each element renders in `frames` frames from `from`; see `MountedComposition.collectOccurrences`. */
export interface CollectOccurrencesRequest {
  collectOccurrences: { from: number; frames: number; preview?: boolean };
}

export type Request =
  | FrameRequest
  | ResolveRequest
  | LayerSourceRequest
  | CollectSubtitlesRequest
  | CollectOccurrencesRequest
  /** With `preview`, frames are evaluated as the editor preview's (see `MountedComposition.collectAudio`). */
  | { collectAudio: true; preview?: boolean };

/** The first message: what the entry declares. */
export interface ReadyMessage {
  config: CompositionConfig;
  compositionId: string;
  compositions: readonly CompositionInfo[];
  componentSchemas: Record<string, ComponentPropertySchema>;
  /** Every primitive's property table, keyed by the primitive's name. */
  primitiveProperties: Record<string, WirePropertyTable>;
  propertySchema: Record<string, ProjectPropertyField> | null;
  dependencies: PrepareDependency[];
  /**
   * Imports of the scope before `@celesta.studio`, and of the packages that
   * became plugins, which still resolve; absent when there are none.
   */
  legacyImports?: LegacyImport[];
}

/**
 * Carried by every answer (the ready message, a frame, a collection, an
 * error) after which the entry was first seen calling one of these while a
 * frame was evaluated: each API once per process, in the answer that follows
 * the call. Celesta reseeds `Math.random` and freezes the clock per frame
 * either way; this is for a warning. Absent when there is nothing new.
 */
export interface NondeterminismReport {
  nondeterministic?: NondeterministicApi[];
}

/**
 * An import of a package by its name before the `@celesta.studio` scope, or
 * of a package that became a first-party plugin (`@celesta.studio/code`).
 */
export interface LegacyImport {
  /** The importing file, relative to the entry's directory, with `/` separators. */
  file: string;
  /** What it imports: `@celesta/react`, or `@celesta.studio/code`. */
  specifier: string;
  /** What to import instead: `@celesta.studio/react`, or `@celesta-plugin/code`. */
  current: string;
  /**
   * For a package that became a plugin, what `celesta plugin add` takes to
   * add it: its id, with this Celesta's version when that is a pre-release.
   */
  plugin?: string;
}

/**
 * What `celesta plugin add` takes for the first-party plugin `id`: the id,
 * or with this Celesta's version when that is a pre-release, which a bare id
 * (any version, pre-releases left out) would not match. First-party plugins
 * follow Celesta's version.
 */
function pluginRequirement(id: string): string {
  const { version } = require('../package.json') as { version: string };
  return version.includes('-') ? `${id}@${version}` : id;
}

/** The answer to a `FrameRequest`. */
export interface FrameMessage {
  scene: Scene;
  rectRuns?: ReturnType<typeof packRects>['rectRuns'];
  audio: AudioClipDescriptor[];
  subtitles?: SubtitleDescriptor[];
  /**
   * The scenes that threw while rendering and drew their error card in this
   * preview frame; only answers to `preview` requests carry it, as anywhere
   * else such a scene fails the frame.
   */
  sceneErrors?: SceneErrorReport[];
  seq?: number;
  statics?: { key: number; layers: Layer[] }[];
  droppedStatics?: number[];
  /** Echoes `FrameRequest.openEnd`. */
  openEnd?: true;
}

/** Every message written to stdout. */
export type Message =
  | (ReadyMessage & NondeterminismReport)
  | (FrameMessage & NondeterminismReport)
  | ({ collectedAudio: AudioClipDescriptor[] } & NondeterminismReport)
  | ({ collectedSubtitles: SubtitleDescriptor[] } & NondeterminismReport)
  | ({ collectedOccurrences: OccurrenceIndex } & NondeterminismReport)
  | ({ layerSource: LayerSourceReport | { chain: null } } & NondeterminismReport)
  | (ComponentResolutions & NondeterminismReport)
  | { probeMedia: { path: string } }
  | { decodeAudio: { path: string } }
  | { measureText: MeasureTextRequest }
  | { invalidProperties: PropertyIssue[] }
  | ({ error: string } & NondeterminismReport);

interface ProbeMediaResponse {
  media?: ProbedMediaInfo;
  error?: string;
}

interface DecodeAudioResponse {
  /** A temporary file of mono little-endian f32 samples, which Celesta removes. */
  audio?: { path: string; sampleRate: number; frames: number };
  error?: string;
}

function isLayerSourceRequest(request: Request): request is LayerSourceRequest {
  return typeof (request as LayerSourceRequest).layerSource === 'string';
}

function isResolveRequest(request: Request): request is ResolveRequest {
  return Array.isArray((request as ResolveRequest).components);
}

async function main(): Promise<void> {
  const [entry, ...args] = process.argv.slice(2);
  if (entry === '--check-runtime' && args.length === 0) return;
  const options: string[] = [];
  let compositionId: string | undefined;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--composition' && args[i + 1] !== undefined) {
      compositionId = args[++i];
    } else options.push(args[i]);
  }
  if (!entry || options.some((option) => ![PROPERTIES_STDIN, LENGTH_PREFIXED, SOURCE_LOCATIONS].includes(option))) {
    process.stderr.write(`usage: celesta-react-render <entry-file> [--composition ID] [${PROPERTIES_STDIN}] [${LENGTH_PREFIXED}] [${SOURCE_LOCATIONS}]\n`);
    process.exitCode = 1;
    return;
  }

  lengthPrefixed = options.includes(LENGTH_PREFIXED);
  // Maps the bundled entry's stack frames back to its source files.
  process.setSourceMapsEnabled(true);

  const entryPath = path.resolve(entry);
  // Local-file helpers used during `prepare()` (loadLipSync, loadPsdPreset)
  // resolve relative paths against this, matching how the Rust renderer
  // resolves a relative `<Audio>`/`<Image>` src against the entry directory.
  process.env.CELESTA_REACT_ENTRY_DIR = path.dirname(entryPath);

  const lines = new ProtocolLines();
  // Prepare-time probes and measurements share one request/response channel.
  const serialized = requestQueue();
  setMediaProbe(serialized((mediaPath: string) => requestMediaProbe(lines, mediaPath)));
  setAudioDecoder(serialized((mediaPath: string) => requestDecodedAudio(lines, mediaPath)));
  setTextMeasurer(serialized((request: MeasureTextRequest) => requestTextMeasure(lines, request)), (request) => {
    writeLine({ measureText: request });
    return textMeasureResponse(lines.nextSync());
  });

  let propertyLayers: PropertyInputLayer[] = [];
  if (options.includes(PROPERTIES_STDIN)) {
    try {
      propertyLayers = await readPropertyInputs(lines);
    } catch (error) {
      writeLine({ error: describeError(error) });
      process.exitCode = 1;
      return;
    }
  }

  let defaultExport: EntryComponent;
  let prepare: (() => Promise<void>) | undefined;
  let legacyImports: LegacyImport[];
  holdProjectPropertyValues();
  try {
    ({ defaultExport, prepare, legacyImports } = await loadEntry(entryPath, options.includes(SOURCE_LOCATIONS)));
  } catch (error) {
    writeLine({ error: describeError(error) });
    process.exitCode = 1;
    return;
  }

  // The schema exists only once the entry's module scope has run; checking
  // here reports every bad value before `prepare()` or any frame uses one.
  let properties: ReturnType<typeof resolvePropertyInputs>;
  try {
    properties = resolvePropertyInputs(propertyLayers, listProjectProperties(), path.dirname(entryPath));
  } catch (error) {
    writeLine({ error: describeError(error) });
    process.exitCode = 1;
    return;
  }
  if (properties.issues.length > 0) {
    writeLine({ invalidProperties: properties.issues });
    process.exitCode = 1;
    return;
  }
  setProjectPropertyValues(properties.values, properties.defaults);

  if (prepare) {
    // Runs once, before the persistent root is mounted and before any frame
    // is requested — the one point in this process's lifetime where async
    // work (e.g. fetching remote data to render with) can happen without
    // touching the otherwise fully synchronous mount/renderAt/request-loop
    // path. Whatever `prepare()` stashes into module-level state is then
    // read synchronously by every `renderAt()` call for the rest of this
    // process's life, so it is fetched once per export, not once per frame.
    try {
      await prepare();
    } catch (error) {
      writeLine({ error: describeError(error) });
      process.exitCode = 1;
      return;
    }
  }

  let mounted: MountedComposition;
  try {
    mounted = mount(defaultExport, compositionId);
  } catch (error) {
    writeLine({ error: describeError(error) });
    process.exitCode = 1;
    return;
  }

  answer({
    config: mounted.config,
    compositionId: mounted.compositionId,
    compositions: mounted.compositions,
    componentSchemas: listComponentSchemas(),
    // Listed after the entry ran, so the tables of the packages it imports
    // (`@celesta.studio/shapes`) are in.
    primitiveProperties: listPrimitiveProperties(),
    propertySchema: listProjectProperties() ?? null,
    // Files `prepare()` read outside the sources the editor already watches.
    dependencies: prepareDependencies(),
    ...(legacyImports.length > 0 ? { legacyImports } : {}),
  });

  let resolver: Resolver | null = null;
  // A JSX position's file name, relative to the entry, as the path to report.
  const resolveSourceFile = (fileName: string) => path.resolve(path.dirname(entryPath), fileName);

  while (true) {
    const next = await lines.next();
    if (next.done) {
      break;
    }
    const line = next.value;
    const trimmed = line.trim();
    if (trimmed.length === 0) {
      continue;
    }
    let request: Request;
    try {
      request = JSON.parse(trimmed);
    } catch (error) {
      answer({ error: `invalid request JSON: ${describeError(error)}` });
      continue;
    }
    try {
      if ('collectAudio' in request) {
        if (request.collectAudio !== true) throw new Error('collectAudio must be true');
        answer({ collectedAudio: mounted.collectAudio({ preview: request.preview === true }) });
      } else if ('collectSubtitles' in request) {
        const { from, frames } = request.collectSubtitles;
        if (!Number.isInteger(from) || !Number.isInteger(frames)) {
          throw new Error('collectSubtitles requires integer `from` and `frames`');
        }
        answer({ collectedSubtitles: mounted.collectSubtitles(from, frames) });
      } else if ('collectOccurrences' in request) {
        const { from, frames, preview } = request.collectOccurrences;
        if (!Number.isInteger(from) || !Number.isInteger(frames)) {
          throw new Error('collectOccurrences requires integer `from` and `frames`');
        }
        answer({
          collectedOccurrences: mounted.collectOccurrences(from, frames, resolveSourceFile, { preview: preview === true }),
        });
      } else if (isLayerSourceRequest(request)) {
        const report = mounted.layerSource(
          request.time,
          request.layerSource,
          resolveSourceFile,
          { preview: request.preview === true },
        );
        answer({ layerSource: report ?? { chain: null } });
      } else if (isResolveRequest(request)) {
        resolver ??= createResolver(mounted.config.lang);
        answer(resolver.resolve(request.components, request.runtime, mounted.fonts));
      } else {
        const openEnd = request.openEnd === true;
        // Compact frames leave out what Rust reads back by default, which
        // shrinks a NEBULA frame (1,500 particles) from 554 KiB to 458 KiB.
        const { scene, audio, subtitles, statics, sceneErrors } = mounted.renderAt(request.time, request.project ?? null, {
          openEnd,
          compact: request.compactTransforms === true,
          statics: request.statics,
          debugGuides: request.debugGuides === true,
          preview: request.preview === true,
          ...(request.propOverrides
            ? { propOverrides: { overrides: request.propOverrides, resolveFile: resolveSourceFile } }
            : {}),
        });
        answer({
          ...(request.packedRects === true && request.compactTransforms === true ? packRects(scene) : { scene }),
          audio,
          ...(subtitles.length > 0 ? { subtitles } : {}),
          ...(sceneErrors ? { sceneErrors } : {}),
          ...(statics
            ? {
              seq: statics.seq,
              ...(statics.defined.length > 0 ? { statics: statics.defined } : {}),
              ...(statics.dropped.length > 0 ? { droppedStatics: statics.dropped } : {}),
            }
            : {}),
          ...(openEnd ? { openEnd } : {}),
        });
      }
    } catch (error) {
      answer({ error: describeError(error) });
    }
  }
}

/**
 * Writes an answer to Celesta's request (or the ready message), with the
 * APIs the entry was first seen calling while evaluating it.
 */
function answer(message: Message): void {
  const nondeterministic = takeNondeterministicCalls();
  writeLine(nondeterministic.length > 0 ? { ...message, nondeterministic } : message);
}

/** With this option the first stdin line carries `{ "propertyInputs": PropertyInputLayer[] }`. */
const PROPERTIES_STDIN = '--properties-stdin';
/**
 * With this option every message on stdout is a little-endian u32 byte count
 * followed by the JSON, as the Rust bridge reads it; without it, every
 * message is one JSON line, which is easier to read from scripts and tests.
 */
const LENGTH_PREFIXED = '--length-prefixed';
/**
 * With this option the entry is built with JSX positions, which `layerSource`
 * requests read. Only the editor's preview asks for it.
 */
const SOURCE_LOCATIONS = '--source-locations';

async function readPropertyInputs(lines: AsyncIterator<string>): Promise<PropertyInputLayer[]> {
  const next = await lines.next();
  if (next.done) {
    throw new Error('Celesta closed stdin before sending the project property inputs');
  }
  let message: { propertyInputs?: unknown };
  try {
    message = JSON.parse(next.value);
  } catch (error) {
    throw new Error(`invalid project property inputs: ${describeError(error)}`);
  }
  if (!Array.isArray(message.propertyInputs) || !message.propertyInputs.every(isPropertyInputLayer)) {
    throw new Error('invalid project property inputs: expected a propertyInputs array of { source, baseDir, values } layers');
  }
  return message.propertyInputs;
}

function isPropertyInputLayer(layer: unknown): layer is PropertyInputLayer {
  if (layer === null || typeof layer !== 'object') return false;
  const { source, baseDir, values, file } = layer as Record<string, unknown>;
  return (
    (source === 'project' || source === 'propsFile' || source === 'entryProps' || source === 'props') &&
    typeof baseDir === 'string' &&
    values !== null &&
    typeof values === 'object' &&
    !Array.isArray(values) &&
    (file === undefined || typeof file === 'string')
  );
}

async function requestMediaProbe(
  lines: AsyncIterator<string>,
  path: string,
): Promise<ProbedMediaInfo> {
  writeLine({ probeMedia: { path } });
  const next = await lines.next();
  if (next.done) {
    throw new Error('Celesta closed the media probe channel unexpectedly');
  }
  let response: ProbeMediaResponse;
  try {
    response = JSON.parse(next.value) as ProbeMediaResponse;
  } catch (error) {
    throw new Error(`invalid media probe response: ${describeError(error)}`);
  }
  if (response.error) {
    throw new Error(response.error);
  }
  if (!response.media) {
    throw new Error('Celesta returned an empty media probe response');
  }
  return response.media;
}

async function requestDecodedAudio(lines: AsyncIterator<string>, path: string): Promise<DecodedAudio> {
  writeLine({ decodeAudio: { path } });
  const next = await lines.next();
  if (next.done) {
    throw new Error('Celesta closed the audio decoding channel unexpectedly');
  }
  let response: DecodeAudioResponse;
  try {
    response = JSON.parse(next.value) as DecodeAudioResponse;
  } catch (error) {
    throw new Error(`invalid audio decoding response: ${describeError(error)}`);
  }
  if (response.error) {
    throw new Error(response.error);
  }
  if (!response.audio) {
    throw new Error('Celesta returned an empty audio decoding response');
  }
  // Read before the queue sends anything else: Celesta removes the file when
  // the next message arrives.
  const bytes = await fs.promises.readFile(response.audio.path);
  if (bytes.byteLength !== response.audio.frames * 4) {
    throw new Error(`decoded audio for ${path} is ${bytes.byteLength} bytes, expected ${response.audio.frames * 4}`);
  }
  const samples = new Float32Array(response.audio.frames);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  for (let i = 0; i < samples.length; i += 1) {
    samples[i] = view.getFloat32(i * 4, true);
  }
  return { sampleRate: response.audio.sampleRate, samples };
}

async function requestTextMeasure(
  lines: AsyncIterator<string>,
  request: MeasureTextRequest,
): Promise<TextMetrics> {
  writeLine({ measureText: request });
  return textMeasureResponse(await lines.next());
}

function textMeasureResponse(next: IteratorResult<string>): TextMetrics {
  if (next.done) {
    throw new Error('Celesta closed the text measurement channel unexpectedly');
  }
  let response: { metrics?: TextMetrics; error?: string };
  try {
    response = JSON.parse(next.value);
  } catch (error) {
    throw new Error(`invalid text measurement response: ${describeError(error)}`);
  }
  if (response.error) {
    throw new Error(response.error);
  }
  if (!response.metrics) {
    throw new Error('Celesta returned an empty text measurement response');
  }
  return response.metrics;
}

let lengthPrefixed = false;
let messageBuffer = Buffer.allocUnsafe(64 * 1024);

function writeLine(value: Message): void {
  // Synchronous hooks may immediately wait for Rust's reply. Flush the whole
  // request without depending on Node's event loop to drain stdout.
  const json = JSON.stringify(value);
  let bytes: Buffer;
  if (lengthPrefixed) {
    // A little-endian u32 byte count, then the JSON, encoded straight into a
    // buffer reused across messages.
    const length = Buffer.byteLength(json);
    if (messageBuffer.length < length + 4) {
      messageBuffer = Buffer.allocUnsafe(Math.max(length + 4, messageBuffer.length * 2));
    }
    messageBuffer.writeUInt32LE(length, 0);
    messageBuffer.write(json, 4);
    bytes = messageBuffer.subarray(0, length + 4);
  } else {
    bytes = Buffer.from(`${json}\n`);
  }
  let offset = 0;
  while (offset < bytes.length) offset += fs.writeSync(1, bytes, offset, bytes.length - offset);
}

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * For an entry importing a name from a Celesta package that does not export
 * it, such as `Circle` from `@celesta.studio/react`, an error naming the package
 * that does; undefined for any other error.
 */
function misplacedImportError(error: unknown): Error | undefined {
  // Node words the error itself, unless source maps are enabled (as `main`
  // enables them), when V8's own message comes through.
  const message = error instanceof SyntaxError ? error.message : '';
  const node = /^Named export '([^']+)' not found\. The requested module '([^']+)'/.exec(message);
  const v8 = /^The requested module '([^']+)' does not provide an export named '([^']+)'/.exec(message);
  const [name, requested] = node ? [node[1], node[2]] : v8 ? [v8[2], v8[1]] : [];
  if (name === undefined || requested === undefined) return undefined;
  const { dependencies } = require('../package.json') as { dependencies: Record<string, string> };
  let from: string | undefined;
  let provider: string | undefined;
  for (const pkg of Object.keys(dependencies).filter((dependency) => dependency.startsWith('@celesta.studio/') || dependency.startsWith('@celesta-plugin/'))) {
    try {
      if (pathToFileURL(require.resolve(pkg)).href === requested) from = pkg;
      else if (name in (require(pkg) as object)) provider ??= pkg;
    } catch {
      // A package this Node.js cannot require (an ES module before require(esm)) is skipped.
    }
  }
  return from && provider
    ? new Error(`${from} does not export ${name}; import it from ${provider}`)
    : undefined;
}

interface LoadedEntry {
  defaultExport: EntryComponent;
  /** The entry's named `prepare` export, if it has one — see `main()`. */
  prepare: (() => Promise<void>) | undefined;
  /** Each file's imports of the legacy scope, once each, in the order they resolved. */
  legacyImports: LegacyImport[];
}

/**
 * The extensions of the entry's own sources the editor watches already
 * (crates/editor/src/source.rs, `walk_sources`), and the folders it skips.
 */
const WATCHED_SOURCES = new Set(['.tsx', '.ts', '.mts', '.cts', '.jsx', '.js', '.mjs', '.cjs', '.json', '.css', '.wgsl', '.srt', '.vtt']);
const UNWATCHED_FOLDERS = new Set(['node_modules', 'dist', '.tmp', '.git']);

/** `file` with symbolic links resolved, or as it is when it cannot be. */
function realOrSelf(file: string): string {
  try {
    return fs.realpathSync(file);
  } catch {
    return file;
  }
}

/**
 * Lists, among the ready message's dependencies, every file and folder hooks'
 * esbuild plugins asked to be watched (`watched`), wherever it is, and the
 * files the bundle read (`metafile`'s inputs) that the editor would not
 * reload for on its own: those under `root` (the project's folder), outside
 * `node_modules`, and outside the entry's folder or of a kind its source
 * watch skips, such as a plugin's own file format.
 */
function trackHookReads(metafile: import('esbuild').Metafile | undefined, watched: Set<string>, entryPath: string, root: string): void {
  for (const file of watched) trackPrepareDependency(file);
  const entryFolder = realOrSelf(path.dirname(entryPath));
  const realRoot = realOrSelf(root);
  const inside = (file: string, folder: string) => {
    const relative = path.relative(folder, file);
    return relative === '' || (!relative.startsWith('..') && !path.isAbsolute(relative));
  };
  const inputs = Object.keys(metafile?.inputs ?? {})
    // Other namespaces (`v:names`) have no file to watch.
    .filter((input) => path.isAbsolute(input) || !/^[\w-]+:/.test(input))
    .map((input) => path.resolve(path.dirname(entryPath), input));
  for (const file of inputs) {
    if (watched.has(file)) continue;
    const real = realOrSelf(file);
    if (!inside(real, realRoot)) continue;
    const parts = path.relative(realRoot, real).split(path.sep);
    if (parts.includes('node_modules')) continue;
    const watchedAlready =
      inside(real, entryFolder) &&
      WATCHED_SOURCES.has(path.extname(real)) &&
      !path.relative(entryFolder, real).split(path.sep).some((part) => UNWATCHED_FOLDERS.has(part));
    if (!watchedAlready) trackPrepareDependency(file);
  }
}

/**
 * Whether a stack frame is in the package at `folder` itself, and not in
 * a dependency installed in that package's own `node_modules`: the
 * packages the entry imports report clock reads, their dependencies do not,
 * however the package manager lays them out.
 */
function inPackageFolder(frame: string, folder: string): boolean {
  const start = frame.indexOf(folder);
  return start !== -1 && !/(?:^|[\\/])node_modules[\\/]/.test(frame.slice(start + folder.length));
}

/** The esbuild namespace of the modules standing in for waiting plugins. */
const STAND_IN_NAMESPACE = 'celesta-waiting-plugin';

/** React and the Celesta packages, which every entry shares with this CLI (see `loadEntry`). */
const SHARED_RUNTIME = /^(react(?:\/jsx(?:-dev)?-runtime)?|@celesta(?:\.studio)?\/[^/]+(?:\/internal)?)$/;

/**
 * This CLI's file for a shared `specifier`, as `require.resolve` throws it.
 * React's dev runtime would need development React; Celesta's records the
 * positions on top of the production runtime.
 */
function resolveSharedRuntime(specifier: string, devRuntime: boolean): string {
  return require.resolve(
    devRuntime && specifier === 'react/jsx-dev-runtime'
      ? '@celesta.studio/react/jsx-dev-runtime'
      : runtimePackageName(currentPackageName(specifier)),
  );
}

/**
 * This CLI's file for the first-party plugin import `specifier`
 * (`@celesta-plugin/code`) when the CLI bundles that plugin's package (one
 * of its dependencies), no
 * plugin with its id is installed or waiting, and the entry's project does
 * not declare it (a declared plugin keeps the project's hint, such as one to
 * download it); undefined otherwise.
 */
function bundledPlugin(
  specifier: string,
  plugins: Plugins,
  waiting: Plugins,
  project: ProjectPlugins | undefined,
): string | undefined {
  const id = PLUGIN_SPECIFIER.exec(specifier)?.[1];
  if (id === undefined) return undefined;
  if (plugins.found.some((plugin) => plugin.id === id) || waiting.found.some((plugin) => plugin.id === id)) return undefined;
  if (project?.declared.includes(id)) return undefined;
  const name = packageOfPlugin(specifier);
  if (name === undefined) return undefined;
  // Only a package this CLI depends on is bundled with it. Another one Node.js
  // finds, such as one a pnpm workspace hoists, is not the runtime's.
  const { dependencies } = require('../package.json') as { dependencies: Record<string, string> };
  if (!Object.prototype.hasOwnProperty.call(dependencies, name)) return undefined;
  try {
    return require.resolve(name);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'MODULE_NOT_FOUND') return undefined;
    throw error;
  }
}

async function loadEntry(entryPath: string, sourceLocations: boolean): Promise<LoadedEntry> {
  const contents = path.resolve(__dirname, '../../..');
  if (process.platform === 'darwin' && path.basename(contents) === 'Contents') {
    // Keep native helper executables in the app's code directory for signing.
    process.env.ESBUILD_BINARY_PATH = path.join(contents, 'Helpers', 'esbuild');
  }
  // eslint-disable-next-line global-require -- optional, only needed by this CLI
  const esbuild = require('esbuild') as typeof import('esbuild');
  const legacyImports: LegacyImport[] = [];
  // An installed package's imports of the shared modules come back to this
  // CLI's copies. A package's dev build is the one place outside the entry
  // that names `react/jsx-dev-runtime`, and it gets Celesta's.
  const nativePackages = shareRuntimeModules((specifier) => {
    if (!SHARED_RUNTIME.test(specifier)) return undefined;
    try {
      return resolveSharedRuntime(specifier, true);
    } catch {
      return undefined;
    }
  });
  // The folders of the installed packages the entry imports, as paths
  // (CommonJS stack frames) and file URLs (ES modules').
  const packageFolders = new Set<string>();
  // esbuild names importers by their real paths.
  const entryDirectory = fs.realpathSync(path.dirname(entryPath));
  // `@celesta.studio/shader` sources and subtitle files, imported as their text.
  const baseLoader: Record<string, import('esbuild').Loader> = { '.wgsl': 'text', '.srt': 'text', '.vtt': 'text' };
  // What the plugins the entry's project declares get to change; Celesta's own
  // esbuild plugin is put before theirs once they have.
  const options: import('esbuild').BuildOptions = {
    entryPoints: [entryPath],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    // An ES module has no `require`, and esbuild's stand-in for it throws
    // `Dynamic require of "…" is not supported`. CommonJS code bundled in
    // (the entry's own, or a plugin module's packages, such as undici)
    // `require`s Node's modules, and the bundle `require`s the installed
    // packages, so it gets one. It resolves from the entry's folder, as the
    // entry's own `require` would. esbuild renames an entry's own top-level
    // `require` out of its way.
    banner: {
      js: `import { createRequire as __celestaCreateRequire } from 'node:module'; const require = __celestaCreateRequire(${JSON.stringify(pathToFileURL(entryPath).href)});`,
    },
    jsx: 'automatic',
    // `jsxDEV(type, props, key, isStatic, { fileName, lineNumber, columnNumber })`
    // for every JSX element in the entry's own files.
    ...(sourceLocations ? { jsxDev: true } : {}),
    // Error stacks name the entry's own files and lines, not the temporary
    // bundle (see `process.setSourceMapsEnabled` in `main`): a scene's error
    // in Problems points at its source. The sources are on disk already.
    sourcemap: 'inline',
    sourcesContent: false,
    // Its sources are relative to the working directory, not to the
    // temporary directory the bundle is imported from.
    sourceRoot: pathToFileURL(`${path.dirname(entryPath)}${path.sep}`).href,
    loader: baseLoader,
    // Node.js reads neither the `module` condition nor the `module` field.
    // esbuild picks the files Node.js would, so the entry and the packages
    // Node.js loads share one copy of a package, and a `module` file is not
    // `require`d as CommonJS.
    ...(nativePackages ? { conditions: [], mainFields: ['main'] } : {}),
    absWorkingDir: path.dirname(entryPath),
    logLevel: 'silent',
    define: {
      'import.meta.dirname': JSON.stringify(path.dirname(entryPath)),
      'import.meta.filename': JSON.stringify(entryPath),
      'import.meta.url': JSON.stringify(pathToFileURL(entryPath).href),
    },
    plugins: [],
  };
  // The plugin directories and the project are read once per bundle, so a
  // reload sees plugins installed since.
  const plugins = findPlugins();
  const waiting = findPlugins(process.env[WAITING_PLUGIN_PATH_ENV] ?? '');
  const project = readProjectPlugins(entryDirectory);
  const hooked: HookResult = await applyBundlerHooks(options, await hookPlugins(await plugins, await project), {
    entry: entryPath,
    projectRoot: (await project)?.root ?? entryDirectory,
    sourceLocations,
    esbuild,
  });
  const loader = hooked.options.loader ?? {};
  // `react` must resolve to the exact module instance this process's own
    // reconciler is driving, or hooks fail with "Invalid hook call"
    // (the entry's own copy of React would look for a dispatcher the
    // reconciler never set on it). The Celesta packages' React Context
    // objects (CompositionRuntimeContext, ProjectLayersContext, ProjectContext,
    // ...) and registries (registerComponent(), the character host elements)
    // need the same treatment: they must be the exact objects this CLI's own
    // renderer reads. So every `@celesta.studio/*` import stays external and resolves
    // from this CLI, which depends on all of them, through Node's own module
    // cache instead of being duplicated into the bundle or needing a project
  // install.
  const sharedRuntime: import('esbuild').Plugin = {
      name: 'shared-runtime',
      setup(build) {
        build.onResolve({ filter: SHARED_RUNTIME }, async (args) => {
          let resolved: string;
          try {
            resolved = resolveSharedRuntime(args.path, sourceLocations);
          } catch (error) {
            if ((error as NodeJS.ErrnoException).code !== 'MODULE_NOT_FOUND') throw error;
            return { errors: [{ text: `${args.path} is not a Celesta package` }] };
          }
          const current = currentPackageName(args.path);
          // Still the bundled package, with a warning naming the plugin. A
          // package that took its plugin's name (`@celesta-plugin/code`)
          // answers that plugin's import too, so only its name changes and
          // nothing needs installing.
          const moved = movedToPlugin(current);
          const renamed = moved !== undefined && runtimePackageName(current) !== current;
          const plugin = renamed ? undefined : moved;
          // An installed or waiting plugin's module is not the project's to
          // change, so its old names are not reported. esbuild gives the
          // files a module imports by their real paths, so both sides are
          // compared real.
          const importer = await realOrResolved(args.importer);
          const inPlugin = async (found: Plugins) => {
            for (const known of found.found) {
              if (isWithin(importer, await realOrResolved(known.directory))) return true;
            }
            return false;
          };
          if ((current !== args.path || moved !== undefined) && !(await inPlugin(await plugins)) && !(await inPlugin(await waiting))) {
            const file = path.relative(entryDirectory, args.importer).split(path.sep).join('/');
            if (!legacyImports.some((known) => known.file === file && known.specifier === args.path)) {
              legacyImports.push(
                plugin === undefined
                  ? { file, specifier: args.path, current: renamed ? `@celesta-plugin/${moved}` : current }
                  : { file, specifier: args.path, current: `@celesta-plugin/${plugin}`, plugin: pluginRequirement(plugin) },
              );
            }
          }
          // `require` takes the path; `import` the URL, which Windows' paths are not.
          const required = args.kind === 'require-call' || args.kind === 'require-resolve';
          return { path: required ? resolved : pathToFileURL(resolved).href, external: true };
        });
        // A plugin's module is bundled into the entry, so its own `react`
        // and `@celesta.studio/*` imports come back here and share the runtime's.
        build.onResolve({ filter: PLUGIN_SPECIFIER }, async (args) => {
          const standIns = process.env[WAITING_IMPORTS_ENV] === 'stand-in';
          let resolved = resolvePluginImport(args.path, await plugins, await waiting, standIns);
          if ('error' in resolved) {
            // A first-party plugin this CLI bundles (`@celesta-plugin/code`)
            // that no plugin folder holds, installed or waiting, and that the
            // project does not declare, is the bundled package, shared with
            // the runtime as `@celesta.studio/*` is.
            const bundled = bundledPlugin(args.path, await plugins, await waiting, await project);
            if (bundled !== undefined) {
              const required = args.kind === 'require-call' || args.kind === 'require-resolve';
              return { path: required ? bundled : pathToFileURL(bundled).href, external: true };
            }
            // The entry's project says what would install a plugin it declares.
            resolved = resolvePluginImport(args.path, await plugins, await waiting, standIns, await project);
          }
          if ('error' in resolved) return { errors: [{ text: resolved.error }] };
          if ('standIn' in resolved) {
            return { path: resolved.standIn.module, namespace: STAND_IN_NAMESPACE, pluginData: resolved.standIn };
          }
          return { path: resolved.path };
        });
        // A waiting plugin's module is bundled on its own only to learn what
        // it exports; nothing in it runs, and its imports are left alone.
        build.onLoad({ filter: /.*/, namespace: STAND_IN_NAMESPACE }, async (args) => {
          const standIn = args.pluginData as StandIn;
          const read = await esbuild.build({
            entryPoints: [standIn.module],
            bundle: true,
            write: false,
            metafile: true,
            platform: 'node',
            format: 'esm',
            jsx: 'automatic',
            loader,
            packages: 'external',
            logLevel: 'silent',
          });
          const names = Object.values(read.metafile.outputs).flatMap((output) => output.exports);
          return { contents: standInSource(standIn.id, names), loader: 'js', resolveDir: path.dirname(standIn.module) };
        });
        if (!nativePackages) return;
        // Every other import that resolves to an installed package's
        // JavaScript or native addon is left for Node.js to load, from the
        // package's folder (see `node-packages.ts`). An ES module is imported
        // by its URL. A CommonJS module or addon is `require`d by a module
        // esbuild bundles, so the entry's imports of it keep esbuild's
        // interop: named imports of `module.exports`' properties work as they
        // did when the package was bundled.
        const resolving = Symbol('resolving');
        build.onResolve({ filter: /.*/ }, async (args) => {
          if (args.pluginData === resolving || args.kind === 'entry-point' || args.kind === 'require-resolve') return undefined;
          if (args.namespace === NODE_REQUIRE_NAMESPACE) return { path: args.path, external: true };
          if (args.namespace !== 'file') return undefined;
          const result = await build.resolve(args.path, {
            kind: args.kind,
            importer: args.importer,
            resolveDir: args.resolveDir,
            namespace: args.namespace,
            with: args.with,
            pluginData: resolving,
          });
          // An import esbuild cannot resolve reports its own error.
          if (result.errors.length > 0 || result.external || result.namespace !== 'file') return undefined;
          const format = await packageFileFormat(result.path, esbuild);
          if (format === undefined) return undefined;
          const directory = packageDirectory(result.path);
          packageFolders.add(`${directory}${path.sep}`);
          packageFolders.add(`${pathToFileURL(directory).href}/`);
          if (format === 'module' && args.kind !== 'require-call') {
            return { path: pathToFileURL(result.path).href, external: true };
          }
          return { path: result.path, namespace: NODE_REQUIRE_NAMESPACE };
        });
        build.onLoad({ filter: /.*/, namespace: NODE_REQUIRE_NAMESPACE }, (args) => ({
          contents: requireSource(args.path),
          loader: 'js',
        }));
      },
  };
  let result: import('esbuild').BuildResult;
  try {
    result = await esbuild.build({
      ...hooked.options,
      metafile: true,
      plugins: [sharedRuntime, ...(hooked.options.plugins ?? [])],
    });
  } catch (error) {
    // Declared plugins that did not run may be why: a format no hook loads.
    const hints = await undeclaredRunHints(await plugins, await waiting, await project);
    if (hints.length > 0) throw new Error(`${describeError(error)}\n${hints.join('\n')}`);
    throw error;
  }
  reportSlowHooks(hooked.timings);
  const outputs = result.outputFiles ?? [];
  if (outputs.length !== 1) {
    // Which esbuild plugin wrote them is not known, but only hooks' could.
    const ids = [...hooked.timings.keys()];
    throw new Error(
      `the bundle has ${outputs.length} output files; an esbuild plugin added by the hooks of ${ids.join(', ') || 'a plugin'} wrote files of its own, which the bundle cannot hold`,
    );
  }
  const [output] = outputs;
  trackHookReads(result.metafile, hooked.watched, entryPath, (await project)?.root ?? entryDirectory);
  if (hooked.transformed.size > 0) {
    // A JSX position in a file a hook's esbuild plugin rewrote need not match
    // the file on disk, so the editor must not pick or edit by it. Asked once
    // per file: jsxDEV asks for every element it creates.
    const answers = new Map<string, boolean>();
    setUnusableSourceFile((fileName) => {
      let unusable = answers.get(fileName);
      if (unusable === undefined) {
        try {
          unusable = hooked.transformed.has(fs.realpathSync(path.resolve(path.dirname(entryPath), fileName)));
        } catch {
          unusable = false;
        }
        answers.set(fileName, unusable);
      }
      return unusable;
    });
  }

  // Runtime imports are absolute file URLs, so installed packages stay read-only.
  const bundleDirectory = fs.mkdtempSync(path.join(tmpdir(), 'celesta-entry-'));
  const bundlePath = path.join(bundleDirectory, 'entry.mjs');
  let mod: unknown;
  try {
    fs.writeFileSync(bundlePath, output.text);
    // Node names an ES module by its real path (`/private/var/…` for macOS's
    // `/var/…` temporary folder), and so do its stack traces.
    const bundleUrl = pathToFileURL(fs.realpathSync(bundlePath)).href;
    // The entry's own code and the plugin modules are in the bundle, and
    // the npm packages it imports in their folders; React and the Celesta
    // packages are not, so their own clock reads are not reported.
    const folders = [...packageFolders];
    setNondeterminismSource((frame) => frame.includes(bundleUrl) || folders.some((folder) => inPackageFolder(frame, folder)));
    mod = await import(bundleUrl);
  } catch (error) {
    throw misplacedImportError(error) ?? error;
  } finally {
    fs.rmSync(bundleDirectory, { recursive: true, force: true });
  }

  const defaultExport =
    mod !== null && typeof mod === 'object' && 'default' in mod
      ? (mod as { default: unknown }).default
      : mod;
  if (typeof defaultExport !== 'function') {
    throw new Error('the entry module must have a default export that is a React component');
  }
  const prepareExport = mod !== null && typeof mod === 'object' ? (mod as { prepare?: unknown }).prepare : undefined;
  if (prepareExport !== undefined && typeof prepareExport !== 'function') {
    throw new Error("the entry module's `prepare` export, if present, must be a function");
  }
  return {
    defaultExport: defaultExport as EntryComponent,
    prepare: prepareExport as (() => Promise<void>) | undefined,
    legacyImports,
  };
}

main();
