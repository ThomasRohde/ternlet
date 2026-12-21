{"title":"Supported file formats","summary":"Check which documents open in a tab and what a chat can read from an attachment.","keywords":["supported extensions","Office","Word","Excel","PowerPoint","DOCX","XLSX","PPTX","PDF","CSV","image","PNG","JPEG","Markdown"],"related":["browser/local-files","agents/attachments","agents/documents","troubleshooting/files"]}

Use `Ctrl+O` to display a supported local document in a tab. Use **+ → Attach files…** in chat to send a snapshot. These two features accept different formats.

## Documents you can attach

- **PDF** supplies text one page at a time. Columns and tables may read in a different order from the layout. A scan without selectable text may need a separate image.
- **Word (.docx)** supplies body text, headings and tables. Headers, footers, comments and deleted revisions stay outside that view.
- **Excel (.xlsx)** supplies worksheets, populated cells, formulas and saved results. Check hidden sheets before sharing. The reader does not recalculate formulas.
- **PowerPoint (.pptx)** supplies slide text and table cells. Speaker notes and details in graphics are outside this view.

An attachment leaves the source unchanged. To share the visual layout of a chart or slide, attach a screenshot as well.

## Text, data and images

Text attachments include plain text, Markdown, many source files, CSV, TSV, JSON, XML, YAML and TOML. HTML and SVG attachments supply source text. For a rendered view, [share an open document](agents/documents).

A compatible model can inspect a still image from PNG, JPEG, JFIF, WebP, BMP, GIF or ICO. Convert AVIF to PNG or JPEG before attaching.

> **Tip** If a file is too large, send a smaller excerpt or a specific worksheet. See [attachment limits](troubleshooting/files#check-the-size).
