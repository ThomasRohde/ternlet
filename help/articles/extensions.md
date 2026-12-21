{"title":"Get started with extensions","summary":"Show a site extension across the whole tab, keep a tool beside a page or organize your open tabs.","keywords":["Ternlet extensions","extension","side panel","plug icon","custom panel","browser extension","site companion","add-on","toolbar","install","Canvas apps","full page","site view","default site view","Use by default","Show original","two-pane reader","Hacker News","replace website","Trust reads","Trust & auto-load","load stories automatically","Load stories","Run saved JavaScript","automatic discussions","read_article","main article","Read linked public articles","Open original","HN Story Reader","Focus mode","Always allow","YOLO"],"related":["extensions/build","extensions/manage","canvas/install","agents/setup"]}

You can build an interactive tool in a conversation and keep it for later. An installed extension runs without an agent.

## Open Extensions

1. Switch from Help to a regular web page. Click **Extensions**, the plug icon in the toolbar, or press `Ctrl+K` and choose **Manage extensions**.
2. Choose **Create extension** to [build a reading list](extensions/build). If you already have a Ternlet extension package, **Import** opens the JSON file as a new draft. Choose a package exported from **Source**, since a private data backup has a different format.
3. For an installed panel, choose **Open** beside its name. Drag the panel’s left edge to resize it. **Show agent** puts the conversation beside your work. **Use full panel** hides the chat.

![The Extensions panel beside Ternlet Canvas, with controls to create or import an extension and manage Canvas apps](assets/extensions.png)

With the panel open, press `F1` for help with the current step.

## Fill the tab with a site extension

For example, a two-pane Hacker News reader can show stories on the left and comments on the right. You can use an existing site extension without rebuilding it.

1. Visit the matching website. Choose **Extensions → Full page** on the installed extension. If its panel is already open, choose **Full page** in the panel header. Look for the diagonal arrow in a narrow panel.
2. The extension fills the page below a Ternlet bar with its name. **Show original** reveals the website at the same address. **Show extension** brings the reader back. **Side panel** puts it beside the site again.
3. If you want this view on future visits, choose **Use by default**. The button changes to **Default view**. Click it again to stop opening automatically. Closing the view with **×** skips it for the current page only.

![Property Advisor filling the tab, with Balanced, Default view, Show original and Side panel above the extension](assets/site-view.png)

The website stays open underneath. The extension keeps the same permissions in either layout. It may still need you to load content or approve a site tool. A preview can fill the tab, but you need to [review and keep it](extensions/build) before you can make it the default.

Use the extension’s own search or filter to find something in the reader. `Ctrl+F` shows and searches the original website. In [browser fullscreen](browser/fullscreen), the Ternlet bar stays visible so you can switch back.

## Read the main article

Look for **Read linked public articles** when you review a reader. Check which links it can read. While connected, the reader can contact those publishers directly. The publisher sees your IP address and the requested address. Ternlet sends no browser cookies and returns text to the extension without running the publisher’s scripts.

In the **HN · Story Reader** example, open a Hacker News listing, choose **Load stories** and select a headline. Switch between **Story** and **Discussion** without losing your place. Try **Focus** in a wide window or **‹ Feed** in a narrow one. Use **A−** and **A+** to adjust the type size. With the reader focused, use J and K to move between headlines, S for the story and D for the discussion.

If a story needs a login, interactive content or a different format, choose **Open original** and check the address before opening a normal tab. **Show original** in Ternlet’s header returns to the listing. Refresh the listing if a link disappears.

**Balanced** lets an installed reader use its reviewed article access. A connected preview and **Do not trust** ask first. The feed and comments may use [separate saved scripts](extensions#load-stories-automatically).

### Older readers

When a reader asks to **Run saved JavaScript** for `read_article`, check the extension and website. Choose **Allow once** for one story or **YOLO** to run it and keep reading on this tab. YOLO also lets the agent and installed extensions use other eligible site tools. They can share data or delete work. Use the shield in the reader header or beside **Send** to return to **Balanced**.

In Balanced, choose **Always allow…** to add a newly eligible script to earlier trusted reads. Inspect **Show scripts**, then choose **Always allow**. Your feed and auto-load settings stay the same. For the first set of scripts, use **Trust reads…** below. **Do not trust** pauses saved approvals and auto-load.

Changing the trust level cannot make a website script read another site’s content. If you see only a link, open it directly or [ask the agent to update your reader](extensions/build).

## Load stories automatically

If your installed reader uses saved site scripts, you can review them together. For example, on Hacker News you can load the feed when the reader opens and see comments as you choose each story.

1. Open the installed reader on Hacker News and click **Load stories**. In the Ternlet request, choose **Trust reads…**. If you already chose **Allow once**, select a story and look for the same option.
2. Check the extension name, version and website. Choose **Show scripts**. In this example, `list_stories` loads the feed and `get_item` reads a discussion. Saved JavaScript runs as you on the site and could make changes. If you don’t recognize or understand a script, go back and choose **Deny**.
3. Choose **Trust & auto-load** to load stories now and whenever the reader opens on a matching page. Choose **Trust reads** to keep loading the feed yourself. Either choice lets you switch stories without approving each discussion.

![Ternlet's review for a Hacker News reader lists get_item and list_stories above Show scripts, Trust reads and Trust & auto-load](assets/trusted-reads.png)

To have the reader itself open on future visits, also choose **Full page → Use by default**. You can [change either setting](extensions/manage#control-trusted-reads) later.

## Choose where it works

- **Site extension** works on its approved site and path. Moving to a different site hides it. You can use the side panel or the whole page.
- **Browser extension** works in the side panel across sites. With permission, a tab organizer can list eligible regular web tabs. It sees titles and addresses without query strings or fragments.
- **Canvas app** starts as an editable document. Find installed placements under **Canvas apps** in Extensions. Choose **Apps & access** to manage [Canvas installations](canvas/install) and their separate permissions.

## Find a missing panel

The toolbar shows up to two extension shortcuts. Open **Extensions** for the full list. If **Open** is missing, return to the matching site, wait for it to load and [check the panel’s access](extensions/manage#pause-or-revoke-access). Extensions are unavailable in Help, local file tabs and InPrivate tabs.
