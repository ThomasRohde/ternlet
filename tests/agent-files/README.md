# Verifying files in the native agent panel

The [user guide](../../docs/agent-files.md) has screenshots of the Windows application. The [provider table](../../docs/agent-provider-support.md) separates live model checks from transport fixtures. Use a disposable Ternlet profile with synthetic files. Never point a fixture at an installed browser or a real project folder.

## Start a separate preview

From the repository root in PowerShell, with the [Windows build prerequisites](../../README.md) installed, run the following.

```powershell
cargo build --locked -p ternlet
.\scripts\try-agent-files.ps1
```

This launches a copy of the development build with a new Ternlet profile under `target/agent-preview/`. Choose a provider in the application. The script leaves provider accounts alone. External executables retain their own permissions. The preview has updates disabled. **Save as** keeps deliverables outside the build tree. A new invocation gets a new profile.

## Automated checks

```powershell
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets --no-deps
node --test tests/webmcp/*.test.mjs tests/parallel/*.test.mjs tests/canvas/*.test.mjs
python -B tests/agent-files/model_test.py
.\scripts\try-local-files.ps1 -Executable target/debug/ternlet.exe
```

Run filesystem tests natively on Windows. Some restricted file brokers cannot handle the relative NT operations used by these tests. The last command opens a synthetic local page and checks the public MCP endpoint, relative assets, automatic reload and recreation. The [parallel agent](../parallel/README.md), [chrome](../chrome/README.md) and [Canvas](../../docs/canvas/verification.md) checks exercise additional browser workflows.

## Synthetic documents

The native checks use Python 3.11 or newer. Install their test-only packages in a development environment. The browser has no Python dependency.

```powershell
python -m pip install pywin32 psutil pillow PyMuPDF python-docx python-pptx XlsxWriter
python -B tests/agent-files/fixtures.py --output target/agent-runs/demo
```

Choose an unused directory. The generator refuses to replace an existing one. For manual checks the driver reads `target/agent-runs/demo`. Automated journeys generate their own inputs in a fresh run directory. The local website is served from memory at loopback. Only the tariff page is served. Never serve the parent directory or test profiles.

## Native regression journeys

Run one at a time on an unlocked, quiet desktop at **150% scaling**, with an English Windows layout. The application uses a 1360 × 848 logical client area. The checks verify the test process and window. The clipboard and drag tests temporarily use the real Windows clipboard or pointer. Close clipboard managers, avoid copying anything during a run and use a test desktop with no valuable clipboard contents. A change of foreground window or pointer can stop a run. Recalibrate fixed coordinates after UI changes. Use a fresh name on every run.

```powershell
python -B tests/agent-files/journey.py snapshots01 history
python -B tests/agent-files/journey.py failure01 retry
python -B tests/agent-files/journey.py restart01 restore
python -B tests/agent-files/journey.py report01 artifact
python -B tests/agent-files/journey.py trusted01 webmcp
python -B tests/agent-files/journey.py unavailable01 no_vision
python -B tests/agent-files/journey.py grants01 workspace
python -B tests/agent-files/journey.py transfer01 drop
```

| Journey | Assertions |
| --- | --- |
| `history` | File picker and @tab, exact markers from two sources, tool screenshot bytes, attachment section request, DOCX and PPTX draft, changed source, restart and attachment-only send |
| `retry` | Paste files, PNG and ordinary text, HTTP 400, restore the prompt in a narrow dark panel, retry with one image of the same digest and the document |
| `restore` | Fail an attachment-only request, replace the source, restart, restore the original snapshot and send it successfully |
| `artifact` | Create HTML, open the result card, enable reload, share the preview with the original chat, verify image delivery, edit and check tab title, focus, file retention and share expiration |
| `webmcp` | Use Ctrl+O, check default isolation, trust the local counter, deny and allow calls, cancel running calls via explicit revocation and fragment navigation and verify the abort signal and subsequent isolation |
| `no_vision` | Paste a Windows bitmap on a model with vision disabled, preserve the draft and make zero requests |
| `workspace` | Native folder picker, read-only file and blocked write, decline and approve a diff, cancel an outstanding change by revoking access, check disk and restart |
| `drop` | Real CF_HDROP through OLE on the composer, tab strip and address bar. Check the accepted effect, chat snapshots and resulting tab URLs. Inspect the staged address in the captured frame. |

Each run stores an isolated profile, native screenshots and loopback request summaries in `target/agent-runs/<name>`. These are private test data. The local model records role, part types, byte counts, image hashes, tool names and boolean checks. It discards prompt bodies. An empty queue returns a count of received files and images. Populate the current mock's `queue.json` with an array of steps. Each step has one of `text`, `error` or `tool`, an optional `args` object and optional `contains` strings. See [journey.py](journey.py) for examples. The mock rejects web-origin requests.

## Interactive driver

In one PowerShell session run `python -B tests/agent-files/native.py sample01 --launch --site`. In another session use the following examples.

```powershell
python -B tests/agent-files/native.py sample01 front "click 1080 688" "paste dib sample.png" "snap bitmap"
python -B tests/agent-files/native.py sample01 "text Describe the colors and shapes" "key return" "wait 3" "snap answer"
python -B tests/agent-files/native.py sample01 close
```

The driver can also use `--dark`, `--no-vision`, `--dock 320`, `--offline` or `--resume`. Resume is limited to loopback configurations. For real model verification, `--live` requires a new profile and an existing OpenAI key in the process environment. It uses Chat Completions with `gpt-4.1-mini` and sends synthetic content to OpenAI. It can incur charges. Use this flag only with authorization. No automated journey enables it.

## Acceptance evidence on Windows

| Check | How it was exercised | Observation |
| --- | --- | --- |
| A | Live Direct API, real Ctrl+V and a synthetic CF_DIB screenshot | Described the three colored shapes and four small diamonds. Also tested PNG. |
| B | Live Direct API, Explorer-format multi-file paste | Compared 164 in the PDF with 168 in the workbook and identified four late Canal deliveries. |
| C | Live Direct API, file picker and attached loopback tariff tab | Computed 2,788 DKK and identified SAGE-19. The fresh chat used the attachment and browser tools. |
| D–F | Native folder picker, scripted Direct API calls and disk checks | Read BERTH-51, refused a read-only edit, declined a diff, applied a later edit and revoked during another proposal. |
| G | Restart with regular chat files, pending draft, active folder and shared document | Retained receipts and the draft. The new connection had no active workspace or local document. Modified source files did not change saved snapshots. |
| H | Ctrl+O and the loopback model | Opening counter.html exposed no filename, title, marker, path or local document capability to the initial request. |
| I | Live Direct API and native WebView2 | Generated dispatch.html, opened its card, enabled reload, shared the rendered preview and observed the edited heading. Reopening selected the existing tab. |
| J–K | Windows OLE file offers | HTML opened on the strip and attached in the composer. Excel attached in the composer and was rejected by the strip. A PDF path staged without navigation. |
| L | Local browser probe, private and public MCP tests, JS fixtures | The external client could neither enumerate the local document nor use embedded file tools. Page names cannot impersonate the private prefix. |
| M | Native local WebMCP counter with a scripted provider | No tool by default. After explicit trust the first call was denied. An approved call raised the count from 168 to 169. Revocation cancelled an in-flight call at 169 and removed the registration from the next request. JS tests cover replacement of a registered tool. |
| N | Native image paste and mock with vision off | The panel gave recovery instructions and kept both the image and prompt. No request reached the provider. |
| O | Browser journeys, workspace tests, parallel agent and Canvas suites | Checked existing local navigation, privacy, reload, ordinary paste, tab targeting, independent agent tasks and Canvas. |

CF_DIB is a Windows bitmap transfer as produced by screenshot applications. These checks do not automate Snipping Tool or Explorer itself. The test sender uses the same clipboard and OLE formats with synthetic data. A real provider can make a wrong tool choice or answer incorrectly. Check derived results and review changes before relying on them.
