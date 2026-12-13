import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { UsageState } from './usage'

export function onUsageState(listener: (state: UsageState) => void): void {
  void listen<UsageState>('usage:state', (event) => listener(event.payload))
}

export function requestUsageState(): Promise<UsageState> {
  return invoke<UsageState>('request_state')
}

export function refreshUsage(): void {
  void invoke('refresh')
}

export function reportContentHeight(height: number): void {
  void invoke('report_content_height', { height })
}
