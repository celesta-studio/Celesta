import { expect, expectTypeOf, test } from 'vitest';

import { KNOWN_HOOKS, definePlugin } from '../src/index.js';
import type { BuildOptions, BundlerContext, BundlerHook, PluginHooks } from '../src/index.js';

test('definePlugin returns its argument', () => {
  const hooks: PluginHooks = { bundler: (options) => options };
  expect(definePlugin(hooks)).toBe(hooks);
});

test('KNOWN_HOOKS lists bundler', () => {
  expect(KNOWN_HOOKS).toEqual(['bundler']);
});

test('a bundler hook receives BuildOptions and the context', () => {
  expectTypeOf<Parameters<BundlerHook>[0]>().toEqualTypeOf<BuildOptions>();
  expectTypeOf<Parameters<BundlerHook>[1]>().toEqualTypeOf<BundlerContext>();
  expectTypeOf<ReturnType<BundlerHook>>().toEqualTypeOf<BuildOptions | Promise<BuildOptions>>();
});
