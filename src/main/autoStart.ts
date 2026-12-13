import { app } from 'electron'
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'

const initializedMarkerPath = (): string => join(app.getPath('userData'), 'autostart-initialized')

const linuxDesktopEntryPath = (): string =>
  join(process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), 'autostart', 'claude-usage.desktop')

function linuxDesktopEntry(): string {
  const executablePath = process.env.APPIMAGE ?? process.execPath
  return [
    '[Desktop Entry]',
    'Type=Application',
    'Name=Claude Usage',
    'Comment=Pourcentage de ta session Claude dans la barre système',
    `Exec="${executablePath}"`,
    'Icon=claude-usage',
    'Terminal=false',
    'Categories=Utility;',
    ''
  ].join('\n')
}

export function isAutoStartEnabled(): boolean {
  if (process.platform === 'linux') return existsSync(linuxDesktopEntryPath())
  return app.getLoginItemSettings().openAtLogin
}

export function setAutoStart(enabled: boolean): void {
  if (process.platform !== 'linux') {
    app.setLoginItemSettings({ openAtLogin: enabled })
    return
  }
  const entryPath = linuxDesktopEntryPath()
  if (!enabled) {
    rmSync(entryPath, { force: true })
    return
  }
  mkdirSync(dirname(entryPath), { recursive: true })
  writeFileSync(entryPath, linuxDesktopEntry())
}

export function enableAutoStartOnFirstRun(): void {
  if (!app.isPackaged || existsSync(initializedMarkerPath())) return
  setAutoStart(true)
  writeFileSync(initializedMarkerPath(), '')
}
