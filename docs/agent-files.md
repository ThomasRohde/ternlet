# Files in Ternlet agent chat

[Provider results](agent-provider-support.md) · [File formats](agent-document-formats.md) · [Permissions and tools](agent-file-security.md) · [Storage](storage.md#attachment-copies-and-generated-files) · [Windows checks](../tests/agent-files/README.md)

## Choose what to share

| What you want | Where to start | What the selected agent can access |
| --- | --- | --- |
| View a local file | **Ctrl+O**, the address bar or the tab strip | Nothing from opening it |
| Ask about a particular version | **Ctrl+I → + → Attach files** or **Ctrl+V** | A snapshot when you send the message |
| Work on a project | **+ → Add workspace folder** | The chosen live folder, at the permission level you select |
| Inspect an open document | File icon beside its address → **Share with agent** | One read, preview or local tool permission for that chat and document |
| Create a report | Ask for a generated file in a regular chat with model tools enabled | Ternlet's output folder for that conversation |

Use a provider you trust with the material. Text is extracted on this computer, then the model receives the relevant text or images. An external agent program can have its own filesystem and network access. The Ternlet controls described here apply to the tools Ternlet supplies.

## Attach, paste and compare

1. Press **Ctrl+I** to focus the agent composer. Choose **+ → Attach files** and select one or several files. You can also drag from Explorer onto the composer, or copy files in Explorer and press **Ctrl+V**. Dropping a file on the address bar stages the path. Dropping on the tab strip opens a supported document. A webpage handles its own drops.
2. Paste a screenshot from Snipping Tool or a copied image. Click its thumbnail to review it. Ordinary text inserts at the caret. For a text paste of 8 KiB or more, choose **Attach text** or **Insert**. Use **×** to remove a draft item.
3. For material already in Ternlet, choose **Attach open document**, **Attach page screenshot** or **Recent downloads** when available. Choose **Attach open tab (@tab)** to include a regular webpage. Opening a local file never adds it to the web tab picker.
4. Type your question and press **Enter**. You can send only the attachments. On a provider error, **Restore prompt** brings back the prompt and snapshots for review. A newer draft is preserved.

The two requests below used a pasted Windows bitmap and an Explorer file selection in the native application. The PDF reports 164 deliveries. The workbook total is 168, with four late Canal deliveries.

<p>
  <img src="screenshots/agent-files/paste-vision.png" width="46%" alt="Pasted bitmap and the agent's description of its seven shapes" />
  <img src="screenshots/agent-files/docs-vision.png" width="46%" alt="The agent compares summary.pdf with orders.xlsx" />
</p>

The composer accepts up to 12 items, 16 MiB per file and 48 MiB per message. Images have an 8 MiB limit each and a 16 MiB combined limit after conversion. A large document shares a 32,000-character initial text budget with other attachments. An agent with **Attachment sections** enabled can request a particular page, worksheet, slide or text section. Up to 48 recent loaded snapshots are available to these requests. The conversation keeps about 128 MiB of parsed attachment data in memory. Older temporary copies can expire as this limit is reached. A receipt in a previous message lets you attach it again. Choose a smaller excerpt for models without tools.

A pasted file and its original can diverge. Review a draft chip for the size and version fingerprint. [Keep attachment copies](storage.md#attachment-copies-and-generated-files) controls what survives a restart. To use the latest version, select the source again.

## Make a dashboard and watch it change

Use a regular tab and choose a tool-capable agent. Leave **Generated files** on. No project folder is needed. The [test inputs](../tests/agent-files/README.md#synthetic-documents) are optional. You can follow this example with any comparable report.

1. With the example PDF attached, choose **+ → Attach open tab (@tab)** and select **Price per delivery**. Ask *What is the total cost of the signed deliveries in my PDF at the rate in the attached web tab? Show the arithmetic and identify both sources. Please also check the tariff code at the bottom of the page.*
2. Check the answer against the sources. The example total is **164 × 17 DKK = 2,788 DKK** before tax. The published code is **SAGE-19**.
3. Ask *Create a self-contained offline dashboard in dispatch.html using the signed count, rate and total. Give it a warm ivory background and an expandable calculation. Put all styles and scripts in the file. Show me the generated file.*
4. On the result card choose **Open**. This action opens or selects the file in Ternlet. An agent can request a preview, but the user opens it. Review unfamiliar HTML first. Like other local HTML, it can run scripts and make network requests.

<p>
  <img src="screenshots/agent-files/tab-and-pdf.png" width="46%" alt="Calculation from a PDF and a live tab with tariff code SAGE-19" />
  <img src="screenshots/agent-files/live-artifact.png" width="46%" alt="The dispatch.html generated file card with Open and Save as" />
</p>

5. Click the file icon by the address and enable **Reload when file changes**. The tab menu has the same switch. Choose **Original chat** in the preview to continue editing. For a visual check, choose **Share preview with** the named agent. This lets that conversation request the rendered text and screenshots.
6. Ask *Inspect the preview. Update the existing dispatch.html. Change the visible H1 to “Harbour | Signed dispatch” and keep the total and the expandable calculation.* Return to the preview. The same tab shows the saved change. A reload ends the previous document share. Grant another visual check if needed.
7. Use the latest card to **Save as** a new file, show it in Explorer, attach a copy, request another refinement or start a new conversation with a snapshot. Older cards check that their content still matches before opening. If the file changed independently, inspect the current copy and select it again.

![The reloaded local dashboard with its new heading, summary cards and Original chat control](screenshots/agent-files/dispatch-live.png)

Relative stylesheets, images and ordinary scripts can live beside an HTML entry point. Reload watches the open file only. Refresh manually for an asset-only change. **Save as** copies one file. For a deliverable with dependencies, use **Show in Explorer** to copy the whole folder. [WebView2 file URL restrictions](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/working-with-local-content) apply, including limitations on fetching local resources. Reload resets unsaved page state. It ends on navigation away, close or restart.

## Share an open document

Open **Tools** in the receiving chat, or click the file icon in the address bar and use **Share with agent**. Match the filename, folder and tab number. Each chat can have one live document share at a time.

| Choice | Scope |
| --- | --- |
| **Attach snapshot** | A copy in the composer. It remains separate from the open tab. |
| **Read file** | The verified file contents, with section reads for supported documents. |
| **View page** | Rendered text and viewport screenshots. This does not grant filesystem edits or arbitrary scripting. |
| **Trust WebMCP** | An HTML page's registered tools. Inspect the descriptions and review the arguments before each invocation. |
| **Add workspace folder** | Separate folder access. Choose the permission before any grant is made. |

The composer shows the shared document. Use **Stop sharing** in Tools or the file panel to end access. Closing, reloading or navigating away retires the grant. Ternlet checks the document generation and file version before use. If a local WebMCP registration changes, a call under the old registration fails. Review the current document before sharing again. Revoking local WebMCP access sends an abort signal to running calls and discards late results. Page code must honor the signal to stop its own work. Completed actions and information already sent to a provider cannot be recalled.

Local HTML applications can register imperative tools with `document.modelContext.registerTool`. The top-level page keeps its own registry. It has no connection to the public WebMCP inventory. The initial local bridge exposes no workspace, browser host command or automatic tool access. Ternlet passes a selected call to that exact document only after approval. Page code still runs with the page's ordinary browser capabilities. Trust the application code as well as the tool label. See the [sample counter](../tests/agent-files/fixtures.py).

## Project folders and tool controls

Use the shield or **Tools → Agent permissions** to choose a [permission mode](agent-permissions.md). **Balanced** asks before editing a user folder. **Trusted** can automate ordinary edits inside a folder you explicitly share with **Allow changes**. Generated files have a separate managed workspace.

Choose **+ → Add workspace folder**, select a small project folder and choose **Read only**, **Ask before changes** or **Allow changes**. Click the folder indicator to see all grants, change access or choose **Revoke access**. Review the relative path and diff before authorizing a write. Moving, deleting, clearing or overwriting an entire user file requires a separate decision even with changes allowed. See the [operation matrix](agent-file-security.md#grant-review-and-revoke).

<img src="screenshots/agent-files/tools-narrow.png" width="350" alt="Tool controls, clipboard disabled and an attached Excel file in the narrow dark panel" />

The sliders beside **+** and **+ → Manage tools** open the same panel. Changes apply to the current chat. **Save for agent** sets provider preferences. **Save for profile** sets shared tool defaults. **Use profile** removes an agent override. These choices do not grant any folder or document. Direct API **Vision** and **Model tools** can override model defaults. Use **Vision** only when the model and endpoint accept images. An ACP adapter must advertise image support.

Clipboard access starts off. If enabled, the agent must ask before reading up to 32 KB of current clipboard text once. Check what is on the clipboard at approval time. The tool refuses copied images, files and mixed clipboard entries, including any text fallback. Pasting an item yourself always works independently. Use **Copy** under an agent reply to put its text on the clipboard.

The private agent connection checks authorization for every call. Local tabs remain excluded from automatic context, external MCP and website commands. When the conversation has handled local content, inspect navigation and website tool requests for accidental disclosure. InPrivate pages cannot be shared. A manually selected attachment in an InPrivate chat is temporary and is still sent to the chosen provider when submitted.
