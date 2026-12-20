import test from "node:test";
import assert from "node:assert/strict";
import {newDoc, normalizeTheme, applyOp, rebaseInverse, fromExport, toExport, colorPair} from "../../site/canvas/js/model.js";
import {prepare} from "../../site/canvas/js/commands.js";

test("legacy dark canvases and history keep their palette and round-trip both modes",()=>{
  const legacy={mode:"dark",accent:"#63e1dd",background:"#112233",text:"#ddeeff",maxWidth:1250};
  const doc={...newDoc(),...fromExport({version:2,canvas:{theme:legacy,blocks:[]}})};
  assert.equal(doc.theme.dark.background,legacy.background);
  assert.equal(doc.theme.light.background,"");
  const tx=prepare(doc,[{action:"theme",value:{mode:"light",background:"#fff",text:"#102030"}}]);
  assert.deepEqual(tx.doc.theme.dark,doc.theme.dark);
  assert.equal(tx.doc.theme.maxWidth,1250);
  assert.deepEqual(fromExport(JSON.stringify(toExport(tx.doc))).theme,tx.doc.theme);
  const inverse=applyOp(tx.doc,{op:"meta",key:"theme",value:legacy});
  assert.deepEqual(tx.doc.theme,doc.theme);
  applyOp(tx.doc,inverse);
  assert.equal(tx.doc.theme.light.text,"#102030");
});

test("reverting one palette field preserves later edits within either palette",()=>{
  const doc=newDoc();
  const tx=prepare(doc,[{action:"theme",value:{dark:{background:"#090909"}}}]);
  const later=prepare(tx.doc,[{action:"theme",value:{mode:"auto",dark:{text:"#aaa"},light:{text:"#123"}}}]);
  const conflicts=[];
  applyOp(later.doc,rebaseInverse(later.doc,tx.ops[0],tx.inverse()[0],conflicts));
  assert.deepEqual(conflicts,[]);
  assert.deepEqual(later.doc.theme,normalizeTheme({mode:"auto",dark:{text:"#aaa"},light:{text:"#123"}}));
});

test("colour pairs support nested functions, preserve fixed colours and reject unsafe values",()=>{
  assert.deepEqual(colorPair("light-dark(rgb(3, 5, 6), #fff)"),["rgb(3, 5, 6)","#fff"]);
  assert.equal(colorPair("#ffccdd"),null);
  assert.throws(()=>normalizeTheme({dark:{text:"light-dark(#333,url(x))"}}));
  assert.throws(()=>normalizeTheme({light:{typo:"#fff"}}));
});
