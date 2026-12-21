{"title":"Attach files and paste images","summary":"Send a snapshot of a document, screenshot or text passage with a question.","keywords":["attachment","PDF","Excel","Word","slides","paste","image","screenshot","clipboard","snapshot","Ctrl+V","share a PDF","attach","files","attachments"],"related":["agents/documents","agents/folders","reference/file-formats","troubleshooting/files"]}

An attachment captures one version. If you update the source later, attach it again to send the latest version. A snapshot leaves the rest of the folder private.

## Build a message

1. Press `Ctrl+I` and choose **+ → Attach files…**. You can also drag from Explorer onto the message box, or copy files in Explorer and press `Ctrl+V` there.
2. Paste a screenshot from Snipping Tool. Select its thumbnail to review it. For a long text paste, choose **Attach text** or **Insert**.
3. Check each item. Remove anything extra with **×**. Type your question and press `Enter`.

```prompt
Compare the total in the PDF with the workbook. Identify the PDF page, worksheet and cells you used. If the figures disagree, show the difference and say what you still need to establish why.
```

## Check what gets sent

Ternlet extracts document text on your computer. The selected provider can receive that text or image data. Check for hidden sheets, formulas and private details. For long documents, enable **Attachment sections** in **Tools** so a capable agent can request more pages or sheets.

Pasting yourself works independently of the agent’s clipboard tool. That tool starts off and requires a separate decision to read current clipboard text.

## Keep or remove copies

In a regular conversation, **Tools → Keep attachment copies** controls whether snapshots survive a restart. Turning it off asks before removing saved copies. Temporary attachments may need to be attached again.

If the upload is too large or the model refuses the image, see [Fix a file or attachment problem](troubleshooting/files).
