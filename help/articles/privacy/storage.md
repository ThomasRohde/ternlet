{"title":"Find your profile data","summary":"Locate saved conversations, attachment copies and generated files, and prepare a backup.","keywords":["data folder","local app data","AppData","user profile","storage","backup","recover","retention","chats.json","artifacts","where are my files","generated files","saved files","profile folder","windows"],"related":["browser/profiles","agents/attachments","agents/generated-files","troubleshooting/diagnostics"]}

In Windows Explorer, enter `%LOCALAPPDATA%\Ternlet\Profiles` and choose your profile folder. Older installations can still use `%LOCALAPPDATA%\mcpbrowser\Profiles`. Check the active profile in Ternlet before looking for a specific file.

## What lives here?

- `settings.json` stores profile choices. `window.json` records window placement.
- `session.json` and `chats.json` connect regular tabs to conversations. Chat text can include drafts, page details and material quoted by you or the provider.
- `history.json` contains browsing history. `webview-userdata` contains browser data.
- `attachments` holds retained copies of files shared with chats. `artifacts` contains generated output grouped by session.
- `tools/sites` and `skills/sites` hold saved site tools and guidance.
- `extensions` holds extension source, versions and permissions. Its `data` folder holds saved values. The `preferences` folder stores your [default site views](extensions/manage#change-the-default-site-view) and [trusted reads](extensions/manage#control-trusted-reads). Exporting a design leaves those preferences behind.

> **Privacy** Treat the whole profile and any backups as private. Chat text is readable on disk. A backup can retain material you removed later.

## Keep a backup

1. Save your work and exit Ternlet to let pending writes finish.
2. Copy the full profile to a private location. Keep the matching session and chat files together.
3. Inspect copies if you need to investigate a problem. Files ending in `.bak` may preserve earlier data from migration or recovery.

## Manage retained files

Use **Tools → Keep attachment copies** in the relevant conversation to manage saved snapshots. Deleting a conversation leaves generated files in place. Use **Show in Explorer** on the file card to locate them. Keep a separate copy of anything you need in your own project folder.
