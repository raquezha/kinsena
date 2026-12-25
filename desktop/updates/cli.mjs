import { createPrivateKey } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { initialize, install } from './install.mjs';
import { signArchive } from './release.mjs';

const [command, root, ...args] = process.argv.slice(2);
if (command === 'sign' && args.length === 3) {
  const [version, platform, keyFile] = args;
  const key = createPrivateKey(await readFile(keyFile));
  const signed = await signArchive(root, version, platform, key);
  await writeFile(root + '.sig', signed, { flag: 'wx' });
} else if (command === 'init' && args.length === 1) {
  await initialize(root, await readFile(args[0]));
} else if (root && ((command === 'install' && args.length === 1 && args[0]) ||
                    (command === 'rollback' && args.length === 0))) {
  console.log('Active desktop version', await install(root, args[0]));
} else {
  throw Error('Expected sign ARCHIVE VERSION PLATFORM PRIVATE_KEY, init ROOT PUBLIC_KEY, install ROOT ARCHIVE or rollback ROOT');
}
