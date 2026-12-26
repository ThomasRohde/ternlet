{"title":"What’s new in Ternlet","summary":"Explore recent releases and jump into a guide for each change.","keywords":["release notes","version","changes","changelog","updates","improvements","latest","new features","upgrade","what's new","release history","updated","update","releases"],"related":["getting-started","browser/settings","agents/permissions","shortcuts"]}

Open **Settings → Software Updates** to see your running version and check for updates. These highlights cover recent releases. The handbook bundled with this copy of Ternlet describes the features you can use here.

## 1.27.2 · Antigravity 1.6.4 handoff & Turbo in the shield menu

[Antigravity](agents/providers#installed-agents) verified MCP handoff now continues working across `agy 1.x` updates (including `1.6.4`), so **Balanced** and **[YOLO](agents/trust#use-yolo-for-one-app-and-chat)** run website tools without repeated **Provider request** cards.

When Antigravity is selected, **Turbo (skip provider prompts)** is now also available right inside the [shield menu](agents/permissions#check-three-controls) under **Antigravity · This chat**, alongside the model menu.

## 1.27.1 · Page tool calls wait their turn

When an agent sends several page tool calls at once, each tab now runs them one after the other. Before, every call after the first failed. Learn [what happens to a waiting call](troubleshooting/websites#a-call-failed-or-timed-out) if the page or your access changes, and why two edits sent together can still conflict.

## 1.27.0 · Web search for Claude Code

[Claude Code](agents/providers#search-the-web-with-claude-code) can now search the web without using your tab. When it wants to fetch a page directly, a card shows the full address so you can choose **Allow once** or **Deny**. The card appears in every permission mode, including **YOLO**.

Claude Code still has no shell or file tools of its own. With `claude-agent-acp`, it also no longer loads MCP servers from your own Claude configuration.

## 1.26.7 · Antigravity 1.6.2 & Turbo mode

[Antigravity](agents/providers#installed-agents) now verifies `agy 1.6.2` HTTP MCP tool calls cleanly so Ternlet’s **Balanced** rules and **[YOLO](agents/trust#use-yolo-for-one-app-and-chat)** shield work without duplicate provider approval cards.

To skip Antigravity’s own provider-side prompts for the current chat, open the model menu and choose **Provider permissions · This chat → Turbo (skip provider prompts)**. Turbo reconnects `agy acp` with `--dangerously-skip-permissions`, appears as a warning indicator in the composer while active, and resets when you start a new chat or switch providers. Ternlet’s [permission shield](agents/permissions) still checks browser and website tools separately.

## 1.26.6 · Favorites tooltips

After selecting a tab, you can move straight across the [favorites bar](browser/favorites#keep-bookmarks-on-the-bar) into the page without leaving a tooltip behind.

## 1.26.5 · New Claude models

With `claude-agent-acp` installed, the [Claude Code agent](agents/providers#installed-agents) now runs your installed Claude Code instead of the adapter’s older copy. Models your version supports, such as Opus 5.6, appear in the model menu. If a new model is missing, update Claude Code and reconnect.

For a [direct Claude connection](agents/providers#connect-directly-to-a-model), **Use Claude** now fills in Opus 5.6. Models you already saved stay as they are. Chats also keep going when a page’s tools change partway through a turn, for example after navigation.

## 1.26.4 · Read stories beside the discussion

The [HN · Story Reader](extensions#read-the-main-article) extension opens public article text beside the Hacker News feed. Switch between **Story** and **Discussion**, adjust text size or choose **Focus**. For a page that needs a sign-in or scripts, choose **Open original**.

The browser update leaves your existing extensions alone. If you already have the Hacker News feed and comment scripts, import **HN-Reader.json** from this release on Hacker News. Otherwise use the separate reader bundle from the release. Review **Read linked public articles** before keeping the new reader.

## 1.26.3 · One trust menu for agents and site extensions

Choose [Do not trust, Balanced or YOLO](agents/permissions) from the shield beside **Send** or in an installed site extension. **Do not trust** asks before each tool call and pauses auto-load. **Balanced** uses your saved approvals. **YOLO** lets the agent and installed extensions use eligible tools and saved read scripts for the current site and chat. They can send local data or delete work. Choose **Balanced** to stop.

On a supported reader request, **YOLO** also opens the waiting article. To [remember article reads](extensions#read-the-main-article) in Balanced, choose **Always allow…** and review the new script. Your feed and auto-load settings stay the same.

## 1.26.2 · Load stories automatically

In an installed Hacker News reader, you can now open the feed and switch between discussions without approving each story. Choose **Load stories → Trust reads… → Show scripts**. Check the website and both scripts. Saved JavaScript runs as you on the site and could make changes.

Choose [Trust & auto-load](extensions#load-stories-automatically) to fetch stories whenever the reader opens, or **Trust reads** to load the feed yourself. To open the reader on every visit, also choose **Full page → Use by default**.

Trust applies to the reviewed scripts and this version of the extension in your profile. In [Manage extension](extensions/manage#control-trusted-reads), choose **Turn off auto-load** to keep trust or **Stop trusting** to bring back prompts.

## 1.26.1 · Fewer repeat approvals

When a trusted app keeps asking **Send arguments**, the conversation has handled local information. Choose [Always · chat](agents/reviews#send-arguments-after-handling-local-information) to let this agent share future arguments with one tool for the same kind of action. For ordinary website reads or edits, **Always** saves the permission across sessions.

To run current website tools across follow-up prompts, choose [YOLO](agents/trust#use-yolo-for-one-app-and-chat) on the shield or an eligible review. These tools can share local information, delete data or publish changes. Choose **Balanced** or **Do not trust** to stop.

## 1.26.0 · Full-page site extensions

Give your existing site extension [the whole tab](extensions#fill-the-tab-with-a-site-extension). For example, a Hacker News reader can show the story list on the left and the selected discussion on the right. Visit the site and choose **Extensions → Full page** beside the extension. **Show original** reveals the website, and **Side panel** puts the reader beside it again.

An agent can [switch the view for this visit](extensions/build#verify-the-draft). Only you can choose **Use by default** to open an installed extension automatically on matching pages in this profile. The extension keeps its existing permissions. [Change the default site view](extensions/manage#change-the-default-site-view).

## 1.25.0 · Built-in Help

Choose **?** on the toolbar, select **Explore Ternlet Help** on New Tab or type `ternlet://help`. Press `F1` for the current task. Search the handbook offline or find a guide in the [Command Palette](browser/command-palette). Save a guide to Favorites to keep the steps handy.

[Ask Ternlet](getting-started#ask-ternlet) sends a question and matching guides to your selected provider when you choose **Send question**. Follow the links in the answer to check the instructions. InPrivate keeps offline Help available and disables Ask.

## 1.24.0 · Build your own extensions

Turn a regular website into a workspace with a panel you design in conversation. [Build a reading list](extensions/build), try it with sample data, then review what it can access before keeping it. [Manage extensions](extensions/manage) from the plug icon. Installed Canvas apps also appear there.

The updated Canvas reading list example saves a book using its title ID. Existing copies keep their original commands. Start a fresh copy from the [examples](canvas/examples) to use the update.

## 1.23.2 · Fullscreen and window placement

Video and `F11` now use the entire display, including the space normally occupied by the agent panel. Each profile remembers its display, window position and maximized state. [Try fullscreen](browser/fullscreen).

In trusted modeling apps, routine edits such as bevels and radial patterns can run without an extra approval. Ternlet still checks every command in the batch. [Review application trust](agents/trust).

## 1.23.1 · Smoother long replies

Typing stays responsive with **Page tools** open. Long agent replies take less work to display as they arrive, so you can scroll back or work on another draft. [Return to a conversation](agents/conversations).

## 1.23.0 · More control over approvals

Use the shield beside the message box to choose [how tools run](agents/permissions). You can review recent decisions, revoke saved rules or allow eligible edits for just one task.

## 1.22.1 · Local files and agent attachments

Open a local file with `Ctrl+O`, reload it on save, attach a screenshot or share a project folder. Agents can also create a deliverable in their own output folder. [Make a live HTML preview](agents/generated-files).

## 1.21.0 · Light and dark Canvas designs

Save independent palettes for the two appearances. Choose **Auto** to follow the browser. [Design for light and dark](canvas/editing#design-for-light-and-dark).

## 1.20 · Canvas previews and Home

Hide templates with **Customize Home** and capture saved canvas content through an agent. In 1.20.1, **Browser Designer** can preview a settings change with read-only access. [Explore the designs](canvas/examples).

## 1.19.0 · Parallel Agents

Give each tab its own conversation and draft. Use `Ctrl+Shift+K` to review progress, stop a task or respond to a waiting request. [Run two agents](agents/parallel-agents).

## 1.18.0 · Tabs and favorites

Search open and recently closed tabs with `Ctrl+Shift+A`. Press `Ctrl+D` to organize a favorite without leaving the current page. [Find and organize tabs](browser/tabs).

## 1.16 and 1.17 · Canvas in the browser

The built-in editor brought installable start pages, dashboards and sidebars. The next release added a way to open a saved web canvas as an editable built-in copy. [Move a canvas into Ternlet](canvas/sharing).
