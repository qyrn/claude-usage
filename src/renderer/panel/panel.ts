import { usageLevelFor, type DailyBudget, type UsageLimit, type UsageState } from './usage'
import { onUsageState, refreshUsage, reportContentHeight, requestUsageState } from './usageApi'

function requireElement<T extends HTMLElement>(id: string, type: new () => T): T {
  const element = document.getElementById(id)
  if (!(element instanceof type)) throw new Error(`Missing element #${id}`)
  return element
}

const panel = requireElement('panel', HTMLElement)
const limitList = requireElement('limit-list', HTMLUListElement)
const errorMessage = requireElement('error-message', HTMLParagraphElement)
const refreshButton = requireElement('refresh-button', HTMLButtonElement)
const extraSpend = requireElement('extra-spend', HTMLSpanElement)
const updatedAt = requireElement('updated-at', HTMLSpanElement)

const clockFormat = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' })
const weekdayFormat = new Intl.DateTimeFormat('fr-FR', {
  weekday: 'long',
  hour: '2-digit',
  minute: '2-digit'
})
const oneMinuteMs = 60_000
const oneDayMs = 24 * 60 * oneMinuteMs

let currentState: UsageState | null = null
let reportedHeight = 0

function describeReset(resetsAt: string | null): string {
  if (!resetsAt) return 'pas de reset prévu'
  const resetDate = new Date(resetsAt)
  const remainingMs = resetDate.getTime() - Date.now()
  if (remainingMs <= 0) return 'reset imminent'
  if (remainingMs >= oneDayMs) return `reset ${weekdayFormat.format(resetDate)}`
  const totalMinutes = Math.ceil(remainingMs / oneMinuteMs)
  const hours = Math.floor(totalMinutes / 60)
  const minutes = String(totalMinutes % 60).padStart(2, '0')
  const remaining = hours > 0 ? `${hours} h ${minutes}` : `${totalMinutes} min`
  return `reset dans ${remaining}, à ${clockFormat.format(resetDate)}`
}

function describeUpdatedAt(fetchedAt: string): string {
  const elapsedMinutes = Math.floor((Date.now() - new Date(fetchedAt).getTime()) / oneMinuteMs)
  if (elapsedMinutes < 1) return "mis à jour à l'instant"
  if (elapsedMinutes < 60) return `mis à jour il y a ${elapsedMinutes} min`
  return `mis à jour il y a ${Math.floor(elapsedMinutes / 60)} h`
}

function createElement(tag: string, className: string, text = ''): HTMLElement {
  const element = document.createElement(tag)
  element.className = className
  element.textContent = text
  return element
}

function renderDailyMarker(budget: DailyBudget): HTMLElement {
  const marker = createElement('div', 'limit-daily-limit')
  marker.style.left = `${budget.ceilingPercent}%`
  marker.title = `Limite du jour : ${Math.round(budget.ceilingPercent)} %`
  return marker
}

function describeDailyBudget(percent: number, budget: DailyBudget): string {
  const leftToday = budget.ceilingPercent - percent
  if (leftToday < 0) return `${Math.ceil(-leftToday)} % de trop aujourd'hui`
  if (leftToday < 1) return 'limite du jour atteinte'
  return `encore ${Math.floor(leftToday)} % d'ici ${clockFormat.format(new Date(budget.dayEndsAt))}`
}

function renderDailyBudget(percent: number, budget: DailyBudget): HTMLElement {
  const text = createElement('span', 'limit-budget', describeDailyBudget(percent, budget))
  text.dataset.overBudget = String(percent > budget.ceilingPercent)
  return text
}

function renderLimit(limit: UsageLimit): HTMLLIElement {
  const item = document.createElement('li')
  item.dataset.level = usageLevelFor(limit.percent)

  const heading = createElement('div', 'limit-heading')
  heading.append(
    createElement('span', 'limit-label', limit.label),
    createElement('span', 'limit-percent', `${Math.round(limit.percent)} %`)
  )

  const track = createElement('div', 'limit-track')
  const fill = createElement('div', 'limit-fill')
  fill.style.width = `${Math.min(100, Math.max(0, limit.percent))}%`
  track.append(fill)

  const footer = createElement('div', 'limit-reset')
  footer.append(createElement('span', '', describeReset(limit.resetsAt)))

  if (limit.dailyBudget && limit.percent < 100) {
    track.append(renderDailyMarker(limit.dailyBudget))
    footer.append(renderDailyBudget(limit.percent, limit.dailyBudget))
  }

  item.append(heading, track, footer)
  return item
}

function formatMoney(amount: number, currency: string): string {
  return new Intl.NumberFormat('fr-FR', { style: 'currency', currency }).format(amount)
}

function render(): void {
  if (!currentState) return
  const { snapshot, error, isRefreshing } = currentState
  const visibleError = !snapshot || error?.kind === 'auth' ? (error?.message ?? null) : null

  limitList.replaceChildren(...(snapshot?.limits.map(renderLimit) ?? []))
  errorMessage.hidden = !visibleError
  errorMessage.textContent = visibleError ?? ''
  refreshButton.disabled = isRefreshing
  refreshButton.textContent = isRefreshing ? 'Chargement...' : 'Rafraîchir'

  const spend = snapshot?.extraSpend
  extraSpend.textContent = spend ? `Extra dépensé : ${formatMoney(spend.amount, spend.currency)}` : ''
  updatedAt.textContent = snapshot ? describeUpdatedAt(snapshot.fetchedAt) : ''
  reportPanelHeight()
}

function showState(state: UsageState): void {
  currentState = state
  render()
}

function reportPanelHeight(): void {
  const height = panel.getBoundingClientRect().height
  if (height === reportedHeight) return
  reportedHeight = height
  reportContentHeight(height)
}

new ResizeObserver(reportPanelHeight).observe(panel)
onUsageState(showState)
refreshButton.addEventListener('click', refreshUsage)
setInterval(render, 30_000)
void requestUsageState().then(showState)
