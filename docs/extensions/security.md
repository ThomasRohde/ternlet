# Extension permissions and trust

Treat a package as untrusted executable content. Read its access summary and inspect unfamiliar source before allowing a connection. A pleasing preview, an agent's recommendation and a site's read-only hint do not establish trust.

## Who decides

Ternlet owns identity, active tab selection, application matching, profile policy, data, installation and review. A package declares a maximum set of capabilities. An installed grant belongs to one profile, identity and reviewed source version. Creating, importing, duplicating, editing or exporting a package never transfers that grant. The application cannot install, change grants, edit its installed source or authorize its own requests.

The native header, permission review, one-time confirmation and recovery controls live outside the web surface. A confirmation replaces the panel. It includes the proposed arguments, addresses or prompt, rejects immediate double clicks and expires after 40 seconds. Approve only the intended action. A user can decline even an operation that the agent was previously permitted to perform. No model is contacted by the extension runtime.

| Boundary | Host behavior |
|---|---|
| Disconnected draft | No live site or tab data and no installed store. Only this state can be exercised or inspected by the agent. The SDK can use scratch storage if declared. |
| Connected trial | Temporary access after native review, with scratch storage. Close or replace the trial to end it. Only a first installation can copy its connected trial data. |
| Installed | The matching panel starts on demand. A retained app requires an affirmative review for updates and rollback, including unchanged permissions. Incompatible data versions fail before replacing the old version. |
| Disabled or revoked | Disabling stops execution and removes launch actions. Revocation also drops the grant. A new review is required to reconnect. Removal clears source, history and grants. Data removal is a separate choice. |
| Agent | A private built-in conversation tool requires an eligible browser-tools turn, matching active owner and current consent. Selecting **Edit with agent** authorizes source selection for that conversation. The tool has no operation to read the installed store or approve an installation. Reading source or exercising a draft activates Ternlet's existing restrictions on outgoing site arguments. |
| Canvas | Retains the structured document validator, placement, connection grants, review and existing prohibition on generated website tools. A placement is opened through its original runtime. It cannot grant a panel access or import an executable package. |

## Isolation and identity

A dedicated WebView2 controller uses an InPrivate panel profile separate from tab storage. It never joins the page registry or receives the website bootstrap. A fixed shell is served from memory under a reserved origin. Only this document can exchange host messages. Application markup and source are delivered as data after initialization to an opaque sandboxed frame with scripting enabled. The shell checks the sending frame. The native host checks source, controller generation and the current operation independently. The JavaScript helper API is **not** an authorization boundary.

The controller restricts navigation, frames, popups, downloads, external schemes, device permissions, host objects, developer tools, external drops and ordinary web requests. Both documents have a restrictive content security policy. The panel has no OS automation, local-files API, ambient page cookies, authenticated tab handle, background worker service or provider credentials. Only the active foreground binding can request host work. A hidden view loses live SDK access and the host asks WebView2 to suspend it. Closing or replacing a panel destroys its controller.

**Full page** changes the size and position of this same controller. Ternlet retains the website address, a native extension identity bar and **Show original**. The extension cannot inject its layout into the site or set its own default. A native user choice may start the installed extension on matching foreground pages. The original site continues running underneath. Automatic opening never approves a call or installs an update. An independent [trusted reads](#trusted-reads) decision can let an installed reader load content when it opens.

Binding checks include active regular tab, document generation, committed application scope, navigation state and current URL for site access. Each change invalidates prior requests, cancels pending work and drops the observed field row. The UI can retain private in-memory state when switching between matching tabs. Applications should clear old page-specific values on each context change. InPrivate tabs do not run panels or appear in inventories. Blocked sites, built-in pages, local files and private tabs are excluded from ordinary tab listings. Query strings and fragments are stripped. Tab titles and paths can still be private.

## Website reads and writes

1. **Labels** use a host-supplied reader with the reviewed selectors. The page sees those selectors. Results must match the declared field set and the current document ticket. A hostile page can lie about any returned value. A selector may identify a broad region or start identifying different content after a redesign. Review what the label actually contains.
2. **Native tools** must resolve uniquely in the current site's discovered inventory. Ternlet binds the approved definition, including schemas, and compares the live registration for pending requests and results. A fresh registration of the same approved definition can work on a new document. Changed definitions require review. Read-only calls with exact pre-approved arguments can run when open. Other calls need a separate confirmation. Declared writes require review every time. Auto-submitting, destructive and unsupported high-impact operations are excluded.
3. **Saved website scripts** are separately reviewed and stored through Ternlet's existing custom-tool flow. They run in the website, where they can access data and perform actions as that page. Treat them as powerful even when described as read-only. A panel must explicitly name the custom tool. Native review shows its code, pins the cache's code identity and asks again by default. An exported panel contains only a reference. A different profile must establish its own reviewed integration. Canvas never receives this permission.
4. **Transfers** through proposed website arguments, new addresses or the agent composer require browser-owned controls. A draft for an agent must also be sent manually. Opening web addresses can transmit information, including encoded path or query values. Inspect every destination. No permission prevents a user from deliberately sharing a secret.

### Linked articles

The optional site-scoped `articleLinks` selector grants an installed panel access to matching links reported by the current page. Treat this inventory as untrusted. A site can supply arbitrary links and an extension can choose among them. This can disclose the requested URL, IP and timing to publishers. The original URL needs a separate confirmation to open in a regular tab. A connected trial or Do not trust requires confirmation to read.

The browser fetches public HTTPS text directly without browser credentials, referrer, proxy, JavaScript or subresources. It checks site blocks, validates DNS answers and pins addresses on each hop. IP literals, private addresses and nonstandard ports are excluded. Results are limited to extracted plain text, checked again against the binding and site blocks before delivery. This is separate from trusting saved scripts. Closing the panel or changing the binding drops pending reads.

## Trusted reads

The native shield beside Send and in an installed site extension offers **Do not trust**, **Balanced** and **YOLO**. Do not trust pauses automatic tool calls and auto-load. YOLO is a temporary grant for current app tools and eligible saved read scripts, shared with the agent for the live page and chat. It does not install code, approve previews or change saved read preferences. Existing tool, input and website restrictions still apply.

In Balanced, on an eligible request the user can choose **Trust reads…**. The second native review names the installed extension, version, scope and every eligible script. **Show scripts** displays their source. **Trust reads** allows the named scripts to run with [limited inputs](sdk.md#trusted-reads) whenever this installation is connected in the foreground. **Trust & auto-load** also repeats the named extension button when it opens or reconnects. A saved script can act as the current user, transmit data or change the page even if its author declared a read. Review the actual code and take the site's account into consideration.

The host checks the active document, installed version, grant, exact tool definitions, selected script pack, code identities and arguments. Writes, previews, free text, unrecognized inputs and changed definitions cannot use this permission. Saved extension approvals never authorize agent or Canvas calls. If the browser recognizes an additional script, **Always allow…** adds only that script after review and preserves the existing auto-load preference. A button label from the isolated frame only suggests a starting action. It cannot grant permissions or invoke a control on the website. Every SDK request still passes through host checks.

**Manage extension → Stop trusting** restores ordinary prompts. Disabling, revoking, updating, restoring or removing an installation invalidates the preference. A draft, duplicate, export or import never inherits it.

## Limits and failure handling

The host caps source, storage, field lengths, message rate and size, outstanding work, timeouts and version history. See the [SDK](sdk.md) for limits. A renderer failure triggers recovery. Invalid profile records remain on disk and are omitted from the library. Source and data use separate atomic file replacements. There is no transactional migration across both files. The browser refuses a changed data version and offers duplication. Rollback restores code, not an earlier copy of the user's data.

An extension can spend CPU or memory in its renderer, display deceptive content, or mishandle the data its user granted. Suspension is best effort. There is no hard per-app memory or CPU quota. This is application-level isolation on WebView2 and Windows, with no claim of OS process isolation between all WebView2 documents, a comprehensive side-channel defense or an independent security audit. An approved site tool can have effects that its metadata conceals. Closing or timing out a request cannot undo effects that have already happened on the website. Verify the page before retrying.

Storage is local profile data, protected like the rest of the profile. It is not a secrets vault. A package export leaves out the separate data store, provider configuration, permission grants and saved script bodies. Any values embedded in HTML, CSS, JS or the manifest are part of the source. Check them before sharing. A private data export is a separate, deliberately sensitive file.
