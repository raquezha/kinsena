import { execFileSync } from 'node:child_process';
import { access, copyFile, mkdir, mkdtemp, readFile, readlink, rename, rm, symlink, writeFile } from 'node:fs/promises';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { newer, publicPem, verifyArchive } from './release.mjs';

const smoke = fileURLToPath(new URL('../smoke.mjs', import.meta.url));
const archive = 'release.tar.gz';

export async function initialize(root, publicKey) {
  const pem = publicPem(publicKey);
  await mkdir(root, { mode: 0o700 });
  await writeFile(join(root, 'trusted.pem'), pem, { flag: 'wx', mode: 0o600 });
}

async function active(root) {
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

export async function install(directory, source) {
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
    await checkBuild(folder, version);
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
