// Run the packaged app with a fresh profile. Only the local test fixture is loaded.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { test } from 'node:test';
import pkg from './package.json' with { type: 'json' };

const mac = process.platform === 'darwin';
const folder = process.env.KINSENA_SMOKE_DIR || join('dist', 'Kinsena-' + process.platform + '-' + process.arch);
const executable = resolve(folder,
  mac ? 'Kinsena.app/Contents/MacOS/Kinsena' : 'Kinsena');

async function until(description, check) {
  for (let attempt = 0; attempt < 150; attempt++) {
    const value = await check();
    if (value) return value;
    await delay(100);
  }
  throw Error('Timed out waiting for ' + description);
}

// The debugger is bound to loopback on a randomly assigned port for this test only.
async function evaluate(page, expression) {
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  try {
    await once(socket, 'open', { signal: AbortSignal.timeout(5000) });
    const response = once(socket, 'message', { signal: AbortSignal.timeout(5000) });
    socket.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate',
      params: { expression, returnByValue: true, awaitPromise: true } }));
    const [message] = await response;
    const { result, error } = JSON.parse(message.data);
    assert.ifError(error);
    assert.equal(result.exceptionDetails, undefined, result.exceptionDetails?.exception?.description);
    return result.result.value;
  } catch (err) {
    throw Error('Failed to evaluate ' + expression, { cause: err });
  } finally {
    socket.close();
  }
}

test('packaged launcher, isolated server window and clean reconnect', { timeout: 60000 }, async t => {
  const profile = await mkdtemp(join(tmpdir(), 'kinsena-smoke-'));
  const fixture = createServer((req, res) => {
    res.writeHead(200, { 'content-type': 'text/html' });
    res.end('<!doctype html><title>Test workspace</title><h1>Sign in</h1>');
  });
  let app, exited;
  t.after(async () => {
    if (exited) {
      app.kill();
      await exited;
    }
    fixture.close();
    fixture.closeAllConnections();
    await rm(profile, { recursive: true, force: true, maxRetries: 3 });
  });
  fixture.listen(0, '127.0.0.1');
  await once(fixture, 'listening');
  const origin = 'http://127.0.0.1:' + fixture.address().port;
  app = spawn(executable, [
    '--user-data-dir=' + profile, '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0',
    ...(!mac && !process.env.DISPLAY ? ['--ozone-platform=headless', '--disable-gpu'] : []),
  ], { stdio: 'inherit' });
  await once(app, 'spawn');
  exited = once(app, 'exit');
  const port = await until('desktop startup', async () => {
    assert.equal(app.exitCode, null, 'Kinsena exited early');
    const contents = await readFile(join(profile, 'DevToolsActivePort'), 'utf8')
      .catch(err => { if (err.code !== 'ENOENT') throw err; });
    return contents?.split('\n')[0];
  });
  async function pages() {
    const res = await fetch('http://127.0.0.1:' + port + '/json/list', { signal: AbortSignal.timeout(3000) });
    return (await res.json()).filter(page => page.type === 'page');
  }
  const launcher = await until('launcher', async () =>
    (await pages()).find(page => page.url.startsWith('file:') && page.title === 'Kinsena'));
  assert.equal(await evaluate(launcher, 'window.desktop.version()'), process.env.KINSENA_SMOKE_VERSION || pkg.version);
  for (let attempt = 0; attempt < 2; attempt++) {
    await until('connection form ready', () =>
      evaluate(launcher, "!document.querySelector('form button').disabled"));
    await evaluate(launcher, `document.querySelector('input').value = '${origin}';
      document.querySelector('form').requestSubmit()`);
    const client = await until('server sign-in', async () =>
      (await pages()).find(page => page.url === origin + '/' && page.title === 'Test workspace'));
    assert.deepEqual(await evaluate(client,
      '[typeof window.desktop, typeof window.require, typeof window.process, localStorage.length, document.cookie]'),
      ['undefined', 'undefined', 'undefined', 0, '']);
    await evaluate(client, 'localStorage.setItem("marker", "test"); document.cookie = "sample=1"');
    // Closing destroys the page's debugger socket before it can acknowledge a command.
    const close = await fetch('http://127.0.0.1:' + port + '/json/close/' + client.id,
      { signal: AbortSignal.timeout(5000) });
    assert.ok(close.ok, 'Failed to close server window');
    await until('return to launcher', async () => (await pages()).length === 1);
  }
});
