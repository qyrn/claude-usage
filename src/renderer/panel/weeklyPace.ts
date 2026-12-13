import type { UsageLimit } from '../../shared/usage'

const oneDayMs = 24 * 60 * 60_000
const weeklyWindowMs = 7 * oneDayMs

export interface WeeklyPace {
  evenPacePercent: number
  dailyBudgetPercent: number
  isAheadOfPace: boolean
}

export function weeklyPaceOf(limit: UsageLimit, now: number): WeeklyPace | null {
  if (!limit.kind.startsWith('weekly') || !limit.resetsAt) return null
  const remainingMs = new Date(limit.resetsAt).getTime() - now
  if (!(remainingMs > 0 && remainingMs <= weeklyWindowMs)) return null
  const evenPacePercent = (1 - remainingMs / weeklyWindowMs) * 100
  const remainingPercent = Math.max(0, 100 - limit.percent)
  return {
    evenPacePercent,
    dailyBudgetPercent: remainingPercent / Math.max(1, remainingMs / oneDayMs),
    isAheadOfPace: limit.percent > evenPacePercent
  }
}
