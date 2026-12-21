// The page sees only these reviewed selectors. Its response is untrusted data.
(({ href, ticket, fields, articleLinks }) => {
  if (location.href !== href) return
  const stop = 'ternlet:stop:' + ticket
  let last, timer
  const read = () => {
    timer = null
    if (location.href !== href) return
    const values = Object.create(null)
    for (const [key, selector] of Object.entries(fields)) {
      let node
      try { node = document.querySelector(selector) } catch {}
      // Only rendered page labels. Do not copy form and editor contents or
      // hidden metadata, including when a selector names their container.
      const blocked = 'input,textarea,select,script,style,[contenteditable]'
      const allowed = node instanceof HTMLElement && !node.closest(blocked) &&
        !node.querySelector('input,textarea,select,[contenteditable]') &&
        node.getClientRects().length && getComputedStyle(node).visibility === 'visible'
      values[key] = allowed ? node.innerText.trim().slice(0, 2048) : null
    }
    const links = []
    if (articleLinks) {
      try {
        let size = 0
        for (const a of document.querySelectorAll(articleLinks)) {
          if (!(a instanceof HTMLAnchorElement) || !a.hasAttribute('href') || !/^https?:$/.test(a.protocol) ||
              a.href.length > 2048 || !a.getClientRects().length || getComputedStyle(a).visibility !== 'visible') continue
          if ((size += a.href.length) > 48000 || links.length >= 100) break
          links.push(a.href)
        }
      } catch {}
    }
    const args = articleLinks ? {fields:values,links} : values
    const next = JSON.stringify(args)
    if (next === last) return
    last = next
    window.chrome.webview.postMessage({type:'internalRequest', requestId:ticket, op:'extension.fields', args})
  }
  const observer = new MutationObserver(() => {
    if (timer === null) timer = setTimeout(read, 180)
  })
  const disconnect = () => { observer.disconnect(); clearTimeout(timer) }
  addEventListener(stop, disconnect, {once:true})
  addEventListener('pagehide', disconnect, {once:true})
  const attributes = new Set(['class','id','hidden','contenteditable'])
  if (articleLinks) { attributes.add('href'); attributes.add('style') }
  for (const selector of [...Object.values(fields), articleLinks || '']) {
    for (const match of selector.matchAll(/\[\s*([\w-]+)/g)) attributes.add(match[1])
  }
  observer.observe(document.documentElement, {subtree:true, childList:true, characterData:true, attributes:true, attributeFilter:[...attributes]})
  read()
})
