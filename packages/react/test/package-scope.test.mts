import assert from 'node:assert/strict';
import { test } from 'vitest';

import { currentPackageName, movedToPlugin, packageOfPlugin, runtimePackageName } from '../src/internal.js';

test('the scope before @celesta.studio is renamed, and nothing else is', () => {
  assert.equal(currentPackageName('@celesta/react'), '@celesta.studio/react');
  assert.equal(currentPackageName('@celesta/react/jsx-runtime'), '@celesta.studio/react/jsx-runtime');
  assert.equal(currentPackageName('@celesta.studio/react'), '@celesta.studio/react');
  assert.equal(currentPackageName('@celesta-plugin/flag'), '@celesta-plugin/flag');
  assert.equal(currentPackageName('react'), 'react');
});

test('the packages that became plugins name their plugins, and nothing else does', () => {
  assert.equal(movedToPlugin('@celesta.studio/aivis-speech'), 'aivis-speech');
  assert.equal(movedToPlugin('@celesta.studio/code'), 'code');
  assert.equal(movedToPlugin('@celesta.studio/components'), 'components');
  assert.equal(movedToPlugin('@celesta.studio/lottie'), 'lottie');
  assert.equal(movedToPlugin('@celesta.studio/voicevox'), 'voicevox');
  for (const other of ['@celesta.studio/react', '@celesta.studio/character', '@celesta.studio/shapes', '@celesta.studio/layout', '@celesta/code', '@celesta-plugin/code', 'toString']) {
    assert.equal(movedToPlugin(other), undefined, other);
  }
});

test('the runtime holds the packages named after their plugins under those names', () => {
  assert.equal(runtimePackageName('@celesta.studio/components'), '@celesta-plugin/components');
  assert.equal(runtimePackageName('@celesta.studio/code'), '@celesta-plugin/code');
  for (const same of ['@celesta.studio/voicevox', '@celesta.studio/lottie', '@celesta.studio/shapes', '@celesta.studio/character', '@celesta.studio/layout', 'react']) {
    assert.equal(runtimePackageName(same), same, same);
  }
});

test('the first-party plugin imports name the packages that serve them', () => {
  assert.equal(packageOfPlugin('@celesta-plugin/code'), '@celesta-plugin/code');
  assert.equal(packageOfPlugin('@celesta-plugin/components'), '@celesta-plugin/components');
  assert.equal(packageOfPlugin('@celesta-plugin/voicevox'), '@celesta.studio/voicevox');
  for (const other of ['@celesta-plugin/vrm', '@celesta-plugin/flag', '@celesta-plugin/shapes', '@celesta-plugin/layout', '@celesta.studio/code', 'code']) {
    assert.equal(packageOfPlugin(other), undefined, other);
  }
});
