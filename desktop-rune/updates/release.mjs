import { createHash, createPublicKey, generateKeyPairSync, sign, verify } from 'node:crypto';
import { createReadStream, createWriteStream } from 'node:fs';
import { readFile, stat, writeFile } from 'node:fs/promises';

export const target = process.platform + '-' + process.arch;
export const supported = ['linux-x64', 'darwin-x64', 'darwin-arm64', 'windows-x64'];
export const defaultReleasesUrl = 'https://api.github.com/repos/raquezha/kinsena/releases';

const MAX_SIG_BYTES = 4096;
const MAX_JSON_BYTES = 5 * 1024 * 1024;
const MAX_ARCHIVE_BYTES = 500 * 1024 * 1024;

export function versionParts(version) {
  if (typeof version !== 'string' || !/^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$/.test(version)) {
    throw Error('Expected a stable desktop version');
  }
  return version.split('.').map(Number);
}

export function newer(version, installed) {
  const next = versionParts(version);
  const current = versionParts(installed);
  for (let i = 0; i < 3; i++) if (next[i] !== current[i]) return next[i] > current[i];
  return false;
}

export function publicPem(key) {
  const parsed = createPublicKey(key);
  if (parsed.asymmetricKeyType !== 'ed25519') throw Error('Expected an Ed25519 public key');
  return parsed.export({ format: 'pem', type: 'spki' });
}

export async function generateSigningKeys(privateKeyFile, publicKeyFile) {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const privPem = privateKey.export({ format: 'pem', type: 'pkcs8' });
  const pubPem = publicKey.export({ format: 'pem', type: 'spki' });
  await writeFile(privateKeyFile, privPem, { flag: 'wx', mode: 0o600 });
  await writeFile(publicKeyFile, pubPem, { flag: 'wx', mode: 0o644 });
}

async function digest(file) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest('hex');
}

// Sign the exact manifest bytes, including app identity, platform and version.
export async function signArchive(file, version, platform, key) {
  versionParts(version);
  if (!supported.includes(platform)) throw Error('Unsupported desktop platform');
  if (key.asymmetricKeyType !== 'ed25519' || key.type !== 'private') throw Error('Expected an Ed25519 private key');
  const manifest = JSON.stringify({
    app: 'kinsena-desktop-v1', version, platform, sha256: await digest(file),
  });
  return JSON.stringify({ manifest, signature: sign(null, Buffer.from(manifest), key).toString('base64') });
}

export async function verifyArchive(file, key, expectedPlatform = target) {
  if (!supported.includes(expectedPlatform)) throw Error('Unsupported desktop platform');
  const sidecar = file + '.sig';
  if ((await stat(sidecar)).size > MAX_SIG_BYTES) throw Error('Oversized signature file');
  const { manifest, signature } = JSON.parse(await readFile(sidecar, 'utf8'));
  if (typeof manifest !== 'string' || typeof signature !== 'string' ||
      !verify(null, Buffer.from(manifest), publicPem(key), Buffer.from(signature, 'base64'))) {
    throw Error('Invalid desktop signature');
  }
  const data = JSON.parse(manifest);
  if (data.app !== 'kinsena-desktop-v1' || data.platform !== expectedPlatform) throw Error('Wrong app or platform');
  versionParts(data.version);
  if (data.sha256 !== await digest(file)) throw Error('Desktop archive checksum mismatch');
  return data;
}

export function allowedReleaseUrl(value) {
  const u = new URL(value);
  if (u.username || u.password) throw Error('Credentials not allowed in release URL');
  const local = ['localhost', '127.0.0.1', '[::1]'].includes(u.hostname);
  if (u.protocol !== 'https:' && !(local && u.protocol === 'http:')) {
    throw Error('Release URL must use HTTPS');
  }
  return u.href;
}

export function selectDesktopRelease(releases, platform = target) {
  if (!supported.includes(platform)) throw Error('Unsupported desktop platform');
  if (!Array.isArray(releases)) throw Error('Invalid release list');
  const archiveName = `Kinsena-${platform}.tar.gz`;
  const sigName = `${archiveName}.sig`;
  const candidates = [];
  for (const r of releases) {
    if (!r || r.prerelease || r.draft || typeof r.tag_name !== 'string') continue;
    const match = /^desktop-v(.+)$/.exec(r.tag_name);
    if (!match) continue;
    let version;
    try {
      versionParts(match[1]);
      version = match[1];
    } catch {
      continue;
    }
    const assets = Array.isArray(r.assets) ? r.assets : [];
    const archiveAsset = assets.find(a => a?.name === archiveName && typeof a.browser_download_url === 'string');
    const sigAsset = assets.find(a => a?.name === sigName && typeof a.browser_download_url === 'string');
    if (!archiveAsset || !sigAsset) continue;
    candidates.push({
      version,
      tag: r.tag_name,
      archiveUrl: allowedReleaseUrl(archiveAsset.browser_download_url),
      sigUrl: allowedReleaseUrl(sigAsset.browser_download_url),
    });
  }
  candidates.sort((a, b) => (newer(a.version, b.version) ? -1 : newer(b.version, a.version) ? 1 : 0));
  return candidates[0] || null;
}

export async function fetchReleasesList(apiUrl = defaultReleasesUrl) {
  const base = new URL(allowedReleaseUrl(apiUrl));
  const rows = [];
  for (let page = 1; page <= 10; page++) {
    const pageUrl = new URL(base.href);
    if (!pageUrl.searchParams.has('per_page')) pageUrl.searchParams.set('per_page', '100');
    pageUrl.searchParams.set('page', String(page));
    const res = await fetch(pageUrl.href, {
      redirect: 'follow',
      headers: { accept: 'application/vnd.github+json' },
      signal: AbortSignal.timeout(15000),
    });
    if (!res.ok) throw Error(`Release check failed (${res.status})`);
    allowedReleaseUrl(res.url);
    const bytes = [];
    let total = 0;
    for await (const chunk of res.body) {
      total += chunk.length;
      if (total > MAX_JSON_BYTES) throw Error('Oversized release metadata');
      bytes.push(chunk);
    }
    const batch = JSON.parse(Buffer.concat(bytes).toString('utf8'));
    if (!Array.isArray(batch)) throw Error('Expected an array of releases');
    rows.push(...batch);
    if (batch.length < 100) return rows;
  }
  throw Error('Incomplete release list');
}

export async function downloadReleaseFile(url, destination, maxBytes = MAX_ARCHIVE_BYTES) {
  const safeUrl = allowedReleaseUrl(url);
  const res = await fetch(safeUrl, {
    redirect: 'follow',
    signal: AbortSignal.timeout(120000),
  });
  if (!res.ok || !res.body) throw Error(`Download failed (${res.status})`);
  allowedReleaseUrl(res.url);
  const out = createWriteStream(destination, { flags: 'wx', mode: 0o600 });
  let total = 0;
  try {
    for await (const chunk of res.body) {
      total += chunk.length;
      if (total > maxBytes) throw Error('Downloaded file exceeds size limit');
      if (!out.write(chunk)) await new Promise((resolve, reject) => {
        out.once('drain', resolve);
        out.once('error', reject);
      });
    }
    await new Promise((resolve, reject) => {
      out.end(err => (err ? reject(err) : resolve()));
    });
  } catch (err) {
    out.destroy();
    throw err;
  }
}
