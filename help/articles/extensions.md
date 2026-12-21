{"title":"Get started with extensions","summary":"Keep a small tool beside the page you’re using, from a reading list to a searchable view of your open tabs.","keywords":["Ternlet extensions","extension","side panel","plug icon","custom panel","browser extension","site companion","add-on","toolbar","install","Canvas apps"],"related":["extensions/build","extensions/manage","canvas/install","agents/setup"]}

A Ternlet extension is an interactive side panel you can build in a conversation. Once installed, the panel runs without an agent. You can reopen it after restarting Ternlet.

## Open Extensions

1. Switch from Help to a regular web page. Click **Extensions**, the plug icon in the toolbar, or press `Ctrl+K` and choose **Manage extensions**.
2. Choose **Create extension** to [build a reading list](extensions/build). If you already have a Ternlet extension package, **Import** opens the JSON file as a new draft. Choose a package exported from **Source**, since a private data backup has a different format.
3. For an installed panel, choose **Open** beside its name. Drag the panel’s left edge to resize it. **Show agent** puts the conversation beside your work. **Use full panel** hides the chat.

![The Extensions panel beside Ternlet Canvas, with controls to create or import an extension and manage Canvas apps](assets/extensions.png)

With the panel open, press `F1` for help with the current step.

## Choose where it works

- **Site extension** follows the active tab when the site and path match. A reading list could pick up a visible article heading. Moving to a different site hides the panel.
- **Browser extension** can work across sites. With permission, a tab organizer can list eligible regular web tabs. It sees titles and addresses without query strings or fragments.
- **Canvas app** starts as an editable document. Find installed placements under **Canvas apps** in Extensions. Choose **Apps & access** to manage [Canvas installations](canvas/install) and their separate permissions.

## Find a missing panel

The toolbar shows up to two extension shortcuts. Open **Extensions** for the full list. If **Open** is missing, return to the matching site, wait for it to load and [check the panel’s access](extensions/manage#pause-or-revoke-access). Extensions are unavailable in Help, local file tabs and InPrivate tabs.
