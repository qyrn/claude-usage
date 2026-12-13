export interface DailyBudget {
  ceilingPercent: number
  dayEndsAt: string
}

export interface UsageLimit {
  kind: string
  label: string
  percent: number
  resetsAt: string | null
  dailyBudget: DailyBudget | null
}

export interface ExtraSpend {
  amount: number
  currency: string
}

export interface UsageSnapshot {
  limits: UsageLimit[]
  extraSpend: ExtraSpend | null
  fetchedAt: string
}

export type UsageErrorKind = 'auth' | 'rateLimit' | 'network' | 'unexpected'

export interface UsageError {
  message: string
  kind: UsageErrorKind
}

export interface UsageState {
  snapshot: UsageSnapshot | null
  error: UsageError | null
  isRefreshing: boolean
}

export type UsageLevel = 'normal' | 'warning' | 'critical'

export function usageLevelFor(percent: number): UsageLevel {
  if (percent >= 90) return 'critical'
  if (percent >= 70) return 'warning'
  return 'normal'
}
