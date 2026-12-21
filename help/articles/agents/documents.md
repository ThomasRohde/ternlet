{"title":"Share an open document","summary":"Choose whether a chat can read a file, inspect a rendered page or use a local application’s tools.","keywords":["share with agent","open document","snapshot","read file","view page","trust WebMCP","preview","stop sharing","share a PDF","local document","live preview","PDF","share file"],"related":["browser/local-files","agents/attachments","agents/generated-files","agents/folders"]}

Viewing a local file in Ternlet gives an agent no automatic access to it. To request feedback on a report, you can share its text. For feedback on the layout, let the agent see the rendered page.

Even when you share a local HTML file, it remains a document tab. [Full-page site extensions](extensions#fill-the-tab-with-a-site-extension) only open on matching websites.

## Choose a document

1. Open a supported file with `Ctrl+O`.
2. Select the file icon beside the address and choose **Share with agent**, or open **Tools** in the receiving chat.
3. Match the filename, folder, tab number and conversation. Choose the narrowest option that fits the question.

## Choose what to share

- **Attach snapshot** adds a fixed copy to the message box. Review it before sending.
- **Read file** gives the chat access to file contents, including sections for supported documents.
- **View page** allows rendered text and screenshots of the visible area. It grants no file edits.
- **Trust WebMCP** lets a local HTML application offer its registered tools. Each proposed call requires your approval. Check its arguments and trust the page code before proceeding.

For an HTML report, try **View page** and ask:

```prompt
Look at the report as it appears in the current window. Are any labels cut off, hard to read or overlapping? Describe each problem and where you saw it.
```

## End access

A chat can have one live document share at a time. Choose **Stop sharing** in Tools or the file panel. Closing, reloading or navigating away also ends access. Check the new version before sharing again.

> **Privacy** Stopping access prevents further requests through this share. It cannot recall information already sent to a provider.
