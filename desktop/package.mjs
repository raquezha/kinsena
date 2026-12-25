import { packager } from '@electron/packager';
import pkg from './package.json' with {type: 'json'};
const [, , platform, arch] = process.argv;
if (!['linux-x64','darwin-x64','darwin-arm64'].includes(platform + '-' + arch)) throw Error('Unsupported platform');
await packager({
  dir: '.', out: 'dist', name: 'Kinsena', platform, arch,
  electronVersion: pkg.devDependencies.electron, electronZipDir: process.env.ELECTRON_ZIP_DIR,
  appBundleId: 'com.raquezha.kinsena', asar: true, overwrite: true, prune: false,
  ignore: [/^\/(node_modules|dist|\.git|package-lock|package.mjs|smoke.mjs|.*\.test\.cjs|README)/]
});
