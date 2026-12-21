// v1. The native host independently checks every operation. This script
// helps authors and is deliberately never relied on for authorization.
(() => {
  'use strict'
  for (const k of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'WebTransport', 'openDatabase']) {
    try { Object.defineProperty(window, k, {value: undefined, configurable: false}) } catch {}
  }
  const emit = msg => parent.postMessage(JSON.stringify(msg), '*')
  const error = (code, message) => Object.assign(new Error(message), {code})
  const pending = new Map(), listeners = new Map()
  const diagnostics = []
  let serial = 0, context, mounted = false, fields = null
  let click, starting, readEpoch
  function buttonInfo(button) {
    if (!button || button.localName !== 'button' || !button.id || button.form ||
        button.disabled || !button.getClientRects().length || getComputedStyle(button).visibility !== 'visible') return
    const label = (button.getAttribute('aria-label') || button.innerText || '').trim()
    if (label && label.length <= 80 && button.id.length <= 100) return {id:button.id, label}
  }
  // A hint for native review, never a permission. This supports existing
  // readers whose explicit load button already calls the SDK synchronously.
  function callTool(name, args = {}) {
    const packet = {name,args}
    if (click?.eventPhase && click.isTrusted && !starting && !context.preview &&
        args && typeof args === 'object' && !Object.keys(args).length) {
      const info = buttonInfo(click.target.closest?.('button[id]'))
      if (info) packet.button = info
    }
    readEpoch = context.epoch
    return request('site.call', packet)
  }
  function startRead({epoch,read}) {
    if (!mounted || !context.connected || context.preview || epoch !== context.epoch ||
        readEpoch === epoch || !read) return
    readEpoch = epoch
    const button = document.getElementById(read.button)
    if (buttonInfo(button)?.label !== read.label ||
        [...document.querySelectorAll('[id]')].filter(el=>el.id===read.button).length !== 1) return
    // Only the extension's own reviewed control, never a website element.
    starting = read.tool
    try { button.click() } finally { starting = undefined }
  }
  function report(value) {
    const message = String(value?.message ?? value).slice(0, 500)
    diagnostics.push(message)
    if (diagnostics.length <= 6) emit({op:'error', message})
    else diagnostics.length = 7
  }
  addEventListener('error', e => report((e.message || 'Resource unavailable') + ' (line ' + e.lineno + ')'))
  addEventListener('unhandledrejection', e => report(e.reason))
  addEventListener('click', e => {
    click = e.isTrusted ? e : undefined
    if (e.target.closest?.('input[type=file], a[href], area[href]')) e.preventDefault()
  }, true)
  addEventListener('submit', e => e.preventDefault(), true)

  function request(op, args = {}) {
    return new Promise((resolve,reject) => {
      if (starting && (op !== 'site.call' || args.name !== starting || JSON.stringify(args.args) !== '{}')) {
        throw error('refused','Auto-load requires the same read without arguments.')
      }
      if (pending.size >= 24) throw error('busy', 'Too many requests')
      const id = ++serial
      const packet = JSON.stringify({op,id,args,epoch:context.epoch})
      if(packet.length > 120000) throw error('limit', 'Request too large')
      const timer = setTimeout(() => {
        pending.delete(id)
        reject(error('expired','Request expired. Check the result before retrying an action.'))
      }, 45000)
      pending.set(id, response => {
        clearTimeout(timer)
        pending.delete(id)
        if(response.error) reject(error(response.code || 'refused',response.error))
        else resolve(response.value)
      })
      parent.postMessage(packet,'*')
    })
  }
  function on(event, fn) {
    if(typeof fn !== 'function') throw error('input','Expected callback')
    if(!listeners.has(event)) listeners.set(event,new Set())
    const set = listeners.get(event)
    set.add(fn)
    return () => set.delete(fn)
  }
  function notify(event, data) {
    for(const fn of [...(listeners.get(event)||[])]) {
      try { fn(structuredClone(data)) } catch(e) { report(e) }
    }
  }
  let dark = false
  const theme = () => dark ? 'dark' : 'light'
  function applyTheme(value) {
    dark = value
    document.documentElement.style.colorScheme = theme()
    document.documentElement.dataset.theme = theme()
    notify('theme',theme())
  }
  const api = Object.freeze({
    version: 1,
    context: {get: () => structuredClone(context), onChange: fn => on('context',fn)},
    theme: {get: theme, onChange: fn => on('theme',fn)},
    storage: {
      get: key => request('storage.get',{key}),
      set: (key,value) => request('storage.set',{key,value}),
      remove: key => request('storage.remove',{key})
    },
    site: {
      // The host pushes approved text. Rereading it in an input handler is
      // synchronous and never pings the website or the native event loop.
      read: () => structuredClone(fields),
      onChange: fn => on('site',fn),
      listTools: () => request('site.list'),
      readArticle: url => request('article.read',{url}),
      openOriginal: url => request('article.open',{url}),
      callTool
    },
    browser: {
      listTabs: () => request('tabs.list'),
      activateTab: id => request('tabs.activate',{id}),
      openTabs: urls => request('tabs.open',{urls}),
      onChange: fn => on('tabs',fn)
    },
    agent: {draft: text => request('agent.draft',{text})}
  })
  Object.defineProperty(window,'ternlet',{value:api})
  function mount({files, state}) {
    if(mounted) return
    mounted = true
    context = state
    document.documentElement.lang = 'en'
    const style = document.createElement('style')
    style.textContent = ':root{color-scheme:light dark;font:14px/1.45 "Segoe UI",sans-serif}body{margin:0;overflow-wrap:anywhere}*,*::before,*::after{box-sizing:border-box}button,input,select,textarea{font:inherit}button{cursor:pointer}:focus-visible{outline:2px solid Highlight;outline-offset:2px}' + files.css
    document.head.append(style)
    document.body.innerHTML = files.html
    const script = document.createElement('script')
    script.textContent = files.js + '\n//# sourceURL=extension.js'
    document.body.append(script)
    emit({op:'mounted'})
  }
  async function inspect({ticket,step={}}) {
    try {
      if(step.action === 'fields' && step.fields) {
        fields = step.fields
        notify('site',fields)
      }
      if(step.selector) {
        const node = document.querySelector(step.selector)
        if(!node) throw error('selector','Element not found')
        if(step.action === 'click') node.click()
        if(step.action === 'input') {
          node.value = String(step.value ?? '')
          for(const name of ['input','change']) node.dispatchEvent(new Event(name,{bubbles:true}))
        }
      }
      await new Promise(resolve => setTimeout(resolve,100))
      const elements = [...document.querySelectorAll('button,input,select,textarea,[role=button],a')].slice(0,50)
      const controls = elements.map(el => ({
        tag:el.localName,id:el.id.slice(0,64),label:(el.getAttribute('aria-label')||el.innerText||el.placeholder||'').slice(0,90),
        visible:!!el.getClientRects().length,disabled:!!el.disabled
      }))
      emit({op:'inspection',ticket,result:{text:document.body.innerText.slice(0,4000),width:innerWidth,height:innerHeight,
        overflow:document.documentElement.scrollWidth>innerWidth+1,controls,diagnostics}})
    } catch (e) { emit({op:'inspection',ticket,result:{error:e.message}}) }
  }
  addEventListener('message', e => {
    if(e.source!==parent) return
    const msg = e.data
    if(msg.type==='mount' || msg.type==='theme') applyTheme(msg.dark)
    if(msg.type==='mount') mount(msg)
    if(msg.type==='start-read') startRead(msg)
    if(msg.type==='reply') pending.get(msg.id)?.(msg)
    if(msg.type==='inspect' && context?.preview && !context.connected) inspect(msg)
    if(msg.type==='context') {
      fields=null
      context=msg.state
      notify('context',context)
    }
    if(msg.type==='event' && msg.event==='site' && msg.epoch===context.epoch) fields=msg.data
    else if(msg.type==='event' && msg.event==='site') return
    if(msg.type==='event') notify(msg.event,msg.data)
  })
  emit({op:'ready'})
})()
