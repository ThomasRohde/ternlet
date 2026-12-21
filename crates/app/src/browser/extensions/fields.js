// The page sees only these reviewed selectors. Its response is untrusted data.
(({ href, ticket, fields }) => {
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
    const next = JSON.stringify(values)
    if (next === last) return
    last = next
    window.chrome.webview.postMessage({type:'internalRequest', requestId:ticket, op:'extension.fields', args:values})
  }
  const observer = new MutationObserver(() => {
    if (timer === null) timer = setTimeout(read, 180)
  })
  const disconnect = () => { observer.disconnect(); clearTimeout(timer) }
  addEventListener(stop, disconnect, {once:true})
  addEventListener('pagehide', disconnect, {once:true})
  const attributes = new Set(['class','id','hidden','contenteditable'])
  for (const selector of Object.values(fields)) {
    for (const match of selector.matchAll(/\[\s*([\w-]+)/g)) attributes.add(match[1])
  }
  observer.observe(document.documentElement, {subtree:true, childList:true, characterData:true, attributes:true, attributeFilter:[...attributes]})
  read()
})
