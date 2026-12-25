import { createPrivateKey } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { initialize, install, upgrade } from './install.mjs';
import { generateSigningKeys, signArchive, verifyArchive } from './release.mjs';

const [command, first, ...args] = process.argv.slice(2);
if (command === 'keygen' && first && args.length === 1 && args[0]) {
  await generateSigningKeys(first, args[0]);
  console.log('Generated Ed25519 signing keypair');
} else if (command === 'sign' && first && args.length === 3) {
  const [version, platform, keyFile] = args;
  const key = createPrivateKey(await readFile(keyFile));
  const signed = await signArchive(first, version, platform, key);
  await writeFile(first + '.sig', signed, { flag: 'wx' });
} else if (command === 'verify' && first && args.length >= 1 && args.length <= 2) {
  const [keyFile, platform] = args;
  const info = await verifyArchive(first, await readFile(keyFile), platform);
  console.log('Verified', info.platform, info.version, info.sha256);
} else if (command === 'init' && first && args.length === 1) {
  await initialize(first, await readFile(args[0]));
} else if (first && ((command === 'install' && args.length === 1 && args[0]) ||
                     (command === 'rollback' && args.length === 0))) {
  console.log('Active desktop version', await install(first, args[0]));
} else if (command === 'upgrade' && first && args.length <= 1) {
  const result = await upgrade(first, args[0]);
  console.log(
    result.status === 'current'
      ? `Desktop ${result.version} is current`
      : `Upgraded desktop to ${result.version}`,
  );
} else {
  throw Error(
    'Expected keygen PRIVATE_KEY PUBLIC_KEY, sign ARCHIVE VERSION PLATFORM PRIVATE_KEY, ' +
    'verify ARCHIVE PUBLIC_KEY [PLATFORM], init ROOT PUBLIC_KEY, install ROOT ARCHIVE, ' +
    'upgrade ROOT [RELEASES_API_URL] or rollback ROOT',
  );
}
