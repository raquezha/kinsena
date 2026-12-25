import { execFileSync } from 'node:child_process';
import { access, copyFile, mkdir, mkdtemp, readFile, readlink, rename, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  defaultReleasesUrl,
  downloadReleaseFile,
  fetchReleasesList,
  newer,
  publicPem,
  selectDesktopRelease,
  target,
  verifyArchive,
} from './release.mjs';

const smoke = fileURLToPath(new URL('../smoke.mjs', import.meta.url));
const archive = 'release.tar.gz';

export async function initialize(root, publicKey) {
  const pem = publicPem(publicKey);
  await mkdir(root, { mode: 0o700 });
  await writeFile(join(root, 'trusted.pem'), pem, { flag: 'wx', mode: 0o600 });
}

export async function active(root) {
  const dir = await readlink(join(root, 'current')).catch(err => {
    if (err.code !== 'ENOENT') throw err;
  });
  if (!dir) return null;
  if (!/^build-[a-zA-Z0-9]+$/.test(dir)) throw Error('Unexpected active installation');
  return { dir, ...JSON.parse(await readFile(join(root, dir, 'state.json'), 'utf8')) };
}

async function checkBuild(folder, version) {
  await access(join(folder, process.platform === 'darwin' ? 'Kinsena.app/Contents/MacOS/Kinsena' : 'Kinsena'));
  if (process.platform === 'darwin') {
    execFileSync('codesign', ['--verify', '--deep', '--strict', join(folder, 'Kinsena.app')]);
  }
  execFileSync(process.execPath, ['--test', smoke], {
    env: { ...process.env, KINSENA_SMOKE_DIR: folder, KINSENA_SMOKE_VERSION: version },
    stdio: 'inherit', timeout: 90000,
  });
}

export async function install(directory, source, { verifyBuild = checkBuild } = {}) {
  const root = resolve(directory);
  const key = await readFile(join(root, 'trusted.pem'));
  const lock = join(root, '.updating');
  await mkdir(lock);
  let stage;
  try {
    const current = await active(root);
    const rollback = !source;
    if (rollback) {
      if (!current?.previous || !/^build-[a-zA-Z0-9]+$/.test(current.previous)) throw Error('No rollback available');
      source = join(root, current.previous, archive);
    }
    stage = await mkdtemp(join(root, 'build-'));
    const file = join(stage, archive);
    // Copy first. Verification and extraction must read the same private snapshot.
    await copyFile(source + '.sig', file + '.sig');
    await copyFile(source, file);
    const { version, sha256 } = await verifyArchive(file, key);
    if (rollback) {
      if (sha256 !== current.previousHash) throw Error('Previous archive changed');
    } else if (current && !newer(version, current.highest)) {
      throw Error('Update must be newer than the highest installed version');
    }
    const folder = join(stage, 'app');
    await mkdir(folder);
    execFileSync('tar', ['-xzf', file, '-C', folder], { timeout: 120000 });
    await verifyBuild(folder, version);
    const state = {
      version, sha256, highest: rollback ? current.highest : version,
      previous: rollback ? null : current?.dir,
      previousHash: rollback ? null : current?.sha256,
    };
    await writeFile(join(stage, 'state.json'), JSON.stringify(state));
    const next = join(lock, 'next');
    await symlink(basename(stage), next);
    await rename(next, join(root, 'current'));
    stage = undefined;
    return version;
  } finally {
    if (stage) await rm(stage, { recursive: true, force: true });
    await rm(lock, { recursive: true, force: true });
  }
}

export async function upgrade(directory, apiUrl = defaultReleasesUrl, options = {}) {
  const root = resolve(directory);
  // Fail before making network requests if the installation has no pinned key.
  publicPem(await readFile(join(root, 'trusted.pem')));
  const current = await active(root);
  const releases = await fetchReleasesList(apiUrl);
  const candidate = selectDesktopRelease(releases, target);
  if (!candidate) throw Error(`No signed desktop release published for ${target}`);
  if (current && !newer(candidate.version, current.highest)) {
    return { status: 'current', version: current.version };
  }
  const dlDir = await mkdtemp(join(tmpdir(), 'kinsena-dl-'));
  try {
    const file = join(dlDir, `Kinsena-${target}.tar.gz`);
    await downloadReleaseFile(candidate.sigUrl, file + '.sig', 4096);
    await downloadReleaseFile(candidate.archiveUrl, file);
    const installed = await install(root, file, options);
    return { status: 'installed', version: installed };
  } finally {
    await rm(dlDir, { recursive: true, force: true });
  }
}
