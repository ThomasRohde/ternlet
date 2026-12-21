{"title":"What is WebMCP?","summary":"See how a page can offer actions directly to Ternlet and the agents you choose.","keywords":["WebMCP","model context protocol","page tools","native site tools","inspector","web tools","skill","what is WebMCP","native tools","browser tools","forms","web mcp"],"related":["webmcp/playground","webmcp/page-tools","webmcp/custom-tools","webmcp/external-agents"]}

Imagine a shop with a product catalog. An agent could read the visible product descriptions. With WebMCP, the shop can also offer a **filter products** tool with fields for category and maximum price. Ternlet can show those fields to you and make the tool available to an agent.

## See what a page offers

1. Open a regular website and press `Ctrl+Shift+I` for **Page tools**.
2. Read a tool’s name, description and expected inputs. Some sites ask you to enable tools on the page first.
3. For a known example, open the Playground and try [filtering a sample catalog](webmcp/playground).

[Open the Playground](action:playground)

## Where tools come from

- A website can register a tool in its own code using `document.modelContext.registerTool`. A marked HTML form can also expose an action. These are native site tools.
- Ternlet supplies general tools for tasks such as reading a page, extracting links or viewing a screenshot, even if a site offers no WebMCP tools.
- You can review and save a [custom tool](webmcp/custom-tools) for a repeated task on a site.

## Who decides what runs?

You can run a tool yourself from **Page tools**. When an agent requests a tool, Ternlet applies the conversation’s access and [permission rules](agents/permissions). The site can also ask for confirmation on the page.

> **Tip** A tool name and description come from its author. Check the target site and arguments before making a change.
