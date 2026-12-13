// node --test tools/core-package.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { corePackage, coreRepo } from './core-package.mjs';

/** A folder holding an @prismata/core manifest at each of the given paths. */
function repository(t, ...packages) {
  const root = mkdtempSync(join(tmpdir(), 'core-package-'));
  t.after(() => rmSync(root, { recursive: true }));
  for (const path of packages) {
    mkdirSync(join(root, path), { recursive: true });
    writeFileSync(join(root, path, 'package.json'), '{"name":"@prismata/core"}');
  }
  return root;
}

test('packages/npm wins over core', (t) => {
  const root = repository(t, 'core', 'packages/npm');
  assert.equal(corePackage(root), join(root, 'packages/npm'));
});

test('core alone is found', (t) => {
  const root = repository(t, 'core');
  assert.equal(corePackage(root), join(root, 'core'));
});

test('a folder with neither is an error that names both', (t) => {
  const root = repository(t);
  assert.throws(() => corePackage(root), (error) =>
    error.message.includes(join(root, 'packages/npm')) && error.message.includes(join(root, 'core')));
});

test('a repository given by hand is used as it is', (t) => {
  const root = repository(t, 'core');
  assert.equal(coreRepo(root), root);
});
