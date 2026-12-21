const $=id=>document.getElementById(id)
const format=n=>Math.round(n).toLocaleString('da-DK')
const amount=n=>format(n)+' kr.'
const number=s=>Number(String(s||'').replace(/[^0-9]/g,''))
const sample={address:'Sample apartment',price:'4.295.000 kr.',area:'105 m²',dues:'3.250 kr.'}
let property=null, shortlist=[], timer, hydrated=false, saving=false
const controls=['down','rate','years']
const settings=()=>Object.fromEntries(controls.map(id=>[id,Number($(id).value)]))
function estimate(p) {
  const {down,rate,years}=settings()
  const principal=p.price*(1-down/100)
  const r=rate/1200, months=years*12
  const loan=r ? principal*r/(1-Math.pow(1+r,-months)) : principal/months
  return {loan,total:loan+p.dues,cash:p.price*down/100}
}
const statusText=text=>{$('notice').textContent=text}
function writeState(homes=shortlist){
  clearTimeout(timer)
  timer=undefined
  return ternlet.storage.set('advisor',{shortlist:homes,settings:settings()})
}
function persist(){
  if(!hydrated || saving) return
  writeState().catch(e=>statusText(e.message))
}
function update(){
  const p=property
  $('address').textContent=p?.address||'Listing unavailable'
  $('facts').textContent=p?amount(p.price)+'  ·  '+p.area+' m²':'Open a home or check the page connection.'
  const saved=p && shortlist.some(row=>row.address===p.address)
  $('save').disabled=!p || !hydrated || saving
  $('save').textContent=saved?'✓ Saved':'+ Save'
  $('save').setAttribute('aria-pressed',String(!!saved))
  $('count').textContent=shortlist.length
  const {down,rate}=settings()
  const values=p && estimate(p)
  $('cash').textContent=down+'%'+(p?'  /  '+amount(values.cash):'')
  $('percent').textContent=rate.toFixed(1)+'%'
  $('monthly').textContent=p?format(values.total):'—'
  $('loan').textContent=p?amount(values.loan):'—'
  $('dues').textContent=p?amount(p.dues):'—'
  $('slice').style.strokeDasharray=(p?100*values.loan/values.total:0)+' 100'
}
function receive(fields){
  const price=number(fields?.price), area=number(fields?.area), dues=number(fields?.dues)
  property=fields?.address && fields.dues && price>0 && area>0 ? {address:fields.address.slice(0,100),price,area,dues}:null
  update()
}
function savedHomes(){
  const list=$('rows')
  list.replaceChildren()
  $('ask').hidden=!shortlist.length
  if(!shortlist.length)list.textContent='Save a listing to start comparing costs.'
  const ordered=shortlist.map(p=>({...p,...estimate(p)})).sort((a,b)=>a.total-b.total)
  for(const p of ordered){
    const row=document.createElement('div')
    row.className='entry'
    row.innerHTML='<div class="between"><b></b><strong></strong></div><div class="meter"><div></div></div><div class="between"><small></small><button>Remove</button></div>'
    row.querySelector('b').textContent=p.address
    row.querySelector('strong').textContent=amount(p.total)+'/mo'
    row.querySelector('.meter div').style.width=100*p.total/ordered.at(-1).total+'%'
    row.querySelector('small').textContent=amount(p.price)+'  ·  '+p.area+' m²'
    row.querySelector('button').onclick=()=>toggle(p)
    list.append(row)
  }
}
async function toggle(p){
  if(!hydrated || saving || !p)return
  const next=shortlist.slice()
  const index=next.findIndex(x=>x.address===p.address)
  if(index>=0)next.splice(index,1)
  else if(next.length<60)next.push({...p})
  else return statusText('Remove a home before saving another.')
  saving=true
  update()
  const before=JSON.stringify(settings())
  try{
    await writeState(next)
    shortlist=next
    statusText('')
  }catch(e){statusText(e.message)}
  finally{
    saving=false
    update()
    savedHomes()
    if(before!==JSON.stringify(settings()))persist()
  }
}
function showSaved(open){
  $('home').hidden=open;$('saved').hidden=!open
  $('compare').setAttribute('aria-pressed',String(open))
  $('estimate').setAttribute('aria-pressed',String(!open))
  if(open)savedHomes()
}
$('estimate').onclick=()=>showSaved(false)
$('compare').onclick=()=>showSaved(true)
$('save').onclick=()=>toggle(property)
$('ask').onclick=()=>ternlet.agent.draft('Explain how these illustrative costs compare. '+JSON.stringify(shortlist.map(p=>({home:p.address,monthly:Math.round(estimate(p).total)})))).catch(e=>statusText(e.message))
controls.forEach(id=>{
  $(id).oninput=()=>{
    update()
    clearTimeout(timer)
    timer=setTimeout(persist,110)
  }
  $(id).onchange=()=>{if(timer!==undefined)persist()}
})
ternlet.site.onChange(receive)
function refresh(ctx){
  receive(ctx.connected?ternlet.site.read():sample)
}
ternlet.context.onChange(refresh)
refresh(ternlet.context.get())
ternlet.storage.get('advisor').then(state=>{
  if(Array.isArray(state?.shortlist))shortlist=state.shortlist
  for(const key of controls)if(Number.isFinite(state?.settings?.[key]))$(key).value=state.settings[key]
  hydrated=true;update();savedHomes()
}).catch(e=>statusText(e.message))
