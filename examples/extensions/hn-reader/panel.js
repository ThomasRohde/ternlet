'use strict'
const $ = selector => document.querySelector(selector)
const feed = $('#feed'), page = $('article'), scrollBox = $('#scroll'), load = $('#load')
const notice = $('#notice'), query = $('#query')
const sample = [
  {id:'1', title:'A pocket atlas of the night sky', site:'orbit.example', points:243, comments:2, user:'nova', age:'2 hours ago'},
  {id:'2', title:'Ask HN: How do you keep field notes?', user:'atlas', points:91, comments:1, age:'4 hours ago'}
]
let rows = [], selected, mode, connected, revision = 0, pageNo = 1, position
let size = 19, tone = ''
const cache = new Map(), offsets = new Map()

function add(parent, tag, text, cls) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  if (cls) el.className = cls
  parent.append(el)
  return el
}
function action(label, fn) {
  add(page, 'button', label, 'link').onclick = fn
}
function appearance(save) {
  document.documentElement.dataset.tone = tone || ternlet.theme.get()
  document.documentElement.style.setProperty('--size', size + 'px')
  $('#theme').textContent = document.documentElement.dataset.tone === 'dark' ? '☀' : '☾'
  $('#smaller').disabled = size <= 15
  $('#larger').disabled = size >= 27
  if (save) ternlet.storage.set('display', {size, tone}).catch(() => {notice.textContent = 'Could not save display settings.'})
}
$('#theme').onclick = () => {
  tone = document.documentElement.dataset.tone === 'dark' ? 'light' : 'dark'
  appearance(true)
}
$('#smaller').onclick = () => { size -= 2; appearance(true) }
$('#larger').onclick = () => { size += 2; appearance(true) }
ternlet.theme.onChange(() => appearance(false))
appearance(false)
ternlet.storage.get('display').then(prefs => {
  if ([15,17,19,21,23,25,27].includes(prefs?.size)) size = prefs.size
  if (['light','dark'].includes(prefs?.tone)) tone = prefs.tone
  appearance(false)
}).catch(() => {})

async function tool(name, args) {
  let r = await ternlet.site.callTool(name, args)
  r = r?.structuredContent ?? r?.content?.[0]?.text ?? r?.result ?? r
  return typeof r === 'string' ? JSON.parse(r) : r
}
function visible() {
  const term = query.value.toLowerCase().trim()
  return rows.filter(s => [s.title, s.site, s.user].join(' ').toLowerCase().includes(term))
}
function summary(s) {
  return [s.points != null && s.points + ' pts', s.age, s.comments != null && s.comments + ' comments'].filter(Boolean).join(' · ')
}
function draw() {
  feed.replaceChildren()
  const items = visible()
  $('#count').textContent = items.length || ''
  for (const s of items) {
    const b = add(feed,'button')
    b.setAttribute('aria-pressed', String(s === selected))
    add(b, 'small', String(s.rank || rows.indexOf(s)+1).padStart(2,'0'), 'number')
    add(b,'span',s.site || 'Hacker News','domain')
    add(b,'strong',s.title)
    add(b,'small',summary(s))
    b.onclick = () => show(s)
  }
  if (!items.length) add(feed,'div',rows.length ? 'No matching stories.' : 'No stories here. Try a Hacker News listing.', 'hint')
}
query.oninput = draw

function reset(context) {
  revision++
  connected = context.connected
  selected = position = null
  rows = []
  offsets.clear()
  cache.clear()
  document.body.classList.remove('reading','focused')
  $('#focus').textContent = 'Focus'
  $('#actions').hidden = true
  query.value = notice.textContent = $('#count').textContent = ''
  page.replaceChildren()
  feed.replaceChildren()
  load.disabled = !connected && !context.preview
  add(page,'div',connected ? 'HACKER NEWS' : 'SAMPLE READER', 'domain')
  add(page,'h1','Choose a story to start reading.')
  add(page,'p','Read the article, then switch to the discussion without losing your place.')
  add(page,'small','J / K   Next or previous story     ·     S   Story     ·     D   Discussion     ·     F   Focus')
  if (!connected && context.preview) {
    rows = sample
    draw()
    show(rows[0])
  } else {
    add(feed,'div',connected ? 'Choose Load stories to read this listing. Selecting an article contacts its publisher.' : 'Return to the Hacker News listing to reconnect.', 'hint')
  }
}
load.onclick = async () => {
  const ticket = ++revision
  try {
    const pending = connected ? tool('list_stories', {}) : {stories:sample}
    load.disabled = true
    notice.textContent = 'Loading stories…'
    const result = await pending
    if (ticket !== revision) return
    if (!Array.isArray(result?.stories)) throw Error('Could not read the listing.')
    reset(ternlet.context.get())
    rows = result.stories.filter(s => s?.id && s.title)
    draw()
    feed.scrollTop = 0
  } catch (e) {
    if (ticket !== revision) return
    load.disabled = false
    notice.textContent = e.message
    feed.replaceChildren()
    add(feed,'div',e.message,'hint')
  }
}

async function read(s, view, n) {
  if (!connected) {
    if (view === 'discussion') return {comments:[
      {user:'zenith',text:'Will the chart work in the southern hemisphere?'},
      {user:'nova',depth:1,text:'Yes, choose your latitude before printing.'}
    ].slice(0,s.comments)}
    return {blocks:[{type:'p',text:s===sample[0] ? 'The first thing I packed was a red pencil. At night, a paper chart and a dim lamp were all I needed to find my way across the sky.' : 'I’ve filled six small notebooks. How do you find things later?'}]}
  }
  const id = String(s.id)
  if (view === 'discussion') return tool('get_item',{id, page:n, max_comments:100, max_chars:3000})
  if (!s.url || /^https:\/\/news\.ycombinator\.com\/item\?/.test(s.url)) {
    const data = await tool('get_item',{id,max_comments:0})
    return {blocks:String(data.item?.text || '').split(/\n\n+/).filter(Boolean).map(text => ({type:'p',text}))}
  }
  return ternlet.site.readArticle(s.url)
}
function story(s, data, meta) {
  if (!data.blocks?.length) add(page,'p','This submission has no story text.')
  const words = (data.blocks || []).reduce((n,b) => n + b.text.split(/\s+/).length,0)
  if (words) meta.textContent += '  ·  ' + Math.ceil(words/225) + ' min read'
  const normalize = value => value.replace(/[’‘]/g,"'").replace(/[“”]/g,'"').trim().toLowerCase()
  if (data.articleTitle && normalize(data.articleTitle) !== normalize(s.title)) {
    add(page,'small','Original title · ' + data.articleTitle)
  }
  let list
  for (const b of data.blocks || []) {
    if (b.type === 'li') {
      list ||= add(page,'ul')
      add(list,'li',b.text)
    } else {
      list = null
      add(page,({h:'h2',pre:'pre',quote:'blockquote'})[b.type] || 'p',b.text)
    }
  }
  if (data.truncated) add(page,'p','Text shortened. Open the original to finish reading.')
  action('Read the discussion →', () => show(s,'discussion'))
}
function discussion(s, data, n) {
  if (!Array.isArray(data.comments)) throw Error('No discussion returned.')
  add(page,'small',!data.comments.length ? 'No comments yet.' :
    'Page ' + n + ' · ' + data.comments.length + ' comments' + (data.commentRowsOnPage > data.comments.length ? ' · Partial thread' : ''))
  for (const c of data.comments) {
    const block = add(page,'div',null,'thread')
    block.style.marginLeft = Math.min(5,Math.max(0,Number(c.depth)||0))*4 + '%'
    add(block,'small',[c.user || 'Anonymous',c.age].filter(Boolean).join(' · '))
    add(block,'p',c.text)
  }
  if (n>1) action('← Previous page', () => show(s,'discussion',n-1))
  if (data.hasMorePages && n<50) action('Next page →', () => show(s,'discussion',n+1))
}
function progress() {
  const max = scrollBox.scrollHeight - scrollBox.clientHeight
  $('progress').value = max > 0 ? scrollBox.scrollTop / max : 0
}
scrollBox.onscroll = progress
new ResizeObserver(progress).observe(page)
async function show(s, view='story', n=1) {
  if (!s || load.disabled) return
  const ticket = ++revision
  if (position) offsets.set(position, scrollBox.scrollTop)
  selected = s
  mode = view
  pageNo = n
  const key = [s.id,view,n].join('/')
  position = null
  document.body.classList.add('reading')
  draw()
  feed.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest'})
  $('#actions').hidden = false
  $('#story').setAttribute('aria-pressed',String(view === 'story'))
  $('#discussion').setAttribute('aria-pressed',String(view === 'discussion'))
  $('#discussion').textContent = 'Discussion' + (s.comments != null ? ' · ' + s.comments : '')
  $('#original').hidden = !connected || !s.url
  $('#original').title = s.url || ''
  page.replaceChildren()
  scrollBox.scrollTop = 0
  notice.textContent = ''
  add(page,'div',s.site || 'Hacker News','domain')
  add(page,'h1',s.title)
  const meta = add(page,'div',[s.user && 'Posted by ' + s.user, summary(s)].filter(Boolean).join(' · '),'meta')
  const status = add(page,'p',view === 'story' ? 'Loading article…' : 'Loading discussion…')
  try {
    const data = cache.get(key) || await read(s,view,n)
    if (ticket !== revision) return
    status.remove()
    if (view === 'story') story(s,data,meta)
    else discussion(s,data,n)
    cache.set(key,data)
    if (cache.size > 40) cache.delete(cache.keys().next().value)
    position = key
    scrollBox.scrollTop = offsets.get(key) || 0
  } catch (e) {
    if (ticket !== revision) return
    status.textContent = e.message || 'This story could not be loaded.'
    if (!status.isConnected) page.append(status)
    if (e.message?.includes('no longer on the current listing')) {
      $('#original').hidden = true
      add(page,'small','Choose Load stories to refresh this listing.')
    }
    action('Try again', () => show(s,view,n))
    if (view === 'story') action('Read the discussion →', () => show(s,'discussion'))
  }
}
$('#original').onclick = async () => {
  const ticket = revision
  try { await ternlet.site.openOriginal(selected.url) }
  catch (e) { if (revision === ticket) notice.textContent = e.message }
}
$('#story').onclick = () => show(selected)
$('#discussion').onclick = () => show(selected,'discussion',mode === 'discussion' ? pageNo : 1)
$('#focus').onclick = () => {
  $('#focus').textContent = document.body.classList.toggle('focused') ? 'Exit focus' : 'Focus'
}
$('#back').onclick = () => {
  document.body.classList.remove('reading','focused')
  $('#focus').textContent = 'Focus'
  feed.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest'})
}
document.addEventListener('keydown',e => {
  if (e.target === query || e.ctrlKey || e.metaKey || e.altKey || !rows.length || e.repeat) return
  const items = visible(), i = items.indexOf(selected)
  switch (e.key.toLowerCase()) {
    case 'j': show(items[i+1]); break
    case 'k': show(items[i-1]); break
    case 's': show(selected); break
    case 'd': show(selected,'discussion'); break
    case 'f': if (selected && innerWidth>780) $('#focus').click(); break
    case 'escape': $('#back').click(); break
    case '/': e.preventDefault(); query.focus(); break
  }
})
ternlet.context.onChange(reset)
reset(ternlet.context.get())
