const releases = 'https://github.com/raquezha/kinsena/releases';

function serverOrigin(value) {
  const u = new URL(value);
  const local = ['localhost', '127.0.0.1', '[::1]'].includes(u.hostname);
  if ((u.protocol !== 'https:' && !(local && u.protocol === 'http:')) ||
      u.href !== u.origin + '/') throw Error('Invalid server');
  return u.origin;
}

function newest(tags, installed) {
  const versions = tags.filter(r => !r.prerelease && !r.draft)
    .map(r => /^desktop-v((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/.exec(r.tag_name)?.[1])
    .filter(Boolean).sort((a,b) => b.localeCompare(a, 'en', { numeric: true }));
  if (!versions.length) return 'No desktop release published';
  const version = versions[0];
  return version.localeCompare(installed, 'en', { numeric: true }) > 0
    ? 'Desktop ' + version + ' available' : 'Desktop is current';
}

module.exports = { serverOrigin, releases, newest };
