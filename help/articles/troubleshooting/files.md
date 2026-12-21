{"title":"Fix a file or attachment problem","summary":"Check file types, size limits, extraction quality, live permissions and automatic reload.","keywords":["attachment size limits","OCR","scanned PDF","image","unsupported file","network share","missing snapshot","auto reload","folder access"],"related":["reference/file-formats","browser/local-files","agents/attachments","agents/documents"]}

First decide whether you want to open a file, send a snapshot or share a live project. For example, Ternlet can read an Excel workbook as a chat attachment even though `Ctrl+O` cannot open it in a tab. Check the [file format reference](reference/file-formats) for the right route.

## A local file won’t open

Use a supported file on a fixed local drive. Check the full path in Explorer. Network paths, shortcuts and executable files are excluded. When dropping several files, try one at a time because one unsupported file can prevent the whole group from opening.

## Check the size

A message accepts up to 12 items, 16 MiB per file and 48 MiB in total. Images have a separate limit of 8 MiB each and 16 MiB combined after conversion. A provider can impose smaller limits. Try cropping a screenshot or attaching fewer items.

## Important text is missing

The initial text excerpt is shared across attachments. Enable **Attachment sections** and ask a tool-capable agent to check a specific page, sheet or slide. Otherwise send a shorter excerpt. For a scanned page, attach a screenshot to a model that supports images. Check saved spreadsheet results against the source cells.

## A file changed after I shared it

An attachment is a snapshot. Attach it again for a new version. Live document sharing ends on reload, navigation or closure. Review the current file before granting access again. A restored conversation also needs new folder grants.

## An HTML preview stopped updating

Check **Reload when file changes** on the tab menu. It watches the open file only and stops on restart. If you changed just a linked stylesheet or script, press `Ctrl+R` after saving your work.
