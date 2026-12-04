import fixture from '../report.json'
import offlineTemplate from '../exitcheck.html?raw'
import caseText from '../pair.toml?raw'

export const report = fixture
export const asset = fixture.case.asset
export type Order = 'ab' | 'ba'
export type Run = (typeof fixture.runs)[number]
export const format = (amount: number) => amount.toLocaleString('en-US')
export const runFor = (order: Order) => report.runs[order === 'ba' ? 1 : 0]
export const coverage = (amount: number) =>
  report.position === 0 ? '—' : (amount * 100 / report.position).toLocaleString('en-US', { maximumFractionDigits: 2 }) + '%'
export const orderName = (run: Run) => run.order.map(i => report.case.vaults[i].name).join(' → ')
export const orderQuery = (order: Order) => order === 'ba' ? '?order=ba' : ''
export const best = Math.max(...fixture.runs.map(run => run.total))
export const worst = Math.min(...fixture.runs.map(run => run.total))
export { caseText }

export function downloadText(filename: string, text: string, mime: string) {
  const url = URL.createObjectURL(new Blob([text], { type: mime }))
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  document.body.append(link)
  link.click()
  link.remove()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function downloadReport(order: Order, template = offlineTemplate) {
  const page = new DOMParser().parseFromString(template, 'text/html')
  const selected = order === 'ab' ? 'o0' : 'o1'
  for (const radio of page.querySelectorAll('input[name="order"]')) {
    radio.toggleAttribute('checked', radio.id === selected)
  }
  downloadText('exitcheck.html', '<!doctype html>\n' + page.documentElement.outerHTML, 'text/html;charset=utf-8')
}
