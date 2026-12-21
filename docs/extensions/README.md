# Build your own Ternlet extension

Ask the agent for an interactive panel. Try it beside your page or across the whole tab, change it in the same conversation, then keep the version you like. An installed extension works when the agent is offline.

![Property Advisor beside a listing](screenshots/repaired.png)

## Try it on Windows

1. Open a regular tab in [Ternlet for Windows](https://github.com/ThomasRohde/ternlet/releases/latest). Visit a page with a visible heading. Choose a tool-capable agent with browser tools enabled.
2. Select **Extensions** (the plug icon) → **Create extension**. Finish the prepared sentence with the following request and send it.

   > a reading list for this site. Show the current page heading and a Save button. Keep the saved headings locally and let me remove one at a time. Test with two fictional headings and leave the panel in preview.

3. Try the controls on the sample data. Ask for changes in the conversation. Choose **Review** to check the site, fields and storage the panel requests.
4. Choose **Try with access** to test it on the page. Select **Review** again and **Keep extension** when you're happy with it. Open another page on the same site and use the panel with chat closed.

For a browser-wide tool, try asking for a searchable list of open tabs grouped by website. Use **Make this an extension** to start with a result from an existing conversation.

## Use the whole tab

Visit the site and choose **Extensions → Full page** on an installed site extension. From an open panel, click **Full page** or the diagonal arrow. This works with existing packages. A two-pane reader can put the feed on one side and the selected discussion on the other. The site remains open at its original address. **Show original** and **Show extension** switch between them. **Side panel** docks the same extension again.

Select **Use by default** to open that version on matching pages in this profile. Choose **Default view** to turn it off, or open **Manage → Stop opening automatically**. Closing with **×** skips the extension for this page. The next matching document can open it again. A new version needs a fresh choice.

If a reader uses saved scripts, open the installed version and select **Load stories → Trust reads…**. Inspect the listed scripts with **Show scripts** before choosing **Trust & auto-load**. This can load the listing at startup and read new discussions as you select stories. **Manage extension → Stop trusting** restores prompts without changing the layout. See [trusted reads](security.md#trusted-reads) for the limits.

![Full-page Property Advisor with the browser's return controls](../../help/assets/site-view.png)

## Run the optional demos from source

Run **[Try-Extensions.cmd](../../Try-Extensions.cmd)** from this checkout. Leave its console open while using the browser. The launcher needs Python 3.10 or later and the local release build. If you are starting from source, follow the [Windows build instructions](../../README.md) and run `cargo build --locked --release --bin ternlet` first.

The launcher copies the executable under `target/try-extensions` and starts a local website. It gives the copy its own browser profile, settings, session and example packages. Reuse the same launcher after closing the demo to revisit your changes. The port file next to the executable keeps the test site's address stable. Keep the demo folder together.

Choose one of two separate profiles.

- **Guided demonstration** — Double-click the launcher. The Direct API conversation uses a local script with the same authoring tools as the built-in agent. It recognizes the short prompts below and their full sentences printed in the console. It has no model or key. Stay on the supplied pages.
- **Open-ended authoring** — Run `Try-Extensions.cmd --agent` or double-click [Try-Extensions-With-Agent.cmd](../../Try-Extensions-With-Agent.cmd). Select a tool-capable provider in Ternlet. If the launcher inherits an OpenAI API key it selects Direct API with GPT-4.1 on first launch. Otherwise use the normal provider controls. The new profile does not copy saved keys or conversations. Sending a prompt can use provider credentials, page content and billable tokens. The browser has ordinary network access in this mode.

### Five minutes on Havnhus

For a quick full-page demo, start on a fresh home tab and send **reader**. The script creates Property Advisor, changes a test value, then moves the running preview across the tab. Check **Show original**, **Show extension** and **Side panel**. After **Review → Keep extension**, choose **Full page → Use by default** and reload. For the longer walkthrough, start in a fresh conversation.

1. On the first home, send **property** in the agent composer. Watch the agent inspect the listing, create a preview and exercise it. Adjust the sliders. This first preview uses fictional sample values.
2. Select **Review**. Check the site, page fields, local storage and optional agent prompt permission. Choose **Try with access** for a temporary connection. Save the home. Select **Review** again and **Keep extension** to install it. The panel now occupies the full dock. The first connected trial's saved data follows it into the first installation.
3. Switch to the next home tab. Save it too. Open **Shortlist**, adjust the financing on **Estimate**, then compare again. The fixture and figures are illustrative. The estimate omits taxes, insurance and fees.
4. Choose the pencil in the panel header, append **renovation** to the prepared request and send. Review the revised preview. Choose **Update**. The original shortlist reappears after installation. Drafts have their own temporary storage.
5. Scroll the listing to **Simulate a price drop**, then choose **Change listing layout**. When the panel reports the missing price, choose **Ask agent to repair**, append **repair** and send. Review and update. The new reader recognizes both layouts.
6. Close the browser. Run the same launcher and open **PA** beside the plug icon on a home tab. Your shortlist and settings are local. No conversation is necessary.

The [first preview](screenshots/final-preview.png) uses a sample called *Sample courtyard*. Once connected, the panel uses the visible listing. [Compare your saved homes](screenshots/shortlist.png) or ask the panel to [prepare a message](screenshots/draft-prompt.png). You can inspect and edit that message before sending it.

### Write your own request

Use the open-ended profile for these prompts. Send one at a time. If your provider asks for access, review the target and requested operation.

> Build an interactive side panel for this property website. Show me the price per square metre including renovation costs I can adjust with a slider. Use an illustrative sample while disconnected. Test the slider and leave it in preview.

> Make it a companion for all the homes on this site. Add an adjustable down payment, interest rate and mortgage term, show the monthly loan payment and owner expenses separately, and let me save homes to compare later. Label assumptions clearly. Test on a second fictional listing.

> Add renovation costs and a financing chart to this version. Show the total price per square metre for each saved property. Keep my saved data compatible.

> Turn the comparison we just made into an extension. Let me filter and sort it. Keep private details out of the source and leave it in preview.

### Other examples

**Workspaces** — Send **workspace**. Review and keep it. Filter open tabs by title or site. Select the pages to save, enter a workspace name, and click **Save**. Choose a saved row to revisit the page. Close a tab, then restore it from **Saved**. Ternlet shows the addresses before opening them. Try **WO**, a page's context menu or **Ctrl+K** and search for *Organize tabs*. Saved links omit query strings and fragments.

![Workspaces in the browser](screenshots/workspaces.png)

**Studio Finishes** — This checkout can serve a built copy of Kinetic Studio from `target/kinetic-studio/dist`. A separate checkout can pass `--studio "C:\path\to\dist"` to the launcher. The source distribution does not bundle Studio. In the demo's Studio tab, start a disposable model from **Examples**, choose Atlas, pause playback and select a part. Send **studio**. Review the four tools and keep the panel. Sync to the selection, pick a finish, review the proposed change and allow it once. Try framing the part or adjusting the explosion view. If the selection or revision has changed, sync again. Use only a scratch model.

![Studio Finishes editing a real model](screenshots/studio.png)

**Canvas** — On the Canvas tab, open a model such as *The Island Line* and use its own **Install** control to place it in the sidebar. Open the plug icon, scroll to **Canvas apps** and open the model. Change the fare slider. **Apps & access** takes you to Canvas's existing installation and connection controls.

![The Island Line in the sidebar](screenshots/canvas-island.png)

## Find, edit and manage

- The plug icon opens **Extensions**. Choose **Create extension**, or use **Build a side panel…** from an empty conversation. If a conversation already contains something useful, choose **Make this an extension**. These prepare editable prompts. You decide when to send.
- A matching site can have several companions. The toolbar shows up to two shortcuts. The manager lists all of them. A companion follows the active matching tab. Switching away hides it. InPrivate tabs do not run extensions.
- Drag the dock edge to resize. In the header choose **Show agent** to work on the page and converse at once, **Use full panel** to hide the conversation or **Close extension** to stop the panel.
- Open **Manage extension** using the ellipsis. **Edit with agent** selects the source for this conversation. Use **Review access** for a changed connection. **Disable** suspends availability, **Revoke access** clears the grant, and **Version history** lets you review an earlier version before restoring it. The version number tracks the source revision, so numbers can skip.
- **Duplicate** starts a separate draft with no data or grants. **Remove** lets you retain or erase local data. Use **Manage data** on a retained entry to export a private copy or erase it. Data backups are JSON for your records.
- To move a design, choose **Source** then **Export JSON**. Check the source before sharing. The package excludes the browser's data store, provider configuration, permission grants and saved site scripts. **Import** always creates a new, unconnected draft. The launcher writes the three examples with the right local site address to the packages folder printed in its console.

See the [SDK](sdk.md), [authoring guide](agent.md), [architecture](architecture.md), [permissions and limitations](security.md) and [verification record](verification.md).
