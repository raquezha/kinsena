// Native end-to-end drill. All key material and installations are disposable.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { generateKeyPairSync } from 'node:crypto';
import { copyFile, mkdtemp, mkdir, readlink, rm, truncate, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { packager } from '@electron/packager';
import pkg from '../package.json' with { type: 'json' };
import { initialize, install } from './install.mjs';
import { signArchive, target } from './release.mjs';

const work = await mkdtemp(join(tmpdir(), 'kinsena-update-'));
const root = join(work, 'installed');
const active = () => readlink(join(root, 'current'));
const { privateKey, publicKey } = generateKeyPairSync('ed25519');
const key = publicKey.export({ type: 'spki', format: 'pem' });

async function archive(folder, version) {
  const file = join(work, version + '.tar.gz');
  execFileSync('tar', ['-czf', file, '-C', folder, '.'], {
    env: { ...process.env, COPYFILE_DISABLE: '1' },
  });
  await writeFile(file + '.sig', await signArchive(file, version, target, privateKey));
  return file;
}

try {
  const initial = pkg.version;
  const next = initial.split('.').map((part, i) => i === 2 ? Number(part) + 1 : part).join('.');
  await initialize(root, key);
  const first = await archive(resolve('dist', 'Kinsena-' + target), initial);
  assert.equal(await install(root, first), initial);
  const old = await active();

  // Build a separate higher version without touching the working tree.
  const src = join(work, 'src');
  await mkdir(src);
  for (const name of ['index.html', 'ui.js', 'style.css', 'icon.png', 'policy.cjs', 'main.cjs', 'preload.cjs']) {
    await copyFile(name, join(src, name));
  }
  await writeFile(join(src, 'package.json'), JSON.stringify({ ...pkg, version: next }));
  const [folder] = await packager({
    name: 'Kinsena', dir: src, out: join(work, 'out'), asar: true, prune: false,
    appBundleId: 'com.raquezha.kinsena', electronVersion: pkg.devDependencies.electron,
    electronZipDir: process.env.ELECTRON_ZIP_DIR,
  });
  if (process.platform === 'darwin') {
    execFileSync('codesign', ['--force', '--deep', '--sign', '-', join(folder, 'Kinsena.app')]);
  }
  const second = await archive(folder, next);
  await assert.rejects(install(root, first), /must be newer/);
  assert.equal(await active(), old);
  assert.equal(await install(root, second), next);
  const updated = await active();
  assert.notEqual(updated, old);

  // A correctly signed but unlaunchable candidate must leave current untouched.
  const broken = join(work, 'broken');
  await mkdir(broken);
  const bad = await archive(broken, '999.0.0');
  await assert.rejects(install(root, bad), /ENOENT/);
  assert.equal(await active(), updated);
  assert.equal(await install(root), initial);
  await assert.rejects(install(root, second), /must be newer/);
  await assert.rejects(install(root), /No rollback/);
  const restored = await active();
  await truncate(second, 128);
  await assert.rejects(install(root, second), /checksum mismatch/);
  assert.equal(await active(), restored);
  console.log(target, 'verified', initial, '→', next, '→', initial, 'and rejected broken, replayed and truncated updates');
} finally {
  await rm(work, { recursive: true, force: true });
}
