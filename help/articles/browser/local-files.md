{"title":"Open a local file","summary":"View documents in a tab and watch an HTML preview update when you save the file.","keywords":["Ctrl+O","local HTML","PDF","images","file URL","watch","auto reload","refresh","drop","local files","open HTML","text","file changes"],"related":["reference/file-formats","agents/documents","agents/generated-files","troubleshooting/files"]}

Press `Ctrl+O` and choose one or more files on your computer. An empty tab can be reused. Look for the file icon beside the address to confirm you are viewing a local document.

## Other ways to open a file

- Drag a document from Explorer onto the tab strip. You can drop up to 32 supported files together.
- Press `Ctrl+L` and paste a full Windows path, such as `C:\Reports\Overview.pdf`, or a `file:///` address. Explorer’s quoted **Copy as path** output works too.
- After installing Ternlet, use **Open with** in Explorer for supported formats.

Right-click the tab to copy its path or file address, or to locate it in Explorer.

## Reload when a file changes

1. Open the HTML page you are editing.
2. Right-click its tab and choose **Reload when file changes**. The file information panel also offers this option.
3. Save a change to the HTML file. After the save settles, the tab reloads. For a change to a linked stylesheet or script alone, reload with `Ctrl+R`.

If a file briefly disappears during a save, Ternlet keeps watching for its return. Turn off the option, navigate away, close the tab or restart Ternlet to stop watching. From a terminal, `ternlet.exe --watch ".\dist\index.html"` starts a watched preview.

> **Warning** A reload discards unsaved page state. Only open HTML you trust. Its scripts can run and make network requests.

## Decide what to share

Local files stay out of automatic agent context. Use the file icon to [share an open document](agents/documents) deliberately. Paths can appear in history and restored tabs on a regular profile.
