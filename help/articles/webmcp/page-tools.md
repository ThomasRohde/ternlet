{"title":"Inspect and run a page tool","summary":"Fill in a tool’s arguments, run it once and trace what happened on the page.","keywords":["Ctrl+Shift+I","inspector","Form","JSON","arguments","schema","trace","conformance","highlight","run"],"related":["webmcp/playground","webmcp/custom-tools","troubleshooting/websites","troubleshooting/diagnostics"]}

Press `Ctrl+Shift+I` on a regular web page. The **Page tools** drawer belongs to the selected tab. Drag its upper divider for more room or double-click the divider to maximize and restore it.

## Read the inputs

Select a tool and expand **Input schema** for its expected fields and types. For a tool supplied by an HTML form, **Highlight** scrolls to the corresponding form on the page. Enter any sensitive fields yourself on the site.

## Run a tool

1. Under **Arguments**, choose **Form** when available. Check required examples and preset values. Leave an optional field blank or choose **Unset** to omit it.
2. For a list, enter a JSON array such as `["red","blue"]`. For an object, enter the object itself, such as `{"enabled":true}`. An empty array, zero and false are explicit values.
3. Choose **JSON** to inspect the whole argument object or edit properties the form cannot represent.
4. Check the page and values again before selecting **Run**. Read the result below the button and check any visible effect on the page.

Unfinished Form and JSON drafts stay with the tab while you switch away. Closing it, replacing the document or changing the tool definition can discard the draft.

## Investigate a result

Open **Trace** to check registrations, calls and results. The **MD** and **JSON** controls export conformance reports. Review the content before sharing it.

> **Warning** A timeout can occur after a site has already applied a change. Check the page before running the action again.
