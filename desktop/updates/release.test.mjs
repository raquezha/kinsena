import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createPrivateKey, generateKeyPairSync } from 'node:crypto';
import { once } from 'node:events';
import { createReadStream } from 'node:fs';
import { mkdtemp, rm, writeFile, readFile, readdir, mkdir, stat } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  allowedReleaseUrl,
  generateSigningKeys,
  newer,
  selectDesktopRelease,
  signArchive,
  target,
  verifyArchive,
} from './release.mjs';
import { active, initialize, install, upgrade } from './install.mjs';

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
  return { dir, file, key, privateKey, signed, root: join(dir, 'root') };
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
  const other = target === 'linux-x64' ? 'darwin-arm64' : 'linux-x64';
  await writeFile(file + '.sig', await signArchive(file, '1.2.3', other, privateKey));
  await assert.rejects(verifyArchive(file, key), /platform/);
  assert.equal((await verifyArchive(file, key, other)).platform, other);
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

test('keygen writes restricted Ed25519 keys without overwriting and round-trips sign/verify', async t => {
  const { dir, file } = await setup(t);
  const privFile = join(dir, 'desktop.key');
  const pubFile = join(dir, 'desktop.pub.pem');
  await generateSigningKeys(privFile, pubFile);
  await assert.rejects(generateSigningKeys(privFile, pubFile), { code: 'EEXIST' });
  if (process.platform !== 'win32') {
    assert.equal((await stat(privFile)).mode & 0o777, 0o600);
  }
  const priv = createPrivateKey(await readFile(privFile));
  const pub = await readFile(pubFile);
  const archiveFile = join(dir, 'signed.tar.gz');
  await writeFile(archiveFile, await readFile(file));
  await writeFile(archiveFile + '.sig', await signArchive(archiveFile, '0.2.0', 'darwin-x64', priv));
  const verified = await verifyArchive(archiveFile, pub, 'darwin-x64');
  assert.equal(verified.version, '0.2.0');
  assert.equal(verified.platform, 'darwin-x64');
});

test('release URL policy and selector enforce HTTPS, platform assets, and stable desktop tags', () => {
  assert.equal(allowedReleaseUrl('https://github.com/example/releases'), 'https://github.com/example/releases');
  assert.equal(allowedReleaseUrl('http://127.0.0.1:9000/releases'), 'http://127.0.0.1:9000/releases');
  for (const bad of ['http://example.com/r', 'https://user:pass@example.com/r', 'file:///tmp/a']) {
    assert.throws(() => allowedReleaseUrl(bad));
  }

  const assetName = `Kinsena-${target}.tar.gz`;
  const list = [
    { tag_name: 'v9.9.9', assets: [{ name: assetName, browser_download_url: 'https://example.com/a' }, { name: assetName + '.sig', browser_download_url: 'https://example.com/s' }] },
    { tag_name: 'desktop-v3.0.0', prerelease: true, assets: [{ name: assetName, browser_download_url: 'https://example.com/a' }, { name: assetName + '.sig', browser_download_url: 'https://example.com/s' }] },
    { tag_name: 'desktop-v2.0.0', draft: true, assets: [{ name: assetName, browser_download_url: 'https://example.com/a' }, { name: assetName + '.sig', browser_download_url: 'https://example.com/s' }] },
    { tag_name: 'desktop-v1.5.0', assets: [{ name: assetName, browser_download_url: 'https://example.com/only-tar' }] },
    { tag_name: 'desktop-v0.2.0', assets: [{ name: assetName, browser_download_url: 'https://example.com/0.2.tar.gz' }, { name: assetName + '.sig', browser_download_url: 'https://example.com/0.2.sig' }] },
    { tag_name: 'desktop-v0.10.0', assets: [{ name: assetName, browser_download_url: 'https://example.com/0.10.tar.gz' }, { name: assetName + '.sig', browser_download_url: 'https://example.com/0.10.sig' }] },
  ];
  const chosen = selectDesktopRelease(list, target);
  assert.equal(chosen?.version, '0.10.0');
  assert.equal(chosen?.archiveUrl, 'https://example.com/0.10.tar.gz');
});

test('remote upgrade downloads, verifies, installs atomically, rejects tampering, and supports rollback', async t => {
  const { dir, root, key, privateKey } = await setup(t);
  await initialize(root, key);

  const buildTar = async (version, markerText) => {
    const src = join(dir, `pkg-${version}`);
    await mkdir(src, { recursive: true });
    await writeFile(join(src, 'marker.txt'), `${version}:${markerText}`);
    const tarPath = join(dir, `Kinsena-${version}-${target}.tar.gz`);
    execFileSync('tar', ['-czf', tarPath, '-C', src, '.'], {
      env: { ...process.env, COPYFILE_DISABLE: '1' },
    });
    const sigPath = tarPath + '.sig';
    await writeFile(sigPath, await signArchive(tarPath, version, target, privateKey));
    return { tarPath, sigPath };
  };

  const v1 = await buildTar('1.0.0', 'first');
  const v2 = await buildTar('1.1.0', 'second');

  let currentReleases = [];
  let tamperTar = false;
  let downloads = 0;

  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1');
    if (url.pathname === '/releases') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify(currentReleases));
      return;
    }
    if (url.pathname === '/v1.tar.gz') {
      downloads++;
      createReadStream(v1.tarPath).pipe(res);
      return;
    }
    if (url.pathname === '/v1.sig') {
      createReadStream(v1.sigPath).pipe(res);
      return;
    }
    if (url.pathname === '/v2.tar.gz') {
      downloads++;
      if (tamperTar) {
        res.writeHead(200);
        res.end('corrupted-archive-bytes');
        return;
      }
      createReadStream(v2.tarPath).pipe(res);
      return;
    }
    if (url.pathname === '/v2.sig') {
      createReadStream(v2.sigPath).pipe(res);
      return;
    }
    res.writeHead(404).end();
  });

  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => server.close());
  const base = `http://127.0.0.1:${server.address().port}`;
  const assetName = `Kinsena-${target}.tar.gz`;

  const verifyMarker = async (folder, expectedVersion) => {
    const text = await readFile(join(folder, 'marker.txt'), 'utf8');
    assert.ok(text.startsWith(expectedVersion + ':'));
  };

  currentReleases = [{
    tag_name: 'desktop-v1.0.0',
    assets: [
      { name: assetName, browser_download_url: `${base}/v1.tar.gz` },
      { name: assetName + '.sig', browser_download_url: `${base}/v1.sig` },
    ],
  }];

  // 1. Fresh install from remote
  const first = await upgrade(root, `${base}/releases`, { verifyBuild: verifyMarker });
  assert.deepEqual(first, { status: 'installed', version: '1.0.0' });
  assert.equal(downloads, 1);
  assert.equal(await readFile(join(root, 'current', 'app', 'marker.txt'), 'utf8'), '1.0.0:first');

  // 2. Re-running when already current skips download
  const same = await upgrade(root, `${base}/releases`, { verifyBuild: verifyMarker });
  assert.deepEqual(same, { status: 'current', version: '1.0.0' });
  assert.equal(downloads, 1);

  // 3. Tampered 1.1.0 download is rejected before extraction and leaves 1.0.0 intact
  currentReleases.push({
    tag_name: 'desktop-v1.1.0',
    assets: [
      { name: assetName, browser_download_url: `${base}/v2.tar.gz` },
      { name: assetName + '.sig', browser_download_url: `${base}/v2.sig` },
    ],
  });
  tamperTar = true;
  await assert.rejects(upgrade(root, `${base}/releases`, { verifyBuild: verifyMarker }), /checksum mismatch/);
  assert.equal((await active(root))?.version, '1.0.0');
  assert.equal(await readFile(join(root, 'current', 'app', 'marker.txt'), 'utf8'), '1.0.0:first');

  // 4. Valid 1.1.0 upgrades atomically, and rollback restores 1.0.0 while keeping highest=1.1.0
  tamperTar = false;
  const second = await upgrade(root, `${base}/releases`, { verifyBuild: verifyMarker });
  assert.deepEqual(second, { status: 'installed', version: '1.1.0' });
  assert.equal(await readFile(join(root, 'current', 'app', 'marker.txt'), 'utf8'), '1.1.0:second');

  const rolledBack = await install(root, undefined, { verifyBuild: verifyMarker });
  assert.equal(rolledBack, '1.0.0');
  assert.equal(await readFile(join(root, 'current', 'app', 'marker.txt'), 'utf8'), '1.0.0:first');

  // Replay of 1.1.0 after rollback is blocked because highest installed is 1.1.0
  const replay = await upgrade(root, `${base}/releases`, { verifyBuild: verifyMarker });
  assert.deepEqual(replay, { status: 'current', version: '1.0.0' });
});
