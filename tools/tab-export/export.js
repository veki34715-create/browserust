'use strict'
const api = globalThis.browser ?? globalThis.chrome
const summary = document.querySelector('#summary')
const save = document.querySelector('button')
async function prepare() {
  const tabs = []
  for (const t of await api.tabs.query({})) {
    if (t.incognito !== false || !t.url || t.url.length > 8192) continue
    let u
    try { u = new URL(t.url) } catch { continue }
    if (!u || !['https:', 'http:'].includes(u.protocol) || u.username || u.password) continue
    tabs.push({url: u.href, title: (t.title || '').slice(0,120)})
  }
  summary.textContent = tabs.length + ' regular web tabs. Private and internal pages are excluded.'
  save.disabled = !tabs.length
  save.onclick = () => {
    const link = document.createElement('a')
    link.download = 'Browserust-tabs.json'
    link.href = URL.createObjectURL(new Blob([JSON.stringify({tabs})], {type:'application/json'}))
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 5000)
  }
}
prepare().catch(() => { summary.textContent = 'Could not list tabs. Check the browser permission for this helper.' })
