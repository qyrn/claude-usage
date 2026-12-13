import { app, ipcMain, Menu, powerMonitor, screen, Tray, type MenuItemConstructorOptions } from 'electron'
import { IpcChannel, sessionLimitOf, type UsageState } from '../shared/usage'
import { enableAutoStartOnFirstRun, isAutoStartEnabled, setAutoStart } from './autoStart'
import { createPanelWindow, type PanelWindow } from './panelWindow'
import { renderTrayIcon } from './trayIcon'
import { createUpdater } from './updater'
import { createUsageMonitor } from './usageMonitor'

let tray: Tray | null = null
let panel: PanelWindow | null = null
let shownIconKey = ''
let shownTooltip = ''

function tooltipFor(state: UsageState): string {
  if (!state.snapshot) return `Claude : ${state.error?.message ?? 'chargement...'}`
  const lines = state.snapshot.limits.map((limit) => `${limit.label} : ${Math.round(limit.percent)} %`)
  if (state.error) lines.push(state.error.message)
  return lines.join('\n').slice(0, 127)
}

function renderState(state: UsageState): void {
  if (tray) {
    const sessionPercent = state.snapshot ? (sessionLimitOf(state.snapshot)?.percent ?? null) : null
    const scaleFactor = screen.getPrimaryDisplay().scaleFactor
    const iconKey = `${sessionPercent}@${scaleFactor}`
    if (iconKey !== shownIconKey) {
      shownIconKey = iconKey
      tray.setImage(renderTrayIcon(sessionPercent, scaleFactor))
    }
    const tooltip = tooltipFor(state)
    if (tooltip !== shownTooltip) {
      shownTooltip = tooltip
      tray.setToolTip(tooltip)
    }
  }
  panel?.window.webContents.send(IpcChannel.state, state)
}

const monitor = createUsageMonitor(renderState)
const updater = createUpdater(() => tray?.setContextMenu(buildContextMenu()))

function updateMenuItem(): MenuItemConstructorOptions {
  const readyVersion = updater.getReadyVersion()
  return readyVersion
    ? { label: `Redémarrer pour installer la ${readyVersion}`, click: () => updater.installNow() }
    : { label: 'Rechercher des mises à jour', click: () => void updater.checkNow() }
}

function buildContextMenu(): Menu {
  return Menu.buildFromTemplate([
    { label: 'Rafraîchir', click: () => void monitor.refresh() },
    {
      label: 'Lancer au démarrage',
      type: 'checkbox',
      enabled: app.isPackaged,
      checked: isAutoStartEnabled(),
      click: (item) => setAutoStart(item.checked)
    },
    { type: 'separator' },
    updateMenuItem(),
    { label: `Version ${app.getVersion()}`, enabled: false },
    { type: 'separator' },
    { label: 'Quitter', click: () => app.quit() }
  ])
}

function registerIpc(): void {
  ipcMain.on(IpcChannel.requestState, (event) => event.sender.send(IpcChannel.state, monitor.getState()))
  ipcMain.on(IpcChannel.refresh, () => void monitor.refresh())
  ipcMain.on(IpcChannel.contentHeight, (_event, height: unknown) => {
    if (typeof height === 'number' && Number.isFinite(height)) panel?.setContentHeight(height)
  })
}

if (process.platform === 'linux' && process.env.XDG_SESSION_TYPE === 'wayland') {
  app.commandLine.appendSwitch('ozone-platform', 'x11')
}

if (!app.requestSingleInstanceLock()) {
  app.quit()
} else {
  app.whenReady().then(() => {
    app.setAppUserModelId('dev.qyrn.claude-usage')
    enableAutoStartOnFirstRun()
    registerIpc()
    panel = createPanelWindow(() => void monitor.refreshIfStale())
    tray = new Tray(renderTrayIcon(null, screen.getPrimaryDisplay().scaleFactor))
    tray.setContextMenu(buildContextMenu())
    tray.on('click', (_event, bounds) => panel?.toggle(bounds))
    powerMonitor.on('resume', () => void monitor.refreshIfStale())
    monitor.start()
    updater.start()
  })

  app.on('second-instance', () => {
    if (tray) panel?.toggle(tray.getBounds())
  })
}
