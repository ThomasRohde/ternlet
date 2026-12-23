{"title":"Find missing website tools","summary":"Check whether the site is ready, refresh an agent’s tool list and investigate a failed call.","keywords":["missing WebMCP","native tools","rescan","stale","tool list","website compatibility","connection","timeout","loading","another tool is still running","at the same time","conflict"],"related":["webmcp/page-tools","webmcp/playground","webmcp/custom-tools","troubleshooting/diagnostics"]}

Press `Ctrl+Shift+I` on the target tab. A site can support ordinary browsing without offering any WebMCP tools. A blank list for one website can be expected.

## The page has no tools

1. Check that you opened the site in the intended regular tab. Let the page finish loading and select the right project.
2. Look for an on-page **Site tools** control. Some sites publish tools only after you grant access there. Reloading or switching projects can end that grant.
3. Check **WebMCP** under the site icon beside the address. Check the agent’s **Tools** choices and site blocks separately.
4. Open the [Playground](webmcp/playground) to compare. For missing form tools, check the **Declarative `<form toolname>` scanner** option in **Settings → WebMCP Engine & Permissions**.

## Ternlet sees the tools but the agent doesn’t

Choose **Rescan Page WebMCP Tools** in `Ctrl+K`. This refreshes discovery without reloading the site. Ask an external client to refresh its inventory too. Check whether **Use custom** selected a saved tool set when you expected native tools.

## A call failed or timed out

Read the result and **Trace**. For arrays and objects, inspect the **JSON** arguments and make sure they contain actual arrays and objects. After a timeout, check the destination for completed changes before retrying.

A tab runs one page tool at a time. When an agent sends several calls together, the others wait and then run in order. A call that needs your approval joins the line when you approve it. **Trace** shows **WAIT** for each one. If the page, a tool or your access changes first, a waiting call is refused and the agent is told that it did not run.

Two edits sent together can still conflict. Some sites, such as Kinetic Studio, refuse an edit that was based on an older version of the project. Ask the agent to make dependent edits one at a time or in one batch.

## The page itself won’t load

Check the address and the connection report under the site icon. Try another familiar page to narrow down a connection problem. Save any work before pressing `Ctrl+R`. Capture the precise message if you need to report it.

## My default extension didn’t open

Wait for the matching page and its site tools to finish loading. Close any other preview or access review. Choose **Extensions → Manage** and check whether the extension is enabled and still has access. A changed tool may need a new review. Ternlet keeps the website visible when it cannot verify the saved access. After an update, [choose the default again](extensions/manage#change-the-default-site-view).

## I can see the discussion but the story is missing

Refresh the listing and select the headline again. A [linked article reader](extensions#read-the-main-article) needs public HTTPS text. If a page relies on a login, scripts or a format such as PDF, choose **Open original**. Older readers using website scripts may also be unable to read another site. Granting YOLO won’t change what the website can load.
