"use strict";

const $ = s => document.querySelector(s);
const main = $("#main");
const host = window.chrome?.webview;
const ask = $("#ask");
const zoom = $("#zoom");
let book, articles, order, latestQuery, provider, asking, noticeTimer;
let sequence = 0;
const el = (tag, cls, text) => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text) node.textContent = text;
  return node;
};
function link(id, label, cls) {
  const a = el("a", cls, label || articles[id]?.title);
  a.href = "/" + id;
  return a;
}
function button(label, fn, cls) {
  const b = el("button", cls, label);
  b.addEventListener("click", e => { if (e.isTrusted) fn(e); });
  return b;
}
function send(op, args = {}) {
  const requestId = "h" + ++sequence;
  host?.postMessage({type:"internalRequest", requestId, op:"help." + op, args});
  return requestId;
}
function notify(text) {
  $("#notice").textContent = text;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => $("#notice").replaceChildren(), 2400);
}
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    notify("Copied to clipboard");
  } catch {
    notify("Couldn’t copy. Select the text and press Ctrl+C.");
  }
}

const drawings = [
  "M4 5h16v14H4z M4 9h16 M7 7h1 M10 7h1 M10 13l4 2-4 2z",
  "M3 5h18v14H3z M3 9h18 M10 9v10 M6 7h.5",
  "M3 4h13v10H8l-5 4zm16 4h2v13l-5-4h-5",
  "M4 5h16v14H4z M4 10h16 M12 10v9 M16 12v4 M14 14h4",
  "M8 3v5m8-5v5M5 8h14M6 8v3a6 6 0 0 0 12 0V8m-6 9v4",
  "M8 5L2 12l6 7m8-14 6 7-6 7m-2-16-4 18",
  "M12 2l8 3v6q0 7-8 11-8-4-8-11V5z M8 11l3 3 5-6",
  "M2 5q5-2 10 1 5-3 10-1v14q-5-2-10 1-5-3-10-1zM12 6v14",
  "M12 2a10 10 0 1 1-.01 0M12 8a4 4 0 1 1-.01 0M5 5l4 4m6 6 4 4M5 19l4-4m6-6 4-4",
];
function icon(path) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg","svg");
  const stroke = document.createElementNS(svg.namespaceURI,"path");
  svg.setAttribute("viewBox","0 0 24 24");
  svg.setAttribute("aria-hidden","true");
  stroke.setAttribute("d",path);
  svg.append(stroke);
  return svg;
}

function searchBox() {
  const wrap = el("div", "search");
  const input = el("input");
  input.type = "search";
  input.id = "query";
  const compact = matchMedia("(max-width: 720px)");
  const hint = () => input.placeholder = compact.matches ? "Search Help" : "Search guides, settings and shortcuts";
  hint();
  compact.addEventListener("change",hint);
  input.autocomplete = "off";
  const results = el("div","results");
  results.id = "results";
  results.hidden = true;
  results.setAttribute("role","listbox");
  results.setAttribute("aria-label","Help results");
  input.setAttribute("aria-label","Search Ternlet Help");
  input.setAttribute("role","combobox");
  input.setAttribute("aria-autocomplete","list");
  input.setAttribute("aria-controls","results");
  input.setAttribute("aria-expanded","false");
  const key = el("kbd", "", "/");
  key.setAttribute("aria-hidden","true");
  wrap.append(icon("M10 3a7 7 0 1 1-.01 0M15 15l6 6"), input, key, results);
  let current = -1;
  function show(visible) {
    results.hidden = !visible;
    input.setAttribute("aria-expanded",String(visible));
    if (!visible) input.removeAttribute("aria-activedescendant");
  }
  function select(index) {
    const options = results.querySelectorAll("a");
    if (!options.length) return;
    current = (index + options.length) % options.length;
    options.forEach((a,i) => a.setAttribute("aria-selected",String(i === current)));
    input.setAttribute("aria-activedescendant", options[current].id);
    options[current].scrollIntoView({block:"nearest"});
  }
  function query() {
    current = -1;
    show(false);
    latestQuery = null;
    const q = input.value.trim();
    if (!q) return;
    const request = send("search",{query:q});
    latestQuery = {request, render(rows) {
      if (document.activeElement !== input) return;
      results.replaceChildren();
      for (const [i,row] of rows.entries()) {
        const a = link(row.id," ");
        a.id = "match" + i;
        a.setAttribute("role","option");
        a.tabIndex = -1;
        a.append(el("strong","",row.title),el("span","",row.excerpt));
        results.append(a);
      }
      if (!rows.length) results.append(el("p","","No guides found. Try “files”, “permissions” or “tabs”."));
      show(true);
      if (rows.length) select(0);
    }};
  }
  input.addEventListener("input",query);
  input.addEventListener("focus",query);
  wrap.addEventListener("focusout",e => {if (!wrap.contains(e.relatedTarget)) show(false);});
  input.addEventListener("keydown",e => {
    if (e.key === "Escape") {show(false);return;}
    if (results.hidden) return;
    if (["ArrowDown","ArrowUp","Enter"].includes(e.key)) {
      e.preventDefault();
      if (e.key === "Enter") results.querySelectorAll("a")[current]?.click();
      else select(current + (e.key === "ArrowDown" ? 1 : -1));
    }
  });
  return wrap;
}

function home() {
  document.title = "Ternlet Help";
  const hero = el("section","hero");
  hero.append(el("h1","","How can we help?"),searchBox());
  const popular = el("div","popular");
  popular.append("Try",link("agents/setup","Connect an agent"),link("shortcuts","Keyboard shortcuts"));
  hero.append(popular);
  main.append(hero);
  const guides = el("div","guides");
  for (const [a,label,summary,drawing] of [
    [link("getting-started"),"Meet Ternlet","Get to know your browser in five minutes.",0],
    [link("getting-started/first-agent"),"Ask your first question","Try an agent on a page you know.",2],
    [link("canvas/first-canvas"),"Build your first Canvas","Make a working page from an example.",3],
  ]) {
    a.className = "guide";
    const picture = el("span","picture");
    picture.append(icon(drawings[drawing]));
    const text = el("div");
    text.append(el("strong","",label),el("p","",summary));
    a.replaceChildren(picture,text);
    guides.append(a);
  }
  main.append(el("h2","start","Start here"),guides);
  const columns = el("div","columns");
  const topics = el("section");
  topics.append(el("h2","","Browse by topic"));
  const grid = el("div","topic-grid");
  book.groups.slice(1,-1).forEach(({title,articles:ids},index) => {
    const a = link(ids[0]," ","topic");
    a.replaceChildren(icon(drawings[index+1] ?? drawings[1]),el("span","",title));
    grid.append(a);
  });
  topics.append(grid);
  const faq = el("section","faq");
  faq.append(el("h2","","Common questions"));
  faq.append(
    link("privacy","What can my agent see?"),
    link("getting-started/edge","How do I move from Edge?"),
    link("agents/parallel-agents","Can I run two agents at once?"),
    link("browser/local-files","How do I reload a file on save?"),
  );
  columns.append(topics,faq);
  main.append(columns);
}

function navigation(id) {
  const nav = el("nav","library");
  nav.setAttribute("aria-label","All topics");
  nav.append(link("","Help home","home-link"));
  for (const group of book.groups) {
    const d = el("details");
    d.open = group.articles.includes(id);
    d.append(el("summary","",group.title));
    for (const key of group.articles) {
      const entry = link(key);
      if (id === key) entry.setAttribute("aria-current","page");
      d.append(entry);
    }
    nav.append(d);
  }
  return nav;
}
function enhance(body,id) {
  for (const a of body.querySelectorAll("a")) {
    const href = a.getAttribute("href");
    if (href.startsWith("#action/")) {
      const name = href.slice(8);
      a.replaceWith(button(a.textContent,()=>send("action",{name}),"action"));
    } else a.href = "/" + (href.startsWith("#") ? id : "") + href;
  }
  for (const img of body.querySelectorAll("img")) {
    img.src = "/" + img.getAttribute("src");
    img.loading = "lazy";
    // All handbook captures use the same test profile and viewport. Reserve
    // space so a linked heading stays put as the screenshots load.
    img.width = 1400;
    img.height = 835;
    const open = button("",()=>{
      $("#zoom img").src = img.src;
      $("#zoom img").alt = img.alt;
      zoom.showModal();
    },"shot");
    open.setAttribute("aria-label","Enlarge image. " + img.alt);
    img.replaceWith(open);
    const enlarge = el("span","enlarge");
    enlarge.append(icon("M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6"));
    open.append(img,enlarge);
  }
  for (const pre of body.querySelectorAll("pre")) {
    const code = pre.querySelector("code");
    if (code) pre.append(button(code.matches(".language-prompt") ? "Copy prompt" : "Copy example",()=>copy(code.textContent.trim()),"copy"));
  }
  for (const code of body.querySelectorAll("p code, li code")) {
    if (/^(Ctrl|Alt|Shift|Enter|Escape|Esc|Tab|Space|F\d|Delete|Home|End|Backspace)/.test(code.textContent))
      code.replaceWith(el("kbd","",code.textContent));
  }
  for (const note of body.querySelectorAll("blockquote p:first-child")) {
    const first = note.firstChild;
    const match = first?.textContent.match(/^(Privacy|Warning|Tip|Note):?\s*/);
    if (!match) continue;
    if (first.nodeType === Node.TEXT_NODE) {
      first.textContent = first.textContent.slice(match[0].length);
      note.prepend(el("strong","",match[1]));
    }
    note.parentElement.className = match[1].toLowerCase();
  }
}
function article(id) {
  const row = articles[id];
  const tools = el("div","tools");
  const library = navigation(id);
  const toggle = button("Topics",()=>{
    library.classList.toggle("expanded");
    toggle.setAttribute("aria-expanded",String(library.classList.contains("expanded")));
  },"topics-toggle");
  toggle.setAttribute("aria-expanded","false");
  tools.append(toggle,searchBox());
  main.append(tools);
  if (!row?.html) {
    document.title = "Guide unavailable · Ternlet Help";
    const layout = el("div","reader");
    const fallback = el("article");
    fallback.append(el("h1","","We couldn’t find that guide"),
      el("p","","Search for a topic above or browse the guides included with your version of Ternlet."),
      link("","Back to Help home"));
    layout.append(library,fallback);
    main.append(layout);
    return;
  }
  document.title = row.title + " · Ternlet Help";
  const layout = el("div","reader");
  const article = el("article");
  const group = book.groups.find(g=>g.articles.includes(id));
  const crumbs = el("div","crumbs");
  crumbs.append(link("","Help")," / ",link(group.articles[0],group.title));
  const content = el("div","prose");
  // Only precompiled, validated Markdown from the executable goes here.
  content.innerHTML = row.html;
  enhance(content,id);
  const toc = el("aside","toc");
  const headings = content.querySelectorAll("h2");
  if (headings.length > 1) {
    toc.append(el("strong","","On this page"));
    headings.forEach(h=>toc.append(link(id+"#"+h.id,h.textContent)));
  }
  const copyLink = button("Copy guide link",()=>{
    const section = document.getElementById(location.hash.slice(1));
    copy("ternlet://help/" + id + (section?.matches(".prose h2") ? location.hash : ""));
  },"copy-link");
  crumbs.append(copyLink);
  article.append(crumbs,el("h1","",row.title),el("p","deck",row.summary),content);
  const related = el("nav","related");
  related.setAttribute("aria-label","Related guides");
  related.append(el("h2","","Related guides"));
  row.related.forEach(key=>related.append(link(key)));
  const index = order.indexOf(id);
  const pager = el("nav","pager between");
  pager.setAttribute("aria-label","Previous and next guides");
  for (const step of [-1,1]) {
    const key = order[index+step];
    const a = key ? link(key) : el("span");
    if (key) a.prepend(el("small","muted",step===1 ? "Next" : "Previous"));
    pager.append(a);
  }
  article.append(related,pager);
  layout.append(library,article,toc);
  main.append(layout);
}

function render() {
  const id = location.pathname.slice(1).replace(/\/+$/,"");
  latestQuery = null;
  main.replaceChildren();
  if (id) article(id); else home();
  if (location.hash) document.getElementById(location.hash.slice(1))?.scrollIntoView();
}
function renderAnswer(text) {
  const answer = $("#answer");
  answer.replaceChildren();
  // Provider prose is untrusted. Only known handbook routes become links.
  const refs = /\[([^\]\n]+)\]\(ternlet:\/\/help\/([a-z0-9/-]+)(?:#[\w-]+)?\)|ternlet:\/\/help\/([a-z0-9/-]+)(?:#[\w-]+)?/g;
  let at = 0;
  for (const match of text.matchAll(refs)) {
    const id = match[2] || match[3];
    if (!Object.hasOwn(articles,id)) continue;
    answer.append(text.slice(at,match.index),link(id,match[1] || articles[id].title));
    at = match.index + match[0].length;
  }
  answer.append(text.slice(at));
}
function busy(value) {
  $("#ask [type=submit]").hidden = value;
  $("#question").readOnly = value;
  $(".stop").hidden = !value;
}
function stop() {
  if (asking) {
    send("cancel");
    asking = null;
    busy(false);
    $("#answer").append("\nStopped.");
  }
}
$("#ask-open").onclick = e => {
  if (!e.isTrusted || !book) return;
  provider = null;
  $("#ask [type=submit]").disabled = true;
  $("#disclosure").textContent = "Checking the selected provider…";
  ask.showModal();
  $("#question").focus();
  send("provider");
};
for (const d of [ask,zoom]) {
  d.querySelector(".dismiss").onclick = ()=>d.close();
  d.addEventListener("click", e=>{
    const rect = d.getBoundingClientRect();
    if (e.target === d && (e.clientX < rect.left || e.clientX > rect.right || e.clientY < rect.top || e.clientY > rect.bottom)) d.close();
  });
}
ask.addEventListener("close",stop);
$(".stop").onclick = stop;
$("#ask form").onsubmit = e => {
  e.preventDefault();
  const question = $("#question").value.trim();
  if (!e.isTrusted || !provider || !question || asking) return;
  asking = send("ask",{question,recipient:provider.recipient});
  busy(true);
  $("#sources").replaceChildren();
  $("#answer").textContent = "Reading the handbook…";
};
host?.addEventListener("message",e=>{
  if (e.data?.type !== "internalResponse" || e.data.requestId !== "help") return;
  const data = e.data.result;
  if (data.type === "search" && latestQuery?.request === data.request) latestQuery.render(data.results);
  if (data.type === "provider" && ask.open) {
    provider = data.config;
    $("#disclosure").textContent = data.private ? "Ask Ternlet is unavailable in InPrivate. You can still search all guides offline." :
      "Sends your question and matching Help articles to " + provider.provider + ". This stays separate from your chats. External agents may have their own permissions.";
    $("#ask [type=submit]").disabled = !provider;
  }
  if (data.type !== "ask" || data.request !== asking) return;
  if (data.status === "delta") {
    if ($("#answer").textContent === "Reading the handbook…") $("#answer").replaceChildren();
    $("#answer").append(data.text);
  } else {
    busy(false);
    asking = null;
    renderAnswer(data.text);
    const cited = new Set([...$("#answer").querySelectorAll("a")].map(a=>a.pathname.slice(1)));
    const extra = (data.sources || []).filter(item=>Object.hasOwn(articles,item.id) && !cited.has(item.id));
    if (extra.length) {
      $("#sources").append(el("strong","","Also in the handbook"));
      for (const item of extra) $("#sources").append(link(item.id));
    }
  }
});
document.addEventListener("keydown",e=>{
  if (e.key === "/" && !e.altKey && !e.ctrlKey && !e.metaKey && !ask.open && !zoom.open && !e.target.matches("input,textarea")) {
    e.preventDefault();
    $("#query")?.focus();
  }
});
async function start() {
  const response = await fetch("/catalog.json");
  book = await response.json();
  articles = book.articles;
  order = book.groups.flatMap(g=>g.articles);
  $("#edition").textContent = "Ternlet " + book.version + " · Offline handbook";
  render();
}
start().catch(()=>{
  main.replaceChildren(el("h1","","Help couldn’t load"),el("p","","Press F5 to try again. If the problem continues, check your installation."));
});
