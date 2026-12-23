{"title":"Connect an external MCP client","summary":"Use Ternlet’s local browser connection from an editor or agent program on this computer.","keywords":["MCP","external agent","local bridge","streamable HTTP","endpoint","IDE","JSON","client","visible tab"],"related":["webmcp/playground","agents/tab-context","agents/reviews","troubleshooting/websites"]}

MCP is a way for an agent program to discover and call tools. Ternlet offers a local connection to the browser. Use it when you want to keep working in an external editor or agent application. Embedded agents already have their own connection.

## Connect a trusted client

1. Open **Settings → Agent Profiles & External MCP Bridge**.
2. Find **External Agent Bridge (Local MCP)**. Choose **URL** for a client that accepts a Streamable HTTP endpoint or **JSON** for a client that accepts the displayed configuration format.
3. Add it to the client’s MCP settings. Use the address from the Ternlet instance you want to work with. It can change when Ternlet restarts.
4. Enter `ternlet://playground` in a regular tab and keep that tab selected. Ask the client to list available tools. Look for `filter_products` on the [Playground](webmcp/playground).

[Open Settings](action:settings)

## Check the active page

External clients normally follow the visible tab. An embedded task stays with the tab where you sent it. With **All Tabs (Namespaced)** enabled, additional regular tabs can be addressed explicitly. InPrivate tabs, local files and built-in Help pages stay outside this connection.

After switching pages, refresh the client’s tool list. If the page registers tools late, use **Rescan Page WebMCP Tools** in `Ctrl+K`.

A client can send several page tool calls at once. Each tab runs them one at a time, in order. The time a call waits counts toward the client’s own timeout.

## Review a request

Check the target address and action on Ternlet’s review card. An external task belongs to the external client, so stop it there. Closing the Ternlet instance ends that browser connection.

> **Privacy** Keep the local connection details private. A connected client can receive page content and request browser actions.
