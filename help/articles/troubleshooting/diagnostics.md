{"title":"Collect a useful problem report","summary":"Record the version, steps and visible result while keeping personal data out of your report.","keywords":["bug report","support","diagnostics","reproduce","version number","logs","trace","export","screenshot","error message"],"related":["troubleshooting","browser/settings","webmcp/page-tools","privacy/storage"]}

A useful report starts with a short sequence someone else can repeat. Describe the smallest example you can reproduce. Use a public sample page or invented data when possible.

## Record the essentials

1. Open **Settings → Software Updates** and note the running Ternlet version. Include your Windows version and whether the problem appeared after an update.
2. Describe where you started, the controls or shortcuts you used and the result you expected.
3. Write down what actually happened, including the exact error text after removing private details. Mention whether the issue occurs every time.
4. For agent problems, include the provider, model, task state and whether a review appeared. Leave out credentials, chat content and private addresses.

## Include evidence for a page tool

Open **Page tools** and check **Trace**. On a regular web tab, use **MD** or **JSON** to export a conformance report. Note the save location shown by Ternlet. Reports are unavailable for local and InPrivate tabs.

Try the same basic interaction in the [Playground](webmcp/playground). Whether that works helps distinguish a single website’s behavior from a broader tools problem.

## Review before sharing

Crop screenshots to the relevant controls. Inspect reports for page addresses, personal information, arguments and results. Remove anything unrelated to the issue. Keep full profile folders, backups and connection details private.

If you send a report, use a copy containing only the information you intend others to see.
