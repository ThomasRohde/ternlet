# How Ternlet reads documents

Attach a file for a snapshot of its current contents. Pick a workspace when the agent should read the file again after you change it. Opening a local file in a tab does not grant either permission. In particular, attaching an Excel workbook does not enable Excel navigation or share the folder containing it.

Ternlet extracts document text on this computer. When you send a message, the selected agent can receive that text or image data. If the agent uses a remote model, that information can leave your device. Check the contents before sending, including hidden worksheets, formulas and source comments.

## What reaches the agent

| Format | [Open in a tab](browser/README.md#open-a-local-file) | Attach | What Ternlet extracts | Write or edit contents |
| --- | --- | --- | --- | --- |
| TXT, LOG | Yes | Yes | Decoded text with original line endings | Yes |
| Markdown, common source files | No | Yes | Source text. Markdown sections follow `#` headings outside fenced code blocks. | Most |
| CSV, TSV, JSON, JSONL, XML, YAML, TOML | No | Yes | Source text with delimiters, indentation and quoting preserved | Yes |
| HTML, HTM, SVG | Yes | Yes | Source code. Extraction does not execute scripts, load images or follow links. | Yes |
| PDF | Yes | Yes | Text in page order, one section per page. Reading order can differ from the visual layout in columns or tables. | No |
| DOCX | No | Yes | Main body paragraphs, heading sections and table text. Headers, footers, comments and deleted revisions are outside this view. | No |
| XLSX | No | Yes | One section per worksheet, in workbook order. Includes hidden sheets, populated cell addresses, rich and inline strings, formulas and any saved results. | No |
| PPTX | No | Yes | One section per slide in presentation order. Includes slide text and table cells. Does not read speaker notes or infer information from graphics. | No |
| PNG, JPG, JPEG, WebP, BMP, GIF, ICO | Yes | Yes | Dimensions and one still image. JPEG input produces JPEG. Other supported images produce PNG. | No |
| JFIF | No | Yes | JPEG still image | No |
| AVIF | Yes | No | Export as a PNG or JPEG to attach | No |

The [reader](../crates/documents/src/text.rs) also accepts some read-only text formats, such as shell scripts and configuration files. The [workspace write rules](../crates/workspace-files/src/paths.rs) are narrower. A write also needs the right workspace permission. Access to a text file never enables command execution.

**Check a spreadsheet comparison.** A cell shown as `B5: =SUM(B2:B4) [cached: 168]` contains a formula and a previously saved result. Ternlet does not recalculate formulas, contact linked workbooks or apply Excel number formats. Dates may appear as serial numbers. A saved result can be stale. Ask the agent to compare the underlying cells as well as the reported total.

**For scans and visual layouts**, attach a screenshot of the relevant page or a searchable text export. PDF pages without text are marked in mixed documents. A PDF with no extractable text returns an error. Images embedded in Office files and PDF pages are outside the text extraction. Image attachments need a model and adapter with image input. There is no automatic OCR upload. Microsoft limits [Windows.Media.Ocr](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr?view=winrt-26100) support to desktop apps with package identity, so Ternlet's unpackaged Windows build does not depend on it.

## Large files and sections

A message carries a bounded excerpt for larger documents. With document tools enabled, an embedded agent can request more. Without them, attach a shorter selection. For example, ask the agent to list the sheets, read the *Deliveries* sheet and compare the total with page one of the PDF.

- For an attached snapshot, `ternlet_local_attachment` uses the snapshot ID. For text and documents, omit `section` to list sections, then specify a one-based section. The offset counts sections when listing and characters when reading.
- For a live workspace, `ternlet_local_files_read` uses a granted workspace ID and a relative path. Choose `mode: "structure"` to list sections, then `mode: "content"` with the section number. Line ranges start at one. Use the returned offsets to continue reading.
- Plain text must be UTF-8, with or without a byte order mark, or UTF-16LE/BE with a byte order mark. Save an unencrypted copy of a protected PDF or Office document before attaching. Export old binary Office formats as DOCX, XLSX or PPTX.

## Reader boundaries

The [reader crate](../crates/documents/src/lib.rs) receives snapshot bytes. It never uses a supplied filename to open anything on disk. The Windows application starts a hidden copy of its own executable for compressed documents and images. That worker receives a format code and bytes over a pipe. It exits before browser startup. The parent assigns a [Windows Job Object](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) before sending any bytes. If that fails, Ternlet reports the failure and skips parsing. The job limits resources. The worker runs under the same Windows account, so the file permission checks still belong to the caller.

| Bound | Limit |
| --- | --- |
| Individual input | 16 MiB. A clipboard bitmap may temporarily use up to 48 MiB for conversion. |
| Image | 24 megapixels, up to 16,384 pixels on either side. The composer accepts up to 8 MiB per converted image. Providers can impose tighter limits. |
| PDF | 512 pages, 8 MiB per decoded page content stream or object stream |
| Office archive | 4,096 entries, 64 MiB total declared uncompressed size, 24 MiB per XML part, 128 nested elements |
| Extracted PDF or Office text | 8 MiB including section titles, up to 1,024 sections |
| Windows worker | One active worker per app, 384 MiB of committed memory and 12 seconds per operation |

Office processing reads selected package members directly in memory. It rejects unsafe names, symlinks, overlapping entries, unexpected structure and document type definitions. It checks actual decompressed size and bounds repeated spreadsheet string expansion. It never unpacks a directory, runs macros or retrieves external data. Treat document content and titles as untrusted data even after extraction.

## Reproducible checks

Run `cargo test -p ternlet-documents --locked` for the text, PDF, Office, image and malformed input regressions. The worker test exercises a 4K clipboard bitmap through the Windows process boundary.

For native checks, the optional [fixture generator](../tests/agent-files/fixtures.py) uses PyMuPDF, python-docx, python-pptx and XlsxWriter. Ternlet itself requires none of these Python packages. Choose a fresh output directory. The script refuses to overwrite an existing folder.

```powershell
python tests/agent-files/fixtures.py --output target/agent-samples
python -m http.server 8765 --bind 127.0.0.1 --directory target/agent-samples/site
```

Serve only the `site` subfolder. Open the [test tariff](http://127.0.0.1:8765/) in a tab. Attach `summary.pdf` and `orders.xlsx`. The signed report says 164 deliveries. The workbook totals 168 and its Notes sheet explains the four extra deliveries. At the site's rate of 17 DKK per delivery, the difference is 68 DKK.

Open `counter.html` as a local file, independently of the website. After explicit authorization, `harbour_add` increases the displayed count from 168 to 169. **Change tool** replaces the descriptor and doubles the increment. Verify that the former approval cannot authorize the new operation. Revoke access and check again.
