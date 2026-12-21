'use strict'
// A local finish sample. No website calls on pointer movement or slider input.
const $ = id => document.getElementById(id)
const finishes = [
  ['Copper','#ce7850',0.93,0.27],
  ['Satin steel','#c2cede',0.94,0.34],
  ['Midnight alloy','#394769',0.86,0.28],
  ['Champagne','#e6c487',0.88,0.23]
]
const example = {
  name:'Atlas · Planetary drive',revision:5,selectionRevision:2,sampleTime:1.75,
  selected:{total:1},items:[{id:'bearing',name:'Bearing bed',kind:'solid',motionCount:0,localSize:[148,148,5]}],
  timeline:{duration:12,time:1.75,speed:1,playing:false}
}
let current = null, choice = 0, pending = false, generation = 0
const sample = !ternlet.context.get().connected
const pause = ms => new Promise(resolve => setTimeout(resolve,ms))
function message(text,alert = false) {
  $('message').textContent = text
  $('message').dataset.alert = alert
}
function showRoughness() { $('rough-value').textContent = Number($('rough').value).toFixed(2) }
function finish(i) {
  choice = i
  const [name,color,,roughness] = finishes[i]
  $('finish-name').textContent = name
  $('metal').setAttribute('fill',color)
  $('rough').value = roughness
  showRoughness()
  Array.from($('palette').children).forEach((el,j) => el.setAttribute('aria-pressed',j===i))
}
function targets(scene) {
  if (!scene || !scene.items.length || scene.items.length!==scene.selected.total) return []
  return scene.items.map(item => item.id)
}
function enabled() {
  const hasSelection = targets(current).length>0
  $('apply').disabled = pending || !hasSelection || current.items.some(item => item.kind==='group')
  $('frame').disabled = pending || !hasSelection
  for (const id of ['fit','play','pause','speed','reset','explode']) $(id).disabled = pending || !current
  $('refresh').disabled = pending
}
function display(scene) {
  current = scene
  $('connected').textContent = sample ? 'Example  /  offline' : 'Kinetic Studio'
  $('project').textContent = scene.name
  const part = scene.items.at(-1), count = scene.selected.total
  $('stamp').textContent = 'REV '+scene.revision+'  /  SEL '+scene.selectionRevision
  $('part').textContent = count>1 ? count+' objects' : part?.name || 'Choose a part'
  const size = part?.localSize
  $('spec').textContent = count===1 ? (Array.isArray(size) ? size.map(n=>Number(n.toFixed(1))).join(' × ')+' mm' : part.kind) :
    count>1 ? scene.items.map(t=>t.name).slice(0,3).join(' · ') : 'Use the Studio scene tree'
  const timeline = scene.timeline
  $('time').textContent = Number(scene.sampleTime ?? timeline.time).toFixed(1)+' / '+timeline.duration+' s'
  $('speed').value = Array.from($('speed').options).find(o => Number(o.value)===timeline.speed)?.value ?? '1'
  $('camera-state').textContent = count ? count+' selected' : 'Assembly'
  enabled()
}
async function call(tool,args,token) {
  const value = await ternlet.site.callTool(tool,args)
  if (token!==generation) throw new Error('View changed. Sync again.')
  let result = value?.structuredContent ?? value?.content?.[0]?.text ?? value
  if (typeof result === 'string') result = JSON.parse(result)
  if (result?.code==='selection_changed' || result?.code==='stale') throw new Error('The model or selection changed. Sync again before applying a finish.')
  if (!result?.ok) throw new Error(result?.message || 'Studio could not perform this action. Sync again.')
  return result
}
async function sync() {
  if (sample) {
    display(example)
    message('Sample only. Review access to inspect the live model.')
    return
  }
  if (!ternlet.context.get().connected) return
  const ticket = ++generation
  current = null
  pending = true
  enabled()
  message('Reading the model and selection…')
  try {
    const summary = await call('scene_inspect',{detail:'summary',limit:1},ticket)
    await pause(100)
    if (ticket!==generation) return
    const detail = await call('scene_inspect',{detail:'selection'},ticket)
    if (!detail.projectId || !Number.isInteger(detail.revision) || !Number.isInteger(detail.selectionRevision) ||
        detail.projectId!==summary.projectId || detail.revision!==summary.revision || detail.selectionRevision!==summary.selectionRevision) {
      throw new Error('The model or selection changed. Sync again.')
    }
    display({...detail,name:summary.name,timeline:summary.timeline})
    if (detail.selected.total>16) message('Choose at most 16 parts in Studio and sync.',true)
    else if (detail.items.some(item => item.kind==='group')) message('Select individual solids to apply a finish.')
    else message(detail.items.length ? 'Selection synced. Sync again after selecting other parts.' : 'Select a solid in Studio and choose Sync.')
  } catch(e) {
    if (ticket===generation) {
      $('part').textContent='Selection unavailable'
      $('spec').textContent=''
      message(e.message,true)
    }
  } finally {
    if (ticket===generation) { pending = false; enabled() }
  }
}
async function write(tool,args,success) {
  const scene = current, ticket = generation
  if (!scene || pending) return
  if (sample) { message('Preview only. Review access to change the model.'); return }
  pending = true
  enabled()
  message('Review the requested change in Ternlet.')
  try {
    const result = await call(tool,{projectId:scene.projectId,revision:scene.revision,...args},ticket)
    if (result.projectId!==scene.projectId) throw new Error('The project changed. Sync again.')
    if (tool==='material_apply') {
      if (result.selectionRevision!==scene.selectionRevision) throw new Error('Selection changed. Sync before making another edit.')
      scene.revision = result.revision
    }
    if (result.timeline) {
      scene.timeline = result.timeline
      scene.sampleTime = result.timeline.time
    }
    display(scene)
    message(success)
  } catch(e) {
    if (ticket===generation) {
      message(e.message,true)
      if (!/declined|refused|busy/i.test(e.message)) current = null
      else display(scene)
    }
  } finally {
    if (ticket===generation) { pending = false; enabled() }
  }
}
finishes.forEach(([name,color],i) => {
  const el = document.createElement('button')
  el.title = name
  el.setAttribute('aria-label',name)
  el.style.setProperty('--chip',color)
  el.onclick = () => finish(i)
  $('palette').append(el)
})
$('refresh').onclick = sync
$('rough').oninput = showRoughness
$('apply').onclick = () => {
  const [name,color,metalness] = finishes[choice]
  write('material_apply',{
    ids:targets(current),selectionRevision:current.selectionRevision,label:'Studio Finishes · '+name,
    patch:{color,metalness,roughness:Number($('rough').value)}
  },name+' applied to the inspected selection.')
}
$('frame').onclick = () => write('camera_control',{action:'frame',ids:targets(current)},'Framed the inspected parts.')
$('fit').onclick = () => write('camera_control',{action:'frame'},'Framed the assembly.')
const motion = (args,success) => write('timeline_control',args,success)
$('play').onclick = () => motion({playing:true},'Playing in Studio.')
$('pause').onclick = () => motion({playing:false},'Paused in Studio.')
$('speed').onchange = () => motion({speed:Number($('speed').value)},'Updated playback speed.')
$('explode').onclick = () => motion({explode:0.65},'Previewing separated parts.')
$('reset').onclick = () => motion({time:0,playing:false,explode:null,speed:1},'Restored normal playback at the start.')
ternlet.context.onChange(ctx => {
  ++generation
  current = null
  pending = false
  enabled()
  if (ctx.connected) sync()
})
finish(0)
enabled()
sync()
