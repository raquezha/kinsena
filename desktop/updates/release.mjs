import { createHash, createPublicKey, sign, verify } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { readFile, stat } from 'node:fs/promises';

export const target = process.platform + '-' + process.arch;
const supported = ['linux-x64', 'darwin-x64', 'darwin-arm64'];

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

export async function verifyArchive(file, key) {
  const sidecar = file + '.sig';
  if ((await stat(sidecar)).size > 4096) throw Error('Oversized signature file');
  const { manifest, signature } = JSON.parse(await readFile(sidecar, 'utf8'));
  if (typeof manifest !== 'string' || typeof signature !== 'string' ||
      !verify(null, Buffer.from(manifest), publicPem(key), Buffer.from(signature, 'base64'))) {
    throw Error('Invalid desktop signature');
  }
  const data = JSON.parse(manifest);
  if (data.app !== 'kinsena-desktop-v1' || data.platform !== target) throw Error('Wrong app or platform');
  versionParts(data.version);
  if (data.sha256 !== await digest(file)) throw Error('Desktop archive checksum mismatch');
  return data;
}
