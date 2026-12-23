{"title":"What can my agent see?","summary":"Understand what happens when you browse a page, attach a file or share a folder.","keywords":["data","privacy","private tab","InPrivate","permissions","page access","provider","files","browser context","offline Help","question privacy","handbook access"],"related":["agents/tab-context","agents/permissions","agents/documents","privacy/storage"]}

Before you send a prompt, check the selected agent, the tab where you’re working and the items attached to the message. An agent may send content it reads to the model provider.

## Pages and tabs

With **Active Tab Only**, an embedded agent can work with the regular tab where you sent the message and regular tabs you explicitly attach. Depending on enabled tools, that can include visible text, selections, links and screenshots. Switching to another tab leaves the task on its original target.

With **All Tabs (Namespaced)**, an agent can explicitly address other regular tabs. External browser clients follow the selected page under the applicable access policy.

## Searching Help and asking a question

Reading a guide or using Help search stays on your computer. An embedded agent can [look up the installed handbook](agents/prompts#ask-about-ternlet) through read-only tools. The Help tab itself stays out of browser tool access and the tab picker.

Choosing **Send question** in [Ask Ternlet](getting-started#ask-ternlet) sends the question and matching handbook material to the displayed provider in a separate session. Ternlet leaves your other tabs, chat history and attachments out of that request. Check any personal details you typed into the question.

## Files and folders

- **Open a local file** with `Ctrl+O` to view it privately from automatic agent access.
- **Attach a copy** to send a snapshot when you send the message. Later edits to the source won’t change that copy.
- **Share an open document** to grant a particular conversation access to selected capabilities on the live page.
- **Add a workspace folder** to let a chat work with files there at the access level you choose.

After handling local information, a chat normally asks before sending arguments to websites, including trusted apps. [Always · chat](agents/reviews) and [YOLO](agents/trust) can send data from this chat, including information shared later, without another prompt. Start a fresh chat for unrelated work.

## Web search with Claude Code

Claude Code can [search the web](agents/providers#search-the-web-with-claude-code) without asking, including after it reads a page or file. The query goes to Anthropic. Ternlet tells the agent to keep page and file content out of queries unless you ask for it, but does not check them. A direct page fetch always asks you first and shows the address.

## Extension panels

When you ask an agent to [build an extension](extensions/build), it can inspect the page through its permitted browser tools. **Edit with agent** lets the selected conversation inspect the extension’s source. The authoring tool can test a disconnected draft without reading the installed panel’s saved data.

[Review the panel’s access](extensions/manage#pause-or-revoke-access) separately. An extension can offer to put a draft in the agent’s message box. You decide whether to send it.

With [Read linked public articles](extensions#read-the-main-article), a connected reader can request text from publishers linked on the current page. These requests go directly to publishers without your browser cookies or a proxy. Publishers see the requested URL and your IP address. Opening the original in a regular tab uses your usual browser session.

[Trusted reads](extensions#load-stories-automatically) let an installed extension run reviewed scripts on a matching site. [YOLO](agents/trust) also permits the agent and installed extensions to run eligible saved read scripts in this tab. Scripts can send data or change the site. Select **Do not trust** to pause automatic calls. **Manage extension → Stop trusting** removes saved read approvals. Exports omit them.

## Private browsing

InPrivate tabs stay out of automatic page access, regular session restore and saved chat history. Anything you deliberately type or attach in a private conversation still goes to the selected provider. Downloads and favorites you save can remain on the device.

> **Privacy** Ternlet’s controls govern tools it supplies. An external program may have its own access to the network, files and other services. Review the provider’s settings before sharing sensitive material.

For a smaller scope, open **Tools** in the agent panel to disable unneeded capabilities. Use the shield to [review or revoke permissions](agents/trust).
