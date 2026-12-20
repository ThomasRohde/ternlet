import {test,expect} from "@playwright/test";
import {install,open,call,edit,read,block,text,click} from "./contract.mjs";

const ink = "light-dark(#143048, #aabbcc)";
const image = fill => "data:image/svg+xml,"+encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80"><rect width="100" height="80" fill="'+fill+'"/></svg>');
const light = {background:"#f5f8fa",surface:"#ffffff",text:"#142e47",accent:"#006e6a"};
const dark = {background:"#101820",surface:"#243850",text:"#edf5ff",accent:"#66ddcc"};
const theme = value=>({action:"theme",value});
const ops = [
  theme({mode:"auto",light,dark}),
  {...text("copy","Observatory"),style:{color:ink,background:"light-dark(#ffffff, #223344)"}},
  {action:"add",type:"image",id:"sky",props:{src:image("orange"),darkSrc:image("indigo")}},
  {action:"add",type:"chart",id:"chart",props:{kind:"bar",labels:["A","B"],colors:{A:ink},series:[{values:[1,2],color:"light-dark(#334455, #778899)"}]}},
];
const field = (page,name)=>page.getByLabel(name,{exact:true});
const inspect = page=>call(page,"inspect",{include:["props"]});

test.beforeEach(async({page,context})=>{
  await install(context);
  await page.emulateMedia({colorScheme:"light"});
  await open(page);
});

test("old single palette previews immediately, discards cleanly and saves both palettes",async({page})=>{
  await call(page,"create",{json:{version:2,canvas:{theme:{mode:"light",...light,maxWidth:1200},blocks:[text("one","Welcome")]}}});
  const paper=page.locator("#page");
  await expect(paper).toHaveCSS("background-color","rgb(245, 248, 250)");
  const before=await read(page);
  await click(page,"Properties (P)");
  await click(page,"Dark");
  await expect(paper).toHaveCSS("background-color","rgb(22, 30, 45)");
  await field(page,"Paper").fill(dark.background);
  await expect(paper).toHaveCSS("background-color","rgb(16, 24, 32)");
  expect((await read(page)).revision).toBe(before.revision);
  await click(page,"Close panel");
  await expect(paper).toHaveCSS("background-color","rgb(245, 248, 250)");
  await click(page,"Properties (P)");
  await expect(paper).toHaveCSS("background-color","rgb(16, 24, 32)");
  await click(page,"Discard changes");
  await expect(paper).toHaveCSS("background-color","rgb(245, 248, 250)");
  await click(page,"Dark");
  await field(page,"Paper").fill(dark.background);
  await click(page,"Light");
  await expect(field(page,"Paper")).toHaveValue(light.background);
  await click(page,"Dark");
  await click(page,"Apply changes");
  await expect(page.getByRole("button",{name:"Apply changes"})).toBeHidden();
  await page.reload();
  await expect(paper).toHaveCSS("background-color","rgb(16, 24, 32)");
  expect((await inspect(page)).theme).toMatchObject({light,dark:{background:dark.background},maxWidth:1200});
  await page.keyboard.press("Escape");
  await click(page,"Undo (Ctrl+Z)");
  await expect(paper).toHaveCSS("background-color","rgb(245, 248, 250)");
  await click(page,"Redo (Ctrl+Y)");
  await expect(paper).toHaveCSS("background-color","rgb(16, 24, 32)");
});

test("a legacy web handoff preserves the original palette and still refuses unknown fields",async({page})=>{
  const result=await page.evaluate(async light=>{
    const {Session}=await import("./js/session.js");
    const {toExport,newDoc}=await import("./js/model.js");
    const s=new Session();
    const file=toExport(newDoc());
    const {dark,light:unused,...shared}=file.canvas.theme;
    file.canvas.theme={...shared,...light};
    const receive=()=>s.receive({...file,revision:1,source:"legacy",content:JSON.stringify(file.canvas)});
    await receive();
    file.canvas.theme.extra="cannot discard";
    return {theme:s.doc.theme,refused:await receive().then(()=>false,()=>true)};
  },light);
  expect(result).toMatchObject({theme:{mode:"light",light},refused:true});
});

test("WebMCP validates both palettes, preserves partial patches and rejects unsafe alternate sources",async({page})=>{
  const before=await read(page);
  expect(before.capabilities.dualTheme.modes).toContain("auto");
  expect((await call(page,"guide",{topic:"layout"})).dualTheme).toContain("darkSrc");
  const check=await edit(page,ops,"validate");
  expect(check,check.error).toMatchObject({valid:true,theme:{mode:"auto",light,dark,appearance:"light"}});
  const low=await edit(page,[theme({mode:"light",light,dark}),{...text("fixed","Muted"),style:{color:"#172236"}}],"validate");
  expect(low.themeChecks).toMatchObject([{mode:"light",count:0},{mode:"dark",count:1,lowContrast:[{id:"fixed"}]}]);
  for (const bad of [theme({dark:{accent:"bogus"}}),theme({light:{unknown:"red"}}),theme({mode:"night"}),
    {...ops[2],props:{...ops[2].props,darkSrc:"javascript:alert(1)"}}]) {
    expect((await edit(page,[bad],"validate")).valid).toBe(false);
  }
  expect((await read(page)).revision).toBe(before.revision);
  await edit(page,ops);
  await edit(page,[theme({dark:{text:"#ffeedd"}})]);
  expect((await inspect(page)).theme).toMatchObject({light,dark:{...dark,text:"#ffeedd"}});
  await edit(page,[theme({mode:"dark",accent:"#778899"})]);
  expect((await inspect(page)).theme).toMatchObject({light,dark:{...dark,text:"#ffeedd",accent:"#778899"}});
});

test("auto responds live in the editor and Present, including block colours, SVG and chart data",async({page})=>{
  const result=await edit(page,ops);
  const bars=block(page,"chart").locator("svg rect");
  await expect(bars.first()).toHaveCSS("fill","rgb(20, 48, 72)");
  await expect(block(page,"sky").locator("img")).toHaveAttribute("src",image("orange"));
  await page.emulateMedia({colorScheme:"dark"});
  await expect(block(page,"copy")).toHaveCSS("background-color","rgb(34, 51, 68)");
  await expect(block(page,"copy")).toHaveCSS("color","rgb(170, 187, 204)");
  await expect(block(page,"sky").locator("img")).toHaveAttribute("src",image("indigo"));
  await expect(bars.first()).toHaveCSS("fill","rgb(170, 187, 204)");
  await expect(bars.nth(1)).toHaveCSS("fill","rgb(119, 136, 153)");
  await click(page,"Presentation (Ctrl+Enter)");
  await expect(page.locator("#page")).toHaveCSS("background-color","rgb(16, 24, 32)");
  await page.emulateMedia({colorScheme:"light"});
  await expect(page.locator("#page")).toHaveCSS("background-color","rgb(245, 248, 250)");
  expect((await read(page)).revision).toBe(result.revision);
});

test("capture compares the same saved block in two modes without switching the document",async({page})=>{
  await edit(page,ops);
  const before=await read(page);
  for(const [appearance,rgb] of [["light",[255,255,255]],["dark",[34,51,68]]]){
    const shot=await call(page,"capture",{appearance,id:"copy"});
    expect(shot,shot.error).toMatchObject({ok:true});
    expect(JSON.parse(shot.content[0].text).appearance).toBe(appearance);
    const pixel=await page.evaluate(async data=>{
      const img=new Image();
      img.src="data:image/png;base64,"+data;
      await img.decode();
      const ctx=document.createElement("canvas").getContext("2d");
      ctx.drawImage(img,0,0);
      return [...ctx.getImageData(45,12,1,1).data].slice(0,3);
    },shot.content[1].data);
    expect(pixel).toEqual(rgb);
  }
  expect((await call(page,"capture",{appearance:"auto"})).ok).toBe(false);
  expect(await read(page)).toMatchObject({revision:before.revision,theme:{mode:"auto",appearance:"light"}});
});
