# Native agent permission verification

Run from the root of a Windows checkout with WebView2, the stable Rust toolchain, Node 24 and the Python dependencies in [agent files](../agent-files/README.md). Use a new run name for every journey. The desktop driver verifies its own process and window and uses a separate copy of the development executable, profile and WebView data. Native coordinates below assume an unlocked desktop, a 1360 × 848 logical client at 150% scaling and no other UI automation. Run one desktop journey at a time.

```powershell
$env:TMP = (New-Item -ItemType Directory -Force target/permission-runs/test-temp).FullName
$env:TEMP = $env:TMP
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets --no-deps
cargo build --locked --bin ternlet
node --test tests/webmcp/*.test.mjs tests/parallel/*.test.mjs tests/canvas/*.test.mjs
python -B tests/agent-files/model_test.py
python -B tests/permissions/kinetic_test.py
```

Use a normal absolute long path for the temporary directory. Windows short names and handle brokers can change the results of file confinement tests. Keep the restrictions intact.

## Offline desktop journeys

```powershell
python -B tests/permissions/scenarios.py perm_lease lifetimes
python -B tests/permissions/scenarios.py perm_private disclosure
python -B tests/permissions/scenarios.py perm_followups followups
python -B tests/permissions/scenarios.py perm_yolo yolo
python -B tests/permissions/scenarios.py perm_clip clipboard
python -B tests/permissions/scenarios.py perm_restart restart
python -B tests/permissions/scenarios.py perm_write save_failure
python -B tests/permissions/scenarios.py perm_files folders
python -B tests/permissions/scenarios.py perm_reads browser_reads
```

| Journey | Checked behavior |
| --- | --- |
| lifetimes | The second ordinary change in a task proceeds. The next turn asks. A conversation rule spans subsequent turns, requires review for removal and expires on a new chat. A tool block stops a retry. |
| disclosure | Session trust allows an ordinary public edit. A local Word attachment then forces a review of a read payload. Declining keeps the marker out of the web page and the stored conversation. |
| followups | After a local attachment, Always · chat allows another geometry_eval call but leaves a sibling tool pending. YOLO covers a simulated removal until revoked. No sharing rule reaches the settings file. |
| yolo | Enable YOLO from the shield before sending a prompt. A simulated removal runs automatically. A fresh chat asks before an ordinary edit. |
| clipboard | The tool starts absent. Two requests in an enabled Trusted test profile each require fresh approval. Both are declined. The test never sets or checks clipboard contents. |
| restart | Three browser instances share one synthetic profile and one live loopback site. Session trust expires, a saved tool rule persists and revoking it restores review. |
| save_failure | Keep a handle open on the synthetic settings file to prevent replacement. A failed grant cannot authorize an edit. A failed block still takes effect in memory. |
| folders | Verify a read-only folder stays read only under application trust. With Allow changes, approve one passage edit in Balanced and decline whole-file overwrite and deletion. |
| browser_reads | In Do not trust, use the keyboard to inspect and deny a settings read and a DOM request with a selector. Capture Activity after a following no-tool task. |

The journeys use the [agent files harness](../agent-files/journey.py). Their synthetic evidence lives in `target/agent-runs/<name>`. The mock API writes counts and requested marker matches. The disposable application profile still contains the synthetic conversation.

## Other checks

- [Parallel native journeys](../parallel/README.md) cover independent owners, identical tool names, JavaScript review, external clients, cancellation and navigation.
- [Kinetic Studio](kinetic.md) covers the scripted model against the actual hosted website, a protocol fixture and opt-in real provider runs. Only the live provider route uses an account. Live provider calls can consume quota. Keep personal files, tabs and secrets out of those profiles.
- For a keyboard and DPI pass, launch `python -B tests/permissions/desktop.py perm_narrow --launch --bike --mode ask --dark --dock 320`. In another terminal send `python -B tests/permissions/desktop.py perm_narrow bike`. Focus the window, press Ctrl+I, Enter, then Tab. Confirm disclosure, Deny and Allow once are reachable. Check the shield menu and the card menu stay inside the dock. Select **Balanced** and return via **Review waiting requests**. Verify that a new ordinary read can run. Check **Do not trust** restores review.
- In Balanced, expand **Review changes** on the first large bicycle batch. Inspect the next details page. Use **Manage permissions… → Access → Block for all**. The pending edit must be retired and the fixture must report revision zero. Remove the block under **Rules**. A new task is required to retry.
- Capture a checkpoint and exit the disposable app with `python -B tests/permissions/desktop.py perm_narrow "snap result" close`. Inspect the screenshots locally under `target/permission-runs/<name>`. Do not commit provider profiles, transcripts or raw logs.
