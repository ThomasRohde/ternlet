# Ternlet Extension SDK v1

The browser loads one local application into an isolated view. Browser-wide extensions use a side panel. A site extension can also fill the page. The files are ordinary HTML, CSS and JavaScript. The browser supplies a `ternlet` global before evaluating the JavaScript. There is no build step or external package loader.

## Design for both layouts

Existing site packages work in **Full page** without a new permission, SDK version or manifest field. Resize with CSS media queries or grid and keep selection and scroll state during resize. For a reader, try two independently scrolling columns in wide windows and a compact layout in the dock. **Show original** pauses access to the site. Handle a new document through `context.onChange` and refresh the available fields through `site.onChange`.

In the embedded agent's authoring tool, `present` accepts the selected extension's `id`, current `revision` and `view` of `page` or `panel`. It moves the already open site extension for this visit. A successful response includes `temporary: true` and `defaultChanged: false`. There is no presentation or default-setting method in package JavaScript. Users choose **Use by default** in Ternlet after installation.

## A complete package

Save the following as a UTF-8 JSON file, choose **Extensions → Import**, and preview it. Clicking **Count** is local. Saving the count uses the SDK. Review and keep the panel before expecting data to survive.

```json
{
  "sdk": 1,
  "manifest": {
    "name": "Counter",
    "description": "Count observations across regular tabs.",
    "toolbar": true,
    "contextMenu": true,
    "command": "Open my counter",
    "permissions": ["storage"],
    "dataVersion": 1
  },
  "files": {
    "html": "<main><h1>Observations</h1><output aria-live='polite'>0</output><button disabled>Count</button><p role='status'></p></main>",
    "css": "main{padding:1.5rem}output{display:block;font-size:3rem}button{padding:.5rem 1rem}",
    "js": "const out=document.querySelector('output'), add=document.querySelector('button'), note=document.querySelector('p'); async function init(){try{out.value=String(await ternlet.storage.get('count') ?? 0); add.disabled=false}catch(e){note.textContent=e.message}} add.onclick=async()=>{add.disabled=true; try{const n=Number(out.value)+1; await ternlet.storage.set('count',n); out.value=String(n)}catch(e){note.textContent=e.message}finally{add.disabled=false}}; init()"
  }
}
```

The [examples](../../examples/extensions/) split the same package into `manifest.json`, `panel.html`, `panel.css` and `panel.js`. The [fixture](../../tests/extensions/fixture.py) assembles them and substitutes the current loopback origin. An imported package has a new identity and no grants. It cannot provide an installation ID, access decisions, data, host objects or executable website adapters.

## Manifest

| Field | Contract |
|---|---|
| `name`, `description` | Required short single lines, up to 64 and 320 UTF-8 bytes respectively. |
| `scope` | Omit for browser-wide panels. For a site use the canonical application scope supplied by the guide, optionally narrowed to a path. HTTPS or local HTTP on localhost or 127.0.0.1. No trailing slash, credentials, query or fragment. |
| `toolbar`, `contextMenu`, `command` | Two optional booleans and an optional palette label of up to 80 bytes. Ternlet chooses the native controls and placement. |
| `permissions` | Array drawn from the names in the table below. Omit unused privileges. |
| `fields` | For sites only, at most 32 named CSS selectors up to 240 bytes each. A field grants access to the first matched label. |
| `articleLinks` | Optional site-only CSS selector for rendered story anchors, up to 240 bytes. Access is shown during review. |
| `tools` | For sites only, at most 16 distinct named operations, described below. |
| `dataVersion` | Positive integer, default 1. Keep this stable for compatible updates. A change requires a separate app. |

The SDK number must be 1. Unknown fields and unsupported permissions are rejected. The serialized package is limited to 512 KiB. HTML is a **body fragment**. Put behavior in `files.js`, not embedded script elements. CSS and JS default to empty strings. Use local graphics, inline SVG, data images or a drawing canvas. Use real labels, visible focus, live status messages and layouts that can shrink or scroll. Dark appearance is available through `:root[data-theme=dark]` and `color-scheme`.

## API

`ternlet.version` equals 1. The getters for context, theme and the last page row are synchronous. Each `onChange(callback)` returns a function that unsubscribes. All other calls below return promises. Use JSON values. Handle failures with `try/catch` and surface a recovery action.

| Entry point | Grant | Result or behavior |
|---|---|---|
| `context.get()`, `context.onChange(fn)` | None | A copy of `{sdk,id,version,epoch,preview,connected,scope,tabId}`. Version identifies source. Epoch identifies the current binding. Never persist an epoch as a credential. |
| `theme.get()`, `theme.onChange(fn)` | None | `"light"` or `"dark"`. |
| `storage.get(key)` | `storage` | Stored JSON value, or null when absent. |
| `storage.set(key,value)`, `storage.remove(key)` | `storage` | Resolve to null after the change. Review the error if a save fails. |
| `site.read()`, `site.onChange(fn)` | Manifest fields | Latest label map or null while awaiting data. The callback receives the new row. Missing or unavailable labels have value null. |
| `site.listTools()` | Manifest tools | Approved live descriptors with name, description, inputSchema, outputSchema, write and custom. |
| `site.callTool(name,args={})` | Declared operation | The tool's structured result or text response. Check application-specific error codes too. |
| `site.readArticle(url)` | `articleLinks` | Read a linked public HTTPS article. Returns `{articleTitle, blocks: [{type, text}], truncated}`. Types are `p`, `li`, `h`, `quote` and `pre`. Render as text only. |
| `site.openOriginal(url)` | `articleLinks` | Propose opening the matching HTTP(S) link in a regular tab. Requires native confirmation. |
| `browser.listTabs()` | `tabs.read` | Up to 256 regular, eligible, loaded web tabs. Entries have id, title, url without query or fragment, active and pinned. Url can be null for long addresses. |
| `browser.onChange(fn)` | `tabs.read` | Invalidation event. Fetch fresh rows. Ignore replies from older requests. |
| `browser.activateTab(id)` | `tabs.activate` | Switch to an eligible tab. Tab IDs are temporary. |
| `browser.openTabs(urls)` | `tabs.open` | Ask to open 1–12 canonical HTTP(S) addresses, each at most 1,024 bytes. |
| `agent.draft(text)` | `agent.draft` | Ask to put up to 6,000 bytes into the current agent's empty composer. The user must still send it. |

Tab grants are available to browser-wide panels only. Storage, website field and tool names use 1–100 ASCII letters, numbers, underscores, dots or dashes, excluding `__proto__`, `prototype` and `constructor`. The store holds up to 128 keys and 512 KiB. Debounce edits and group changes to stay below twelve writes per second. A trial starts with temporary storage. Only the first installation can adopt data from its connected trial. Updates and rollback retain the installed store.

## Following a page

Declare e.g. `"fields":{"title":"h1","price":"[data-home=price]"}` in the scoped manifest. Read labels as text and handle nulls. The browser runs a fixed reader on the matching page, rechecks relevant DOM mutations after a short delay, suppresses duplicate rows, and returns at most 2,048 UTF-16 code units per label. It excludes inputs, editors, hidden labels and containers with form fields. There is no general DOM handle.

For a [story reader](../../examples/extensions/hn-reader/), set `"articleLinks":".titleline > a"` and pass the exact absolute anchor URL from your listing tool. The host tracks up to 100 matching URLs (2,048 bytes each, 48,000 UTF-16 units total). This does not expose a link inventory. Load only on selection. A subsequent read cancels the last one. Allow 150 ms between requests. A read may fail on changed links, redirects, publisher restrictions, script-rendered content, non-UTF-8 documents or the 2 MiB / 14 second limit. Offer the original link and a retry. Discard old responses on context change.

```js
function render(row) {
  document.querySelector('h2').textContent = row?.title || 'Waiting for a listing'
  document.querySelector('output').value = row?.price || '—'
}
ternlet.context.onChange(() => render(null))
ternlet.site.onChange(render)
render(ternlet.site.read())
```

Treat returned strings as untrusted text. Render with `textContent`. When disconnected, show an explicitly fictional example or a helpful empty state. Recheck `context.get().epoch` after awaiting a result. Discard local selection and page-derived controls on a context change.

## Calling WebMCP

Start with the site's actual descriptors. The following entries are drawn from [Studio Finishes](../../examples/extensions/studio/manifest.json).

```json
[
  {"name":"scene_inspect","reads":[{"detail":"selection"}]},
  {"name":"material_apply","write":true}
]
```

Each `reads` entry is one fixed JSON argument object of at most 1,024 bytes. Up to eight are allowed per native read tool. In Balanced, native reads with exactly matching inputs and a read classification may run without a per-call prompt. Other arguments need confirmation. Changes need `write:true` and confirmation. A saved site tool must declare `custom:true` and asks by default. Custom and write operations cannot declare `reads` in the manifest.

## Trusted reads

The user can choose **Trust reads…** on an eligible request from an installed extension. Ternlet lists all eligible scripts in its own review. This choice cannot be requested in a manifest, set by an agent or exported. An extension should handle missing access, declines and expired requests normally.

- Use the actual named, explicitly read-only saved tools for the approved site. A name such as `list_stories` or `get_item` and a read hint alone never authorize execution. Writes, external or ambiguous actions and complex schemas do not qualify.
- Calls may use an empty object or up to 16 declared inputs. Identifiers named `id` or ending in `_id` can be nonnegative safe integers or decimal strings of 1–20 digits, according to the schema. String ID schemas may use the exact patterns `^[0-9]+$` or `^\d+$`. Numeric pagination and size limits can include `page`, `pages`, `page_size`, `per_page`, `offset`, `limit`, `count`, `max_items`, `max_results`, `max_comments`, `max_chars` and `max_depth`. Use nonnegative safe integers within declared bounds. Other arguments still require review or are refused.
- For optional **Trust & auto-load**, provide a dedicated visible, enabled button with a unique, stable ID and label outside a form. Have its click handler call the read with `{}` synchronously, then display the result. For example, `load.onclick = async () => show(await ternlet.site.callTool("list_stories", {}))`. Keep unrelated actions off this button. After approval, Ternlet can activate this same button once when the extension opens or connects to a new page. This also works for existing readers. The user can turn off auto-load in **Manage extension**. See [the review and its limits](security.md#trusted-reads).

## Request limits

Only one site request may run at a time. Leave at least 75 ms between dispatches. Arguments are objects up to 16 KiB, and tool inventories and returned bodies are limited to 256 KiB. The native confirmation expires after 40 seconds. Site execution has an 18-second limit. Include the site's expected project, revision and selection in mutation requests when supported. On stale state or timeout, refresh the model before deciding whether to repeat a change.

## Diagnostics and edits

SDK errors are JavaScript errors with a message and a short code. Handle `changed` by refreshing context, `refused` by checking access or inputs, `busy` and `limit` by reducing work, and `expired` by checking the outcome. The SDK allows 24 outstanding requests, caps packet size and uses a 45-second timeout. There is no automatic retry of writes.

The authoring tool is `ternlet_local_extension` in an eligible built-in agent conversation. Start with `guide`. See [the agent instructions](agent.md) for action arguments. Only a **disconnected draft** can be driven by the authoring test step. The result is a bounded report of rendered text, controls, dimensions, horizontal overflow and runtime diagnostics supplied by the panel. This is diagnostic information, never evidence of authority. Inspect the running browser too.
