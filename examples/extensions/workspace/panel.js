'use strict'
const $ = id => document.getElementById(id)
const node = (tag, cls, text) => {
  const el = document.createElement(tag)
  el.className = cls
  if (text !== undefined) el.textContent = text
  return el
}
const press = (label, fn, cls = '') => {
  const button = node('button', cls, label)
  button.onclick = fn
  return button
}
const check = (label, checked, toggle) => {
  const input = node('input', '')
  input.type = 'checkbox'
  input.checked = checked
  input.setAttribute('aria-label', label)
  input.onchange = () => toggle(input.checked)
  return input
}
const key = 'workspaces'
const example = [
  {url:'https://library.example/books/urban-design',title:'Urban design on the waterfront'},
  {url:'https://library.example/books/landmarks',title:'A guide to Copenhagen'},
  {url:'https://atlas.example/harbour',title:'Map of the harbour'}
].map((t,id) => ({...t,id,active:id===0}))
let tabs = [], spaces = [], seen = false, saving = false, request = 0
const chosen = new Map(), folded = new Set()
const sample = !ternlet.context.get().connected
const note = message => { $('note').textContent = message }
const host = tab => new URL(tab.url).host
const error = e => note(e.message || 'Check access and try again.')
const matches = () => {
  const text = $('filter').value.toLowerCase().trim()
  return tabs.filter(t => (t.title+' '+t.url).toLowerCase().includes(text))
}
function summary() {
  $('count').textContent = chosen.size+' of 12 selected'
  $('save').disabled = saving || !chosen.size || chosen.size>12 || !$('name').value.trim()
  const rows = matches()
  $('select').textContent = rows.every(t => chosen.has(t.id)) ? 'Clear selection' : 'Select all'
  $('select').disabled = !rows.length
}
function pick(rows, enabled) {
  for (const t of rows) {
    if (enabled) chosen.set(t.id,t.url)
    else chosen.delete(t.id)
  }
  render()
}
function row(t, editable) {
  const active = tabs.find(a => editable ? a.id===t.id : a.url===t.url)
  const line = node('div',active?.active ? 'line current' : 'line')
  if (editable) {
    const box = check('Include '+t.title, chosen.has(t.id), on => pick([t], on))
    box.id = 'tab-'+t.id
    line.append(box)
  }
  const link = active ? press('',async () => {
    if (sample) {
      for (const tab of tabs) tab.active = tab.id===active.id
      render()
    } else {
      try { await ternlet.browser.activateTab(active.id) } catch(e) { error(e) }
    }
  }) : node('div','link')
  link.title = t.url
  link.append(node('span','title', (t.pinned?'Pinned · ':'')+(t.title||host(t))),
              node('span','path',editable ? new URL(t.url).pathname : host(t)))
  line.append(link)
  return line
}
function render() {
  const focus = document.activeElement?.id
  const rows = matches(), groups = new Map()
  $('now').querySelector('span').textContent = tabs.length
  $('later').querySelector('span').textContent = spaces.length
  $('groups').replaceChildren()
  for (const t of rows) {
    const site = host(t)
    if (!groups.has(site)) groups.set(site,[])
    groups.get(site).push(t)
  }
  $('hits').textContent = rows.length+' tab'+(rows.length===1?'':'s')+' across '+groups.size+' site'+(groups.size===1?'':'s')
  if (!rows.length) $('groups').append(node('p','empty',tabs.length ? 'No matching tabs. Try a different filter.' : 'Open an ordinary web page to add it here.'))
  for (const [site,items] of groups) {
    const group = node('section',''), head = node('div','group')
    const count = items.filter(t => chosen.has(t.id)).length
    const box = check('Include '+site, count===items.length, on => pick(items,on))
    box.indeterminate = count>0 && count<items.length
    box.id = 'group-'+site
    const closed = folded.has(site)
    const toggle = press((closed?'▸  ':'▾  ')+site, () => {
      if (closed) folded.delete(site)
      else folded.add(site)
      render()
    })
    toggle.id = 'fold-'+site
    toggle.setAttribute('aria-expanded',!closed)
    head.append(box,toggle,node('small','',items.length))
    group.append(head)
    if (!closed) for (const t of items) group.append(row(t,true))
    $('groups').append(group)
  }
  summary()
  renderSaved()
  if (focus && !document.activeElement?.id) $(focus)?.focus({preventScroll:true})
}
async function store(next) {
  if (saving) return false
  saving = true
  summary()
  try {
    await ternlet.storage.set(key,next)
    spaces = next
    return true
  } catch(e) {
    error(e)
    return false
  } finally {
    saving = false
    summary()
  }
}
function renderSaved() {
  if ($('saved').hidden) return
  $('saved').replaceChildren()
  if (!spaces.length) $('saved').append(node('p','empty','Choose tabs under Open tabs and give your first workspace a name.'))
  for (const [index, space] of spaces.entries()) {
    const panel = node('article',''), head = node('div','group')
    head.append(node('h2','',space.name),node('small','',new Date(space.at).toLocaleDateString()))
    panel.append(head)
    for (const t of space.links) panel.append(row(t,false))
    const missing = space.links.filter(link => !tabs.some(t => t.url===link.url))
    const controls = node('div','controls')
    const remove = press('Remove',async () => {
      if (remove.textContent==='Remove') { remove.textContent='Confirm removal'; return }
      if (await store(spaces.filter(s => s!==space))) {
        note('Removed '+space.name+'.')
        render()
      }
    })
    const restore = press(missing.length ? 'Open '+missing.length+' missing' : 'All pages open',async () => {
      if (sample) { note('Connect to open regular web pages.'); return }
      restore.disabled = true
      try {
        await ternlet.browser.openTabs(missing.map(t => t.url))
        note('Opened missing pages.')
      } catch(e) { error(e) }
      restore.disabled = false
    },'primary')
    restore.id = 'restore-'+index
    restore.disabled = !missing.length
    controls.append(remove,restore)
    panel.append(controls)
    $('saved').append(panel)
  }
}
function switchView(saved) {
  $('saved').hidden = !saved
  $('active').hidden = saved
  $('now').setAttribute('aria-pressed',!saved)
  $('later').setAttribute('aria-pressed',saved)
  note('')
  render()
}
async function save() {
  const name = $('name').value.trim()
  if ($('save').disabled || !name) return
  if (spaces.length>=16) return note('Remove a workspace before saving another.')
  const unique = new Map()
  for (const {id,title,url} of tabs) if (chosen.get(id)===url) unique.set(url,{title,url})
  const links = Array.from(unique.values())
  if (!links.length) return note('The selected tabs changed. Select them again.')
  if (await store([{name,at:Date.now(),links},...spaces])) {
    $('name').value = ''
    switchView(true)
    $('later').focus()
    note(sample?'Sample workspace saved for this preview.':'Saved locally. Choose a page to revisit it.')
  }
}
async function refresh() {
  const ticket = ++request
  const context = ternlet.context.get()
  if (!sample && !context.connected) return
  try {
    const result = sample ? example : await ternlet.browser.listTabs()
    if (ticket!==request || context.epoch!==ternlet.context.get().epoch) return
    tabs = result.filter(t => t.url)
    for (const [id,url] of chosen) if (!tabs.some(t => t.id===id && t.url===url)) chosen.delete(id)
    if (!seen && tabs.length) {
      for (const t of tabs.slice(0,12)) chosen.set(t.id,t.url)
      seen = true
    }
    render()
  } catch(e) { if (ticket===request && e.code!=='changed') error(e) }
}
$('filter').oninput = render
$('select').onclick = () => pick(matches(),matches().some(t => !chosen.has(t.id)))
$('name').oninput = summary
$('name').onkeydown = e => { if (e.key==='Enter') save() }
$('save').onclick = save
$('now').onclick = () => switchView(false)
$('later').onclick = () => switchView(true)
$('sample').hidden = !sample
ternlet.browser.onChange(refresh)
ternlet.context.onChange(refresh)
ternlet.storage.get(key).then(value => {
  spaces = value || []
  render()
}).catch(error)
refresh()
