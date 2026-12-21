{"title":"Get started with extensions","summary":"Show a site extension across the whole tab, keep a tool beside a page or organize your open tabs.","keywords":["Ternlet extensions","extension","side panel","plug icon","custom panel","browser extension","site companion","add-on","toolbar","install","Canvas apps","full page","site view","default site view","Use by default","Show original","two-pane reader","Hacker News","replace website"],"related":["extensions/build","extensions/manage","canvas/install","agents/setup"]}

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

![Property Advisor filling the tab, with Use by default, Show original and Side panel above the extension](assets/site-view.png)

The website stays open underneath. The extension keeps the same permissions in either layout. It may still need you to load content or approve a site tool. A preview can fill the tab, but you need to [review and keep it](extensions/build) before you can make it the default.

Use the extension’s own search or filter to find something in the reader. `Ctrl+F` shows and searches the original website. In [browser fullscreen](browser/fullscreen), the Ternlet bar stays visible so you can switch back.

## Choose where it works

- **Site extension** works on its approved site and path. Moving to a different site hides it. You can use the side panel or the whole page.
- **Browser extension** works in the side panel across sites. With permission, a tab organizer can list eligible regular web tabs. It sees titles and addresses without query strings or fragments.
- **Canvas app** starts as an editable document. Find installed placements under **Canvas apps** in Extensions. Choose **Apps & access** to manage [Canvas installations](canvas/install) and their separate permissions.

## Find a missing panel

The toolbar shows up to two extension shortcuts. Open **Extensions** for the full list. If **Open** is missing, return to the matching site, wait for it to load and [check the panel’s access](extensions/manage#pause-or-revoke-access). Extensions are unavailable in Help, local file tabs and InPrivate tabs.
