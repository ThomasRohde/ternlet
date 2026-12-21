import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { runInNewContext, Script } from 'node:vm'

const read = path => readFileSync(new URL('../../' + path, import.meta.url), 'utf8')
const source = read('crates/webview-host/src/win/sdk.js')

function mount() {
  const events = {}, sent = []
  const parent = { postMessage: value => sent.push(JSON.parse(value)) }
  const doc = {
    documentElement: { dataset: {}, style: {}, scrollWidth: 350 },
    createElement() { return {} },
    body: { append() {}, innerText: 'Test view' },
    head: { append() {} },
    querySelectorAll: () => []
  }
  const win = {
    document: doc, parent, structuredClone, setTimeout, clearTimeout,
    getComputedStyle: button => ({visibility:button.visibility ?? 'visible'}),
    innerWidth: 350, innerHeight: 610,
    addEventListener: (name, fn) => { events[name] = fn }
  }
  win.window = win
  runInNewContext(source, win)
  const receive = (data, origin = parent) => events.message({source: origin, data})
  const state = {id: 'my-panel', version: 3, epoch: 'page-a', preview: false, connected: true}
  assert.deepEqual(sent.shift(), {op: 'ready'})
  receive({type: 'mount', files: {html: '<h2>Test view</h2>', css:'', js:''}, state, dark: false})
  assert.deepEqual(sent.shift(), {op: 'mounted'})
  return {api: win.ternlet, state, receive, sent, events, doc}
}

test('live rows are local copies scoped to the current document', () => {
  const {api, receive, state, sent} = mount()
  let address
  const stop = api.site.onChange(fields => {
    address = fields.title
    fields.title = 'listener-local'
  })
  const push = (title, epoch) => receive({type: 'event', event: 'site', data:{title}, epoch})
  assert.equal(api.version, 1)
  assert.equal(api.site.read(), null)
  push('Market',state.epoch)
  assert.equal(address, 'Market')
  api.site.read().title = 'mutated'
  assert.equal(api.site.read().title, 'Market')
  api.context.get().epoch = 'stale'
  assert.equal(api.context.get().epoch, state.epoch)
  receive({type: 'context', state:{...state,epoch:'page-b'}})
  push('Old page',state.epoch)
  assert.equal(api.site.read(), null)
  stop()
  push('Harbour','page-b')
  assert.equal(api.site.read().title, 'Harbour')
  assert.equal(address, 'Market')
  assert.equal(sent.length,0)
})

test('SDK request responses are correlated, bounded and reject stale grants', async () => {
  const {api, receive, sent} = mount()
  const read = api.storage.get('list')
  const call = api.site.callTool('inspect',{detail:'summary'})
  assert.deepEqual(sent[0],{op:'storage.get',id:1,args:{key:'list'},epoch:'page-a'})
  assert.deepEqual(sent[1],{op:'site.call',id:2,args:{name:'inspect',args:{detail:'summary'}},epoch:'page-a'})
  receive({type:'reply',id:1,value:'other source'}, {})
  receive({type:'reply',id:2,code:'changed',error:'Page changed'})
  receive({type:'reply',id:1,value:[1,2]})
  await assert.rejects(call, {code:'changed'})
  assert.deepEqual(await read,[1,2])
  await assert.rejects(api.storage.set('big','x'.repeat(120001)),{code:'limit'})
  assert.equal(sent.length,2)
  const reads = Array.from({length:24}, () => api.browser.listTabs())
  await assert.rejects(api.browser.listTabs(),{code:'busy'})
  for (const {id} of sent.slice(2)) receive({type:'reply',id,value:[]})
  await Promise.all(reads)
})

test('article reading and opening the original use separate document-bound requests', async () => {
  const {api, receive, sent} = mount()
  const url = 'https://example.org/article'
  const result = api.site.readArticle(url)
  const open = api.site.openOriginal(url)
  assert.deepEqual(sent[0],{op:'article.read',id:1,args:{url},epoch:'page-a'})
  assert.deepEqual(sent[1],{op:'article.open',id:2,args:{url},epoch:'page-a'})
  receive({type:'reply',id:2,code:'refused',error:'Declined'})
  receive({type:'reply',id:1,value:{blocks:[{type:'p',text:'Sample text'}]}})
  await assert.rejects(open,{code:'refused'})
  assert.equal((await result).blocks[0].text,'Sample text')
})

function reader() {
  const context = mount()
  const {doc, state} = context
  const button = {
    localName:'button', id:'load', getClientRects:()=>[{}], innerText:'Load stories',
    getAttribute:()=>null, closest:selector=>selector==='button[id]' ? button : null
  }
  doc.getElementById = id => id===button.id ? button : null
  doc.querySelectorAll = () => [button]
  const start = {type:'start-read',epoch:state.epoch,read:{tool:'list_stories',button:'load',label:'Load stories'}}
  return {...context, button, start}
}

test('only a synchronous button click offers a named startup action', async () => {
  const {api,events,button,receive,sent} = reader()
  const click = {target:button, isTrusted:true, eventPhase:2}
  events.click(click)
  const one = api.site.callTool('list_stories')
  assert.deepEqual(sent[0].args, {name:'list_stories',args:{},button:{id:'load',label:'Load stories'}})
  click.eventPhase = 0
  const two = api.site.callTool('get_item',{id:'123'})
  events.click({...click,eventPhase:2,isTrusted:false})
  const three = api.site.callTool('list_stories')
  events.click({...click,eventPhase:2})
  button.form = {}
  const four = api.site.callTool('list_stories')
  assert.ok(sent.slice(1).every(p=>!p.args.button))
  for (const {id} of sent) receive({type:'reply',id,value:[]})
  await Promise.all([one,two,three,four])
})

test('auto-load repeats the reviewed read once per connected document and retains normal request checks', async () => {
  const {api,button,start,receive,state,sent} = reader()
  let pending
  button.click = () => { pending = api.site.callTool('list_stories') }
  receive(start,{})
  receive({...start,epoch:'stale'})
  assert.equal(sent.length,0)
  receive(start)
  receive(start)
  assert.deepEqual(sent,[{op:'site.call',id:1,args:{name:'list_stories',args:{}},epoch:'page-a'}])
  receive({type:'reply',id:1,value:'ok'})
  assert.equal(await pending,'ok')
  receive({type:'context',state:{...state,epoch:'next'}})
  receive({...start,epoch:'next'})
  assert.equal(sent.length,2)
  receive({type:'reply',id:2,error:'Read declined',code:'refused'})
  await assert.rejects(pending,{code:'refused'})
  receive({type:'context',state:{...state,epoch:'manual'}})
  const manual = api.site.callTool('list_stories')
  receive({...start,epoch:'manual'})
  assert.equal(sent.length,3,'no second request for an extension with its own start handler')
  receive({type:'reply',id:3,value:[]})
  await manual
})

test('drafts, disconnected views and missing or changed controls do not auto-load', async () => {
  for (const variant of ['preview','disconnected','missing','renamed','hidden','invisible','disabled','form','duplicate']) {
    const {button,doc,state,receive,start} = reader()
    let clicks = 0
    button.click = () => clicks++
    if (variant==='preview') state.preview = true
    if (variant==='disconnected') state.connected = false
    if (variant==='missing') button.id='other'
    if (variant==='renamed') button.innerText='Save changes'
    if (variant==='hidden') button.getClientRects=()=>[]
    if (variant==='invisible') button.visibility='hidden'
    if (variant==='disabled') button.disabled=true
    if (variant==='form') button.form={}
    if (variant==='duplicate') doc.querySelectorAll=()=>[button,button]
    receive(start)
    assert.equal(clicks,0,variant)
  }
  const {api,button,start,receive,sent} = reader()
  let pending
  button.click=()=>{pending=[api.site.callTool('other'),api.site.callTool('list_stories',{extra:1}),api.browser.openTabs(['https://example.org/'])]}
  receive(start)
  for (const p of pending) await assert.rejects(p,{code:'refused'})
  assert.deepEqual(sent,[])
})

test('agent assistance can prepare a prompt but cannot send one', async () => {
  const {api, sent, receive} = mount()
  assert.deepEqual(Object.keys(api.agent),['draft'])
  const draft = api.agent.draft('Explain this estimate')
  assert.deepEqual(sent[0].args, {text:'Explain this estimate'})
  assert.equal(sent[0].op, 'agent.draft')
  receive({type:'reply',id:sent[0].id,error:'Declined'})
  await assert.rejects(draft,{code:'refused'})
})

test('themes, tab invalidations and bounded diagnostic reporting', () => {
  const {api, sent, receive, events, doc} = mount()
  let theme, tabs=0
  api.theme.onChange(value => { theme = value })
  const stop = api.browser.onChange(() => tabs++)
  receive({type:'theme',dark:true})
  receive({type:'event',event:'tabs'})
  stop()
  receive({type:'event',event:'tabs'})
  assert.equal(tabs,1)
  assert.equal(theme,'dark')
  assert.equal(doc.documentElement.dataset.theme, 'dark')
  for(let i=0; i<10; i++) events.error({message:'x'.repeat(1200),lineno:i+1})
  assert.equal(sent.length,6)
  assert.ok(sent.every(m=>m.op==='error' && m.message.length<=500))
})

test('label adapter coalesces changes, suppresses repeats and ignores hidden and editable labels', () => {
  const sent=[], events = {}, timers = []
  let observe, disconnected = false
  class Label {
    constructor(text, hidden = false, editor = false) {
      this.innerText=text
      this.hidden=hidden
      this.editor=editor
    }
    getClientRects() { return this.hidden ? [] : [{}] }
    closest() { return null }
    querySelector() { return this.editor }
  }
  const elements = {title:new Label('  Listing  '),hidden:new Label('hidden',true),form:new Label('draft',false,true)}
  const location={href:'https://example.test/1'}
  const win = {
    location, HTMLElement:Label, getComputedStyle:()=>({visibility:'visible'}),
    chrome:{webview:{postMessage: packet=>sent.push(structuredClone(packet))}},
    document:{querySelector:selector=>elements[selector],documentElement:{}},
    MutationObserver:class {
      constructor(fn) {observe=fn}
      observe() {}
      disconnect() {disconnected=true}
    },
    setTimeout:fn=>timers.push(fn),clearTimeout:()=>{},
    addEventListener:(name,fn)=>{events[name]=fn}
  }
  win.window=win
  const reader=runInNewContext(read('crates/app/src/browser/extensions/fields.js'),win)
  reader({href:location.href,ticket:'abc',fields:{a:'title',b:'hidden',c:'form',d:'absent'}})
  assert.deepEqual(sent.shift(),{type:'internalRequest',op:'extension.fields',requestId:'abc',
    args:{a:'Listing',b:null,c:null,d:null}})
  observe();observe()
  assert.equal(timers.length,1)
  timers.shift()()
  assert.equal(sent.length,0)
  elements.title.innerText='New'
  observe();timers.shift()()
  assert.equal(sent.shift().args.a,'New')
  location.href='https://example.test/2'
  elements.title.innerText='Next page'
  observe();timers.shift()()
  assert.equal(sent.length,0)
  events['ternlet:stop:abc']()
  assert.ok(disconnected)
  class Anchor extends Label {
    constructor(href, hidden) {
      super('Story', hidden)
      this.href=href
      this.protocol=new URL(href).protocol
    }
    hasAttribute(name) {return name==='href'}
  }
  win.HTMLAnchorElement=Anchor
  const links=[new Anchor('https://example.org/article'),new Anchor('https://example.org/hidden',true),
    new Anchor('file:///story'),elements.title]
  win.document.querySelectorAll=selector=>selector==='a.story' ? links : []
  reader({href:location.href,ticket:'abc2',fields:{},articleLinks:'a.story'})
  assert.deepEqual(sent.shift().args,{fields:{},links:['https://example.org/article']})
  links.shift()
  observe();timers.shift()()
  assert.deepEqual(sent.shift().args,{fields:{},links:[]})
})

test('Property Advisor submits an explicit save immediately and waits for storage acknowledgement', async () => {
  const controls = {}, calls = []
  function element() {
    return {style:{}, setAttribute(){}, replaceChildren(){}, append(){}, querySelector:element}
  }
  const get = id => controls[id] ??= element()
  for (const [id,value] of Object.entries({rate:3.5,down:20,years:30})) get(id).value=value
  const document = {getElementById:get, createElement:element}
  const ternlet = {
    context:{get:()=>({connected:false}), onChange(){}},
    site:{onChange(){}},
    storage:{
      async get(){return null},
      set:(key,value)=>new Promise((resolve,reject)=>calls.push({key,value,resolve,reject}))
    }
  }
  runInNewContext(read('examples/extensions/property/panel.js'),{document,ternlet,setTimeout,clearTimeout})
  await new Promise(resolve=>setImmediate(resolve))
  const declined=get('save').onclick()
  assert.equal(calls.length,1)
  assert.equal(calls[0].value.shortlist.length,1)
  assert.equal(get('save').disabled,true)
  assert.equal(get('count').textContent,0)
  calls[0].reject(new Error('Storage unavailable'))
  await declined
  assert.equal(get('notice').textContent,'Storage unavailable')
  assert.equal(get('count').textContent,0)
  assert.equal(get('save').disabled,false)
  const saved=get('save').onclick()
  calls[1].resolve()
  await saved
  assert.equal(get('count').textContent,1)
  assert.match(get('save').textContent,/Saved/)
  get('rate').value=4.2
  get('rate').oninput()
  get('rate').onchange()
  assert.equal(calls[2].value.settings.rate,4.2)
  calls[2].resolve()
})

test('distributed panels parse as standalone scripts and the SDK documentation example is valid', () => {
  for(const name of ['property','studio','workspace','hn-reader']) {
    const path='examples/extensions/'+name
    const manifest=JSON.parse(read(path+'/manifest.json'))
    assert.ok(manifest.name && manifest.description && manifest.command)
    assert.ok(read(path+'/panel.html').length)
    assert.ok(read(path+'/panel.css').length)
    new Script(read(path+'/panel.js'))
  }
  const [,text]=read('docs/extensions/sdk.md').split('```json')
  const example=JSON.parse(text.split('```')[0])
  assert.equal(example.sdk,1)
  new Script(example.files.js)
})
