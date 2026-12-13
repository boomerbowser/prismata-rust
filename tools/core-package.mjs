// Finds core's repository, and the npm package inside it.
//
// The package is packages/npm/ on core's `next` branch (4.0) and core/ on `main`
// (3.2.x). A tool that reads core works with either.

import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const rust = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PACKAGES = ['packages/npm', 'core'];
const holdsPackage = (repository, path) => existsSync(join(repository, path, 'package.json'));

/**
 * Core's repository: the argument, else the workspace's `core/` beside this
 * repository, else the older `prismata-design-system/`.
 *
 * @param {string} [argument]
 * @returns {string}
 */
export function coreRepo(argument) {
  if (argument) return resolve(argument);
  const beside = ['core', 'prismata-design-system'].map((name) => resolve(rust, '..', name));
  return beside.find((repository) => PACKAGES.some((path) => holdsPackage(repository, path))) ?? beside[0];
}

/**
 * The folder of `@prismata/core` inside core's repository.
 *
 * @param {string} repository
 * @returns {string}
 */
export function corePackage(repository) {
  const found = PACKAGES.find((path) => holdsPackage(repository, path));
  if (!found) {
    throw new Error(`No @prismata/core package. Looked in ${PACKAGES.map((path) => join(repository, path)).join(' and ')}. Give the path to core's repository as the argument.`);
  }
  return join(repository, found);
}
