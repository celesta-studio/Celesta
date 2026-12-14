// The JSX dev runtime: builds the same elements as `react/jsx-runtime` and
// records where each was written.

import assert from 'node:assert/strict';
import { test } from 'vitest';
import { jsx, jsxs } from 'react/jsx-runtime';
import type { ElementType } from 'react';

import { setUnusableSourceFile, sourceOfProps } from '../src/internal.js';
import type { SourcePosition } from '../src/internal.js';
import { jsxDEV } from '../src/jsx-dev-runtime.js';

// A Celesta host type, which React's JSX types do not list.
const group = 'group' as ElementType;

const source: SourcePosition = { fileName: 'a.tsx', lineNumber: 3, columnNumber: 7 };

test('skips only rejected files until the source filter is cleared', () => {
  setUnusableSourceFile((fileName) => fileName === 'a.tsx');
  try {
    const el = jsxDEV('rect', { width: 1 }, undefined, false, source);
    assert.equal(sourceOfProps(el.props), undefined);
    const other = jsxDEV('rect', { width: 1 }, undefined, false, { ...source, fileName: 'b.tsx' });
    assert.equal(sourceOfProps(other.props)?.fileName, 'b.tsx');
  } finally {
    setUnusableSourceFile(undefined);
  }
  const el = jsxDEV('rect', { width: 1 }, undefined, false, source);
  assert.deepEqual(sourceOfProps(el.props), source);
});

test('records the source without changing the element or adding props to jsx', () => {
  const el = jsxDEV('rect', { width: 1 }, undefined, false, source);
  const expected = jsx('rect', { width: 1 });
  assert.equal(el.type, expected.type);
  assert.equal(el.key, expected.key);
  assert.deepEqual(el.props, expected.props);
  assert.deepEqual(Reflect.ownKeys(el.props as object), ['width']);
  assert.deepEqual(sourceOfProps(el.props), source);
});

test('creates the same element as jsxs for static children', () => {
  const children = ['a', 'b'];
  const el = jsxDEV('group', { children }, 'k', true, source);
  const expected = jsxs(group, { children }, 'k');
  assert.equal(el.type, expected.type);
  assert.equal(el.key, expected.key);
  assert.deepEqual(el.props, expected.props);
});

test('records nothing without a source', () => {
  assert.equal(sourceOfProps(jsxDEV('rect', {}, undefined, false).props), undefined);
  assert.equal(sourceOfProps(null), undefined);
  assert.equal(sourceOfProps(1), undefined);
});
