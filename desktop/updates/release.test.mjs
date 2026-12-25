import { test } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';
import { mkdtemp, rm, writeFile, readdir, mkdir } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { newer, signArchive, target, verifyArchive } from './release.mjs';
import { initialize, install } from './install.mjs';

const keys = () => {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519');
  return { key: publicKey.export({ type: 'spki', format: 'pem' }), privateKey };
};

async function setup(t) {
  const dir = await mkdtemp(join(tmpdir(), 'release-test-'));
  t.after(() => rm(dir, { force: true, recursive: true }));
  const file = join(dir, 'test.tar.gz');
  await writeFile(file, 'fixture');
  const { key, privateKey } = keys();
  const signed = await signArchive(file, '1.2.3', target, privateKey);
  await writeFile(file + '.sig', signed);
  return { file, key, privateKey, signed, root: join(dir, 'root') };
}

test('only strictly newer stable versions qualify', () => {
  assert.ok(newer('0.10.0', '0.9.9'));
  assert.ok(!newer('2.0.0', '2.0.0'));
  assert.ok(!newer('1.99.9', '2.0.0'));
  for (const invalid of ['01.1.1', '1.1.1-beta', 'v1.2.3', '1.2.3/path', '1.2']) {
    assert.throws(() => newer(invalid, '0.0.1'));
  }
});

test('release signature binds version, archive and platform to the pinned key', async t => {
  const { file, key, privateKey, signed } = await setup(t);
  assert.equal((await verifyArchive(file, key)).version, '1.2.3');
  await assert.rejects(verifyArchive(file, keys().key), /signature/);
  await writeFile(file + '.sig', signed.replace('1.2.3', '2.0.0'));
  await assert.rejects(verifyArchive(file, key), /signature/);
  const wrong = target === 'linux-x64' ? 'darwin-x64' : 'linux-x64';
  await writeFile(file + '.sig', await signArchive(file, '1.2.3', wrong, privateKey));
  await assert.rejects(verifyArchive(file, key), /platform/);
  await writeFile(file + '.sig', signed);
  await writeFile(file, 'truncated');
  await assert.rejects(verifyArchive(file, key), /checksum/);
});

test('initialization pins trust once and rejects unsigned or concurrent installs', async t => {
  const { root, file, key } = await setup(t);
  await initialize(root, key);
  await assert.rejects(initialize(root, keys().key), { code: 'EEXIST' });
  await rm(file + '.sig');
  await assert.rejects(install(root, file), { code: 'ENOENT' });
  assert.deepEqual(await readdir(root), ['trusted.pem']);
  await mkdir(join(root, '.updating'));
  await assert.rejects(install(root, file), { code: 'EEXIST' });
});
