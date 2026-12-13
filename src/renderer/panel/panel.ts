import { usageLevelFor, type UsageApi, type UsageLimit, type UsageState } from '../../shared/usage'

declare global {
  interface Window {
    usageApi: UsageApi
  }
}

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
const weeklyWindowMs = 7 * oneDayMs

let currentState: UsageState | null = null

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

function describeDailyBudget(limit: UsageLimit): string | null {
  if (!limit.kind.startsWith('weekly') || !limit.resetsAt || limit.percent >= 100) return null
  const remainingDays = (new Date(limit.resetsAt).getTime() - Date.now()) / oneDayMs
  if (remainingDays <= 0) return null
  const dailyBudget = (100 - limit.percent) / Math.max(1, remainingDays)
  return `max ${Math.floor(dailyBudget)} % par jour`
}

function evenPacePercent(limit: UsageLimit): number | null {
  if (!limit.kind.startsWith('weekly') || !limit.resetsAt) return null
  const remainingMs = new Date(limit.resetsAt).getTime() - Date.now()
  if (remainingMs <= 0 || remainingMs > weeklyWindowMs) return null
  return (1 - remainingMs / weeklyWindowMs) * 100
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
  const pacePercent = evenPacePercent(limit)
  if (pacePercent !== null) {
    const paceMarker = createElement('div', 'limit-pace')
    paceMarker.style.left = `${pacePercent}%`
    paceMarker.title = `Rythme régulier : ${Math.round(pacePercent)} %`
    track.append(paceMarker)
  }

  const footer = createElement('div', 'limit-reset')
  footer.append(createElement('span', '', describeReset(limit.resetsAt)))
  const dailyBudget = describeDailyBudget(limit)
  if (dailyBudget) footer.append(createElement('span', 'limit-budget', dailyBudget))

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

  window.usageApi.reportContentHeight(panel.getBoundingClientRect().height)
}

window.usageApi.onState((state) => {
  currentState = state
  render()
})
refreshButton.addEventListener('click', () => window.usageApi.refresh())
setInterval(render, 30_000)
window.usageApi.requestState()
