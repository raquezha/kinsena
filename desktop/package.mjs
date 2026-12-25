import { packager } from '@electron/packager';
import pkg from './package.json' with {type: 'json'};
const [, , platform, arch] = process.argv;
if (!['linux-x64','darwin-x64','darwin-arm64'].includes(platform + '-' + arch)) throw Error('Unsupported platform');
await packager({
  dir: '.', out: 'dist', name: 'Kinsena', platform, arch,
  electronVersion: pkg.devDependencies.electron, electronZipDir: process.env.ELECTRON_ZIP_DIR,
  appBundleId: 'com.raquezha.kinsena', asar: true, overwrite: true, prune: false,
  // Only runtime files belong in the distributed app.
  ignore: [/^\/(?!(?:package\.json|index\.html|style\.css|icon\.png|ui\.js|(?:policy|main|preload)\.cjs)$).+/]
});
