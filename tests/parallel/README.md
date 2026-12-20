# Testing Parallel Agents

The Rust tests exercise provider connections, turn ownership, permissions, scheduling, persistence and endpoint cleanup. The Windows journeys exercise the compiled GPUI application and its actual WebView2 controllers. A loopback service supplies five different websites and a controllable chat-completions provider. It does not call an AI service.

## Automated checks

From the repository root, with the regular Rust and Windows build prerequisites installed, run the following in PowerShell.

```powershell
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets
cargo fmt --all -- --check
node --test tests/webmcp/bridge.test.mjs tests/canvas/*.test.mjs tests/parallel/*.test.mjs
npm.cmd --prefix tests/canvas ci --ignore-scripts --no-audit --no-fund
npm.cmd --prefix tests/canvas run browser
```

The Playwright suite uses its own browser context and the static site at `127.0.0.1:4189`. Ensure that port is free. On Windows the suite defaults to the installed Chrome channel. The tour tests also exercise the GitHub Pages project prefix and keyboard access at several viewport widths.

For focused Rust runs use `cargo test --locked -p agent-host --test parallel` and `cargo test --locked -p mcp-hub --test agent_turn`. The provider tests hold simultaneous connections at a barrier, interleave permission decisions and run both a simulated ACP subprocess and a direct API. The browser tests cover per-tab data, lifecycle, persistence and scheduling. The standard suite skips live-provider tests. Run those separately only with authorization and configured provider accounts. Providers can charge for use and retain requests.

## Native Windows journeys

Use a Windows desktop with WebView2, Python 3.11 or later, Node.js 22.12 or later and the Windows dependencies below. Keep the tests in a dedicated checkout. Run one journey at a time. Every run needs a fresh name and a local `target/debug/ternlet.exe` or `target/release/ternlet.exe`.

```powershell
python -m pip install pywin32 psutil "websockets>=15"
cargo build --locked --release --bin ternlet
python -B tests/parallel/journey.py first-run parallel release
```

The reference desktop uses 150% scaling (144 DPI) and an initial 2220 × 1380 physical client area. The driver checks this before using coordinates. The compact case resizes that same test window. On another configuration, calibrate the driver on a disposable window first. Screenshots are optional. The assertions use the local provider, persisted state and process information.

For native client-area images, install Pillow and opt into PrintWindow. This captures only the verified process window, even when another window covers it. It does not use desktop-wide input, screenshots or the clipboard.

```powershell
python -m pip install Pillow
$env:TERNLET_TEST_PRINTWINDOW = '1'
python -B tests/parallel/journey.py same-tool permissions debug
```

For Cirro captures instead, leave `TERNLET_TEST_PRINTWINDOW` unset and set `TERNLET_TEST_CIRRO` to the installed Cirro executable or launcher. A capture failure stops the run. Neither capture path is required for the checks. The `duplicate` and `protected` journeys use native tab menus that can bring the test window to the foreground.

The driver copies the selected build under `reports/parallel/<name>/`, sets both application-data directories there, disables updates and starts an empty browser profile. It sends window messages only after checking the binary, process creation time and window owner. WebView debugging uses a loopback port with a checked owner and a short list of permitted fixture actions. The external-client test checks the public listener belongs to the test process. Do not substitute any installed browser, user profile or unrelated listener.

| Scenario | What it checks |
| --- | --- |
| `parallel` and `dark` | Three overlapping reads, DOM inspections and captures on three sites, fourth-tab link and draft, a queued fifth task, two simultaneous approvals, independent cancellation, separate approvals for saving and executing custom JavaScript, restart without replay |
| `permissions` | Two conversations on the same URL request the same tool. Stop one in Agents, deny the remaining proposal and verify neither wrote a tool. |
| `blocked` | One execution slot, FIFO admission while approval waits, re-entry behind existing work, isolated HTTP 429 and explicit retry |
| `duplicate` | Native Duplicate Tab and Pin Tab while an approval is pending. The duplicate has a clean draft and no grant. Review follows the original after reordering. |
| `sharing` | Two identical URLs, automatic rejection of the stale proposal once the first save commits, separate drafts and histories after restart |
| `navigation` | Cross-site pause, another task admitted, old approval withdrawn on reload, scoped cancellation |
| `lifecycle` | Queue cancellation, confirmation and rejection of Stop All, active-tab close warning, cleanup and reopen |
| `protected` | Decline a local page’s beforeunload prompt after accepting the browser’s close warning, then preserve active and queued turns through bulk close and verify both results |
| `canvas` | A second running task while the Canvas agent discovers only its own context, creates a document, validates a change and leaves it for review |
| `compact` | Narrow side panel, keyboard navigation, adjustable divider and live limit changes |
| `private` | No browser binding for a private chat, no private text or tab restored |
| `history` | Start a new chat, deliberately reopen the earlier one on another site, retain the destination draft in history and check that previous site facts stay out of the provider request |
| `migration` | Legacy root, damaged records, byte-exact backups, changed tab order and pin state, orphaned history |
| `many` | Twelve chats including two same-site catalogs with distinct model and effort choices, Home and End, no fixture requests |
| `external` | Public MCP target policy, independent approval after switching tabs, rejection and successful completion of the embedded task |
| `idle` | One real minute until idle disconnect, preserved draft, explicit reconnect and same-site context replay |

Use a different name for each run, for example `python -B tests/parallel/journey.py second-run sharing release`. The driver records `checks.json` and prints a final `PASS` only after shutdown. Inspect the optional images for clipping, focus, task order, timestamps and status indicators. The idle journey includes three images for checking the connection indicator. Short CPU samples measure one core in the Ternlet parent process. WebView and adapter processes are counted separately.

The test profiles, screenshots, traces and loopback state are local artifacts. They can contain page text or temporary session information. Keep them out of source control. Cleanup of a failed journey must be restricted to its own disposable processes and directories.
