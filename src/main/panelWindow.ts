import { app, BrowserWindow, screen, type Point, type Rectangle } from 'electron'
import { join } from 'node:path'

const panelWidth = 320
const edgeGap = 10
const reopenGuardMs = 250
const assumedTaskbarHeight = 48

export interface PanelWindow {
  window: BrowserWindow
  toggle: (trayBounds: Rectangle) => void
  setContentHeight: (height: number) => void
}

function hasUsableBounds(bounds: Rectangle): boolean {
  return bounds.width > 0 && bounds.height > 0
}

function anchorPointFor(trayBounds: Rectangle): Point {
  if (hasUsableBounds(trayBounds)) {
    return { x: trayBounds.x + trayBounds.width / 2, y: trayBounds.y + trayBounds.height / 2 }
  }
  const { bounds, workArea } = screen.getPrimaryDisplay()
  const taskbarReserve = workArea.height === bounds.height ? assumedTaskbarHeight : 0
  return { x: workArea.x + workArea.width, y: workArea.y + workArea.height - taskbarReserve }
}

function positionNear(window: BrowserWindow, trayBounds: Rectangle): void {
  const [, height = 0] = window.getSize()
  const anchor = anchorPointFor(trayBounds)
  const display = screen.getDisplayNearestPoint(anchor)
  const workArea = hasUsableBounds(trayBounds)
    ? display.workArea
    : { ...display.workArea, height: anchor.y - display.workArea.y }
  const x = Math.min(
    Math.max(Math.round(anchor.x - panelWidth / 2), workArea.x + edgeGap),
    workArea.x + workArea.width - panelWidth - edgeGap
  )
  const taskbarAtBottom = anchor.y > workArea.y + workArea.height / 2
  const y = taskbarAtBottom ? workArea.y + workArea.height - height - edgeGap : workArea.y + edgeGap
  window.setPosition(x, y)
}

export function createPanelWindow(onShow: () => void): PanelWindow {
  const window = new BrowserWindow({
    width: panelWidth,
    height: 240,
    show: false,
    frame: false,
    resizable: false,
    movable: false,
    minimizable: false,
    maximizable: false,
    fullscreenable: false,
    skipTaskbar: true,
    alwaysOnTop: true,
    backgroundColor: '#1b1a18',
    webPreferences: {
      preload: join(__dirname, '../preload/panel.js'),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false
    }
  })

  let hiddenAt = 0
  let lastTrayBounds: Rectangle | null = null
  window.on('blur', () => {
    hiddenAt = Date.now()
    window.hide()
  })
  let isQuitting = false
  app.on('before-quit', () => {
    isQuitting = true
  })
  window.on('close', (event) => {
    if (isQuitting) return
    event.preventDefault()
    window.hide()
  })
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  window.webContents.on('will-navigate', (event) => event.preventDefault())

  if (process.env.ELECTRON_RENDERER_URL) {
    void window.loadURL(`${process.env.ELECTRON_RENDERER_URL}/panel/index.html`)
  } else {
    void window.loadFile(join(__dirname, '../renderer/panel/index.html'))
  }

  return {
    window,
    toggle: (trayBounds) => {
      if (window.isVisible() || Date.now() - hiddenAt < reopenGuardMs) {
        window.hide()
        return
      }
      lastTrayBounds = trayBounds
      positionNear(window, trayBounds)
      window.show()
      window.focus()
      onShow()
    },
    setContentHeight: (height) => {
      const clampedHeight = Math.min(Math.max(Math.ceil(height), 120), 600)
      window.setContentSize(panelWidth, clampedHeight)
      if (lastTrayBounds) positionNear(window, lastTrayBounds)
    }
  }
}
