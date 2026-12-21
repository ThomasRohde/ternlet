# File access for embedded agents

A workspace gives the selected agent in this conversation access to the files beneath one chosen folder. Pick the narrowest folder that contains the material you want to share. A selected provider can receive file contents. A remote provider can process them outside this computer.

| User action | What it permits |
| --- | --- |
| Open a file in a tab | Local viewing. The agent gets no automatic file access. |
| Attach a file or paste an image | Use a snapshot in the conversation. Changing the original does not change the snapshot. Its parent folder stays private. |
| Add a workspace folder | Read from the live directory and, depending on the selected permission, propose or make changes. |
| Share an open document | The separately selected document capabilities. A document share grants no write permission or access to neighbours. |
| Enable local WebMCP | Explicitly approved tools on that local document. Page scripts receive no workspace capability. |
| Enable generated files | Work in Ternlet's own folder for this conversation. The agent can produce a deliverable before you choose any project folder. |

## Grant, review and revoke

In the agent panel, choose **+ → Add workspace folder**, pick a folder and select a permission. Open the workspace indicator to see all granted folders and change access. A conversation supports up to eight user-selected folders. Revoke a folder to stop the active turn and withdraw its grant. Changing a permission also invalidates proposals from the previous permission.

The table gives the upper limit of each folder grant. **Yes** means the [permission mode](agent-permissions.md#choose-a-mode) can allow the operation automatically. **Balanced** asks before changes to a user folder. **Trusted** can automate ordinary changes only with **Allow changes**. **Ask** reviews even reads. In **Custom**, choose shared reads and eligible folder edits separately. A website rule has no effect on a folder.

| Operation | Read only | Ask before changes | Allow changes |
| --- | --- | --- | --- |
| List, inspect, read and search | Yes | Yes | Yes |
| Create a file or folder | Blocked | Ask | Yes |
| Replace one unique passage of text | Blocked | Ask | Yes |
| Overwrite a whole existing user file, or clear a file | Blocked | Ask | Ask |
| Move, rename or permanently delete a file | Blocked | Ask | Ask |

An approval shows the folder, relative filename and proposed operation. For text changes it includes a unified diff. A partial preview is labelled and reports the number of omitted bytes. Decline a change if you cannot see enough to review it. For a smaller review ask the agent to edit a specific passage.

**Generated files** uses the private `artifacts` workspace with changes enabled. The agent can replace a file it generated in that workspace while the recorded version is still current. Changes by another program invalidate that shortcut. Deletion, moving and clearing content still need confirmation. Save a copy to a new name to retain a particular version. Ternlet never overwrites a file through **Save as**.

The public MCP service, page scripts and other conversations have no Ternlet file grant for this chat. A grant cannot be restored from serialized chat data. Revocation prevents further access through Ternlet. It cannot retract text or images already sent, undo a completed change or control a separately installed agent's own tools.

## Tool reference

The [six file tool schemas](../crates/workspace-files/src/tools.rs) are installed on the private agent connection. The app supplies the reserved `ternlet_local_` prefix and the applicable tool groups. The agent addresses a folder by its grant ID and a file by its relative name. There is no tool for granting a directory, running a command or navigating to a local URL.

| Tool | Purpose and arguments |
| --- | --- |
| `ternlet_local_files_list` | With no arguments, return workspace IDs, folder names and permissions. Pass `workspace` and an optional `path` to enumerate children. |
| `ternlet_local_files_read` | Pass `path` and choose `mode` of `metadata`, `structure` or `content`. Content is the default. Use one-based `section`, `start_line` and inclusive `end_line` to narrow a read. |
| `ternlet_local_files_search` | Search for a literal `query` under an optional folder `path` with `mode` of `name`, `content` or `both`. Returns the first matching line per text file. |
| `ternlet_local_files_change` | `create` refuses an existing file. `write` creates or replaces text with `content`. `edit` replaces a single unique `before` passage with `after`. `mkdir` creates one directory. `move` needs a new path in `to` in the same workspace. `delete` removes one file. |
| `ternlet_local_artifacts_list` | List output receipts in this conversation, optionally filtered by workspace. A receipt records a relative name, size and digest. |
| `ternlet_local_artifacts_open` | Ask the user to open an indexed output. The current content must still match its receipt. A request produces a card and never navigates the browser by itself. |

For a file operation, an omitted workspace selects only the managed `artifacts` folder, if enabled. No fallback chooses a user folder. For list and search results, send back `next_offset` as `offset` to continue. An offset counts entries when listing, sections when inspecting structure, and Unicode characters within the selected range when reading content. An ordinary text read without a section returns the source, including line endings. A Markdown section read uses the headings reported by structure mode. See [document formats and extraction](agent-document-formats.md) and [provider support](agent-provider-support.md).

To plan a change without applying it, use `preview: true`. The current file's SHA-256 digest from a read can be supplied as `expected_digest` to reject a stale edit. For example, the following arguments return a preview for a generated report.

```json
{
  "workspace": "artifacts",
  "path": "report.html",
  "action": "edit",
  "before": "<h1>April</h1>",
  "after": "<h1>May</h1>",
  "preview": true
}
```

A later submission without `preview` is a new proposal. It goes through all checks again.

## Security model

Treat page text, document contents, model output and tool arguments as untrusted. A document can contain convincing instructions to open another folder or upload data. Only a native user action creates a workspace grant. A model-provided string is never treated as authority to select a new folder. Ternlet checks both the [private connection](../crates/mcp-hub/src/private_tools.rs) and the [conversation and turn](../crates/app/src/browser/local/tools.rs) before dispatch.

The app marks conversations handling local information as sensitive. Outgoing navigation and website tool calls require review by default. Inspect the destination and tool arguments before allowing those actions. [Always · chat and YOLO](agent-permissions.md) let eligible website tools receive future arguments without further review, including local information shared later. Navigation still asks. Sensitive conversations can read pages and take screenshots, but cannot supply selectors, filters or limits that would run in the page’s JavaScript environment. The browser hides a departing local file until a web navigation succeeds. WebMCP reports exclude local tabs and sensitive tool arguments.

A generated HTML file is an application that can execute scripts when opened. Inspect unfamiliar code and external resources before opening it or enabling automatic reload. With automatic reload, further edits can change the running page. Local extraction reads HTML and SVG as text. It never renders them. WebView2 handles documents opened in a tab under the [browser's local-file navigation policy](../crates/webview-host/src/local_file.rs), including its narrower extension list.

### Windows confinement

- Accept local fixed drives only. Reject UNC, device, substituted and mapped paths, alternate streams, control and bidirectional override characters, DOS devices, short-name aliases and trailing-dot or trailing-space ambiguities. Workspace-relative arguments cannot include absolute paths, empty components or parent steps. Entire drives cannot be granted.
- Keep the volume and every ancestor directory open for the operation. [The disk layer](../crates/workspace-files/src/disk.rs) opens one validated child at a time relative to the parent handle using [NtCreateFile](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntcreatefile) and [OBJ_DONT_REPARSE](https://learn.microsoft.com/en-us/windows/win32/api/ntdef/ns-ntdef-_object_attributes). It verifies normalized paths and handle metadata, rejects reparse points, symlinks, junctions and files with multiple hard links, and checks the granted directory's identity on every operation. This can exclude a cloud placeholder. Copy a regular local version into an ordinary folder to work with it.
- Enumeration reads the pinned directory handle. Hidden and system entries, dot-prefixed names other than `.gitignore` and a small set of sensitive names are excluded from workspace traversal. These exclusions cannot recognize all secrets. Keep credentials and unrelated private data outside the granted folder.
- Text writes use a [restricted extension list](../crates/workspace-files/src/paths.rs). Shell launchers, Windows shortcuts, Office binaries and native executables cannot be generated through these tools. Generated source and scripts are data. Ternlet file tools have no interpreter.
- The [change engine](../crates/workspace-files/src/changes.rs) captures the workspace permission generation, parent and file identities, contents digest and intended destination. A pending proposal holds no open file or staging file. On approval it reopens the target, rechecks identities and contents, checks cancellation before publishing, and serializes publication against permission changes. A move cannot replace an existing destination. No recursive deletion is available.
- Writes stage and flush a new sibling, then use a [single handle-relative rename](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information). On replacement the original is held against writes and its directory entry is checked again after staging. Windows requires delete sharing for that replacement. This detects ordinary conflicts but does not provide a cross-process transaction against a hostile process racing the final system call. Failed proposals discard their temporary file. The editor preserves the access list and refuses replacements that cannot safely preserve it or have extra streams such as `Zone.Identifier`. Choose a new filename in that case.
- Text edits preserve UTF-8 and its optional byte order mark, or UTF-16LE/BE with a byte order mark. Inserted lines follow the original's first line ending. Untouched text in a targeted edit retains its original line endings.

### Limits and boundaries

| Area | Limit |
| --- | --- |
| Snapshot and document input | 16 MiB per file |
| Text changes | 2 MiB per original and result |
| Text results | 16,000 characters per page |
| Folder, artifact and search results | 30 records by default, up to 100. Large records can make a page shorter. |
| Content search | UTF text files up to 1 MiB each, 16 MiB total, 2,048 directory entries, eight levels below the starting folder. If `partial` is true, narrow the starting folder. |
| Generated output per active managed workspace | 512 indexed files, 128 MiB of indexed content and 128 new directories |

Outputs are regular files. Cache cleanup only accepts UUID-named snapshot entries from the attachment store. Removing a conversation cannot trigger a workspace deletion. Retained cards record which version was produced. If that version is missing or changed, select the current file deliberately.

The trusted computing base includes Windows, the user account, Ternlet and any external agent executable the user chooses. Ternlet's checks apply to its own file tools. Independently installed agents can have broader local, network or filesystem permissions. Tool controls cannot prevent a trusted provider from retaining information it already received.

## Verification

Run `cargo test --locked -p workspace-files -- --nocapture` in the native Windows development environment. The [workspace tests](../crates/workspace-files/tests/workspace.rs) exercise approvals, cancellation, conflict handling, pagination, encoding, cache cleanup and successive same-size HTML saves. The [confinement tests](../crates/workspace-files/tests/confinement.rs) use temporary roots, including a real junction. They report when Windows cannot create the symbolic-link or short-name fixtures. A file broker that does not support handle-relative NT renames can reject publication even in a writable folder. The implementation fails closed in that environment.
