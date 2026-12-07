# Project properties, companion timelines, and registered components

`defineProjectProperties`, `getProjectProperty`, `listProjectProperties`, `registerComponent`, and `getComponentSchema` come from `@celesta.studio/react`; `useProjectProperty`, `ProjectProvider`, `ProjectTimeline`, `ProjectTrack`, `useProject`, `useProjectTrack`, `loadProject`, and `loadProjectFromString` come from `@celesta.studio/project`.

## Contents

- [Choose an integration pattern](#choose-an-integration-pattern)
- [defineProjectProperties, props.json, and CLI overrides](#defineprojectproperties-propsjson-and-cli-overrides)
- [Precedence and schema validation](#precedence-and-schema-validation)
- [ProjectProvider, ProjectTimeline, and registerComponent](#projectprovider-projecttimeline-and-registercomponent)

## Choose an integration pattern

| Goal | Pattern |
| --- | --- |
| Render one `.tsx` template across variants (titles, colors, data JSONs) | `defineProjectProperties` + `props.json` / `--props-file` / `--props` |
| Switch whole color schemes via CLI or Inspector | `definePalettes` + `palettes.property()` ([react-core.md](react-core.md#theme-and-role-palettes)) |
| Read `properties` from an imported `.celesta.json` inside React | `<ProjectProvider project={…}>` + `useProjectProperty` / `useProject` |
| Composite React overlays over/under a `.celesta.json` timeline | `<ProjectTimeline />` / `<ProjectTrack id="…" />` with `--react entry.tsx --project timeline.celesta.json` |
| Render custom React components from JSON `component` items | `registerComponent` + `--react entry.tsx --project timeline.celesta.json` |

## defineProjectProperties, props.json, and CLI overrides

Declare schema at module top level; read in `prepare()` via `getProjectProperty(key)` and in components via `useProjectProperty(key)` (never read at module top level—CLI inputs arrive after module evaluation and before `prepare()`):

```tsx
import * as fs from 'node:fs/promises';
import { Composition, Text, defineProjectProperties, getProjectProperty } from '@celesta.studio/react';
import { useProjectProperty } from '@celesta.studio/project';

defineProjectProperties({
  title:  { type: 'string',  label: 'Title',  defaultValue: 'Celesta' },
  accent: { type: 'color',   label: 'Accent', defaultValue: '#ff8800' },
  size:   { type: 'number',  label: 'Size',   defaultValue: 64, min: 12, max: 200, step: 2, unit: 'px' },
  badge:  { type: 'boolean', label: 'Badge',  defaultValue: true },
  weight: { type: 'select',  label: 'Weight', defaultValue: 'bold', options: ['bold', 'regular'] },
  data:   { type: 'path',    label: 'Data',   defaultValue: './data/sample.json' },
});

let rows: { label: string; value: number }[] = [];
export async function prepare() {
  const dataPath = getProjectProperty<string>('data'); // local `path` values resolve to absolute paths; URLs stay URLs
  const raw = /^https?:\/\//i.test(dataPath)
    ? await (await fetch(dataPath)).text()
    : await fs.readFile(dataPath, 'utf8');
  rows = JSON.parse(raw);
}

export default function Card() {
  return (
    <Composition width={1280} height={720} fps={30} durationInFrames={30 + rows.length * 15}>
      <Text fontSize={useProjectProperty<number>('size')} color={useProjectProperty<string>('accent')}>
        {useProjectProperty<string>('title')}
      </Text>
    </Composition>
  );
}
```

```sh
Celesta-export --json --react card.tsx spring.mp4 --props-file variants/spring.json
Celesta-export --json --react card.tsx custom.mp4 --props-file variants/spring.json --props '{"title":"Custom"}'
node <skill>/scripts/inspect.mjs card.tsx --props-file variants/spring.json
```

## Precedence and schema validation

Highest to lowest precedence:

1. `--props <json>` (relative `path` resolves against current working directory)
2. `--props-file <file>`, else `props.json` in the entry's own folder (auto-loaded; relative `path` resolves against that file's folder)
3. `--project <file>` top-level `properties` (undeclared keys ignored)
4. Enclosing `<ProjectProvider>` (`useProjectProperty` only)
5. `defineProjectProperties()` `defaultValue` (relative `path` resolves against entry folder)

Validation runs before `prepare()` and rejects undeclared keys (in `--props` / `--props-file` / `props.json`), wrong types, non-hex colors, out-of-list `select` values, or missing local `path` files with error code `invalid_properties`. `listProjectProperties()` inspects the declared schema.

## ProjectProvider, ProjectTimeline, and registerComponent

- **Companion timelines:** `<ProjectTimeline />`, `<ProjectTrack id="…" />`, and `useProjectTrack(id)` render Rust-evaluated tracks passed via `--react entry.tsx --project project.celesta.json` (not supported in standalone `inspect.mjs` or inside `<FreezeFrame>` / `<MotionBlur>`—verify with PNG export). `loadProject(path)` and `loadProjectFromString(json)` parse `.celesta.json` files for `<ProjectProvider>`.
- **`registerComponent`:** Call at module top level using a `type` alias (not an `interface`) for JSON-compatible props; set `required: true` in the schema iff the TypeScript prop is required (`getComponentSchema(name)` reads it back), and set `settings.reactEntry` in `.celesta.json`:

  ```tsx
  import { LowerThird } from '@celesta.studio/components';
  import { registerComponent } from '@celesta.studio/react';

  type CardProps = { name: string; role?: string };
  registerComponent<CardProps>('SpeakerCard', ({ name, role }) => (
    <LowerThird title={name} subtitle={role} />
  ), {
    name: { type: 'string', defaultValue: 'Mira', required: true },
    role: { type: 'string', defaultValue: 'Host' },
  });
  ```
