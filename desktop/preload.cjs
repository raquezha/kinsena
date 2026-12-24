const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('desktop', {
  version: () => ipcRenderer.invoke('version'),
  notes: () => ipcRenderer.invoke('notes'),
  check: () => ipcRenderer.invoke('check'),
  connect: value => ipcRenderer.invoke('connect', value)
});
