// Resolve the plate before loading CSS. Without JS the media query takes over.
const root = document.documentElement
const system = matchMedia('(prefers-color-scheme: dark)')
const key = 'yhteys-theme'
let theme
try { theme = localStorage.getItem(key) } catch {}

function paint() {
  const night = theme === 'night' || (theme !== 'day' && system.matches)
  root.dataset.mode = night ? 'night' : 'day'
  const button = document.querySelector('#theme')
  if (button) {
    button.hidden = false
    button.setAttribute('aria-label', night ? 'Use day theme' : 'Use night theme')
  }
}

paint()
system.addEventListener('change', paint)
addEventListener('pageshow', paint)
addEventListener('storage', event => {
  if (event.key === key) {
    theme = event.newValue
    paint()
  }
})

addEventListener('DOMContentLoaded', () => {
  paint()
  document.querySelector('#theme').onclick = () => {
    theme = root.dataset.mode === 'night' ? 'day' : 'night'
    paint()
    try { localStorage.setItem(key, theme) } catch {}
  }
  for (const block of document.querySelectorAll('pre')) {
    const bar = document.createElement('div')
    const status = document.createElement('span')
    const copy = document.createElement('button')
    bar.className = 'toolbar'
    status.setAttribute('role', 'status')
    copy.textContent = 'Copy code'
    copy.onclick = async () => {
      try {
        await navigator.clipboard.writeText(block.textContent)
        status.textContent = 'Copied'
      } catch {
        status.textContent = 'Select and copy manually'
      }
    }
    bar.append(status, copy)
    block.before(bar)
  }
})
