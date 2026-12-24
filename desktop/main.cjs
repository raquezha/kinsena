const { app, BrowserWindow, Menu, ipcMain, shell, session } = require('electron');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { serverOrigin, releases, newest } = require('./policy.cjs');
const launcherURL = pathToFileURL(path.join(__dirname, 'index.html')).href;
const isolated = { sandbox: true, contextIsolation: true, nodeIntegration: false };
let launcher, client;

function restrict(win, allowed) {
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  for (const name of ['will-frame-navigate', 'will-redirect']) {
    win.webContents.on(name, (event, url) => {
      if (!allowed(event.url || url)) event.preventDefault();
    });
  }
}

function showLauncher() {
  if (launcher) return launcher.show();
  launcher = new BrowserWindow({ width: 490, height: 520, resizable: false,
    icon: path.join(__dirname, 'icon.png'),
    webPreferences: { ...isolated, preload: path.join(__dirname, 'preload.cjs') } });
  restrict(launcher, () => false);
  launcher.on('closed', () => { launcher = null; });
  launcher.loadURL(launcherURL);
}

function handle(channel, callback) {
  ipcMain.handle(channel, (event, ...args) => {
    if (event.sender !== launcher?.webContents || event.senderFrame !== event.sender.mainFrame ||
        event.senderFrame.url !== launcherURL) throw Error('Invalid caller');
    return callback(...args);
  });
}

app.on('session-created', s => {
  s.setPermissionRequestHandler((_contents, _permission, done) => done(false));
  s.setPermissionCheckHandler(() => false);
  s.on('will-download', event => event.preventDefault());
});
app.whenReady().then(() => {
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    { label: 'Kinsena', submenu: [
      { label: 'Server and updates', accelerator: 'CmdOrCtrl+,', click: showLauncher },
      { role: 'close' }, { role: 'quit' }] },
    { role: 'editMenu' }, { role: 'viewMenu' }
  ]));
  handle('version', () => app.getVersion());
  handle('notes', () => shell.openExternal(releases));
  handle('check', async () => {
    const signal = AbortSignal.timeout(10000);
    const tags = [];
    for (let page = 1; page <= 10; page++) {
      const res = await fetch('https://api.github.com/repos/raquezha/kinsena/releases?per_page=100&page=' + page, { signal });
      if (!res.ok) throw Error('Unavailable');
      const rows = await res.json();
      tags.push(...rows);
      if (rows.length < 100) return newest(tags, app.getVersion());
    }
    throw Error('Incomplete release list');
  });
  handle('connect', async value => {
    const origin = serverOrigin(value);
    if (client) throw Error('Close the current server first');
    const win = new BrowserWindow({ width: 1180, height: 840, show: false,
      webPreferences: { ...isolated, session: session.fromPartition('server-' + crypto.randomUUID()) } });
    client = win;
    restrict(win, url => new URL(url).origin === origin);
    win.on('closed', () => { client = null; showLauncher(); });
    try {
      await win.loadURL(origin);
      win.show();
      launcher?.hide();
    } catch {
      if (!win.isDestroyed()) win.destroy();
      throw Error('Connection failed');
    }
  });
  showLauncher();
});
app.on('before-quit', () => { if (client) client.removeAllListeners('closed'); });
app.on('window-all-closed', () => app.quit());
