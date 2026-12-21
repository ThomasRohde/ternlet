# Test the local extension build

The [user walkthrough](../../docs/extensions/README.md) needs Python 3.10+ and a Windows build. The native checks here also need an unlocked Windows desktop with WebView2, Pillow, pywin32 and psutil. Run from the repository root in PowerShell. Use fresh run names and run one native journey at a time. The fixture accepts loopback connections only.

```powershell
cargo build --locked --release --bin ternlet
cargo test --locked --workspace
node --test tests/extensions/sdk.test.mjs tests/webmcp/bridge.test.mjs tests/webmcp/local.test.mjs tests/parallel/fixture.test.mjs

python -B tests/extensions/acceptance.py check-site site --release
python -B tests/extensions/acceptance.py check-page page --release
python -B tests/extensions/trusted_reads.py check-reads --release
python -B tests/extensions/trusted_reads.py check-articles --release --article
python -B tests/extensions/acceptance.py check-tabs tabs --release
python -B tests/extensions/acceptance.py check-errors diagnostics --release
.\Try-Extensions.cmd --smoke check-launcher
.\Try-Extensions-With-Agent.cmd --smoke check-agent-launcher
```

The desktop checks use disposable copies under `target/extension-runs/<name>`. The driver checks the process creation time, executable path, window owner and renderer before targeting input. The tests use Windows messages, PrintWindow and the real native controls. They do not require a debugging port. The launcher smoke tests use separate names and do not send a live prompt. The normal demo launchers have their own two persistent profiles under `target/try-extensions`.

- **site** exercises the Direct API conversation, a disconnected test and sample row, a connected trial, retention of the first shortlist, two tabs, navigation, restart, a conversational edit, a live price change, a missing field, repair, rollback and revocation. It compares stored values between steps.
- **page** asks the scripted agent to move a running preview across the tab. It checks live data, selection through original and side panel switches, opt-in defaults, dismissal, tab scope, reload, restart without an agent, the library shortcut and revocation.
- **tabs** saves the three normal pages, revisits a tab, closes another and restores only that address after a native confirmation. It checks the resulting session file after exit.
- **diagnostics** checks six sandbox and access expectations in a running renderer, catches a deliberate exception and opens a healthy panel in the same browser.

The scripted provider in [fixture.py](fixture.py) emits ordinary tool calls. The agent host must advertise the private authoring tool, resolve the page and draft, accept the edits and return the actual rendered report. The fixture supplies the designs from [examples/extensions](../../examples/extensions). No fixture is compiled into the browser. Inspect `events.jsonl`, `app.log`, named screen captures and the disposable profile when a run fails. The coordinates and color probes were verified with a light browser at 1360 × 848 logical pixels, 150% scaling and default fonts. Keep space for the 1360 × 1060 repair check. Some controls depend on font metrics and timing.

The trusted reads test starts with a disconnected reader draft and two saved scripts on the local fixture. It installs through native review, checks the separate default view and read approvals, reads two different story IDs, restarts and verifies the automatic listing. Free text must still prompt. It also checks both auto-load settings, revocation, granting from the first discussion and a change to the saved script before the final restart. It makes no provider requests.

The article variant adds a saved `read_article` tool with a digits-only ID schema and simulates an earlier installation that trusted only the listing and discussions. It checks YOLO from the pending request, a second article without review, Do not trust pausing the old grant and Always allow in Balanced preserving auto-load.

## Interactive checks

```powershell
python -B tests/extensions/desktop.py my-demo --launch --release --studio target/kinetic-studio/dist
# In another terminal
python -B tests/extensions/desktop.py my-demo snap
python -B tests/extensions/desktop.py my-demo close
```

Omit `--studio` if you do not have a built Kinetic Studio. Use `--dark` on first launch for the other appearance. Use `--resume` and the same Studio setting to reopen the test copy. For a manually controlled run, close the browser normally when finished. Do not leave an unused demo server running.

The scripted prompts include **custom** for a reviewed website reader on a listing and **studio** for the selected Atlas model. The Studio example needs a real local Studio build. Follow the [walkthrough](../../docs/extensions/README.md) for Studio and connected Canvas. For a real provider, use the separate **Try-Extensions-With-Agent** launcher. A live prompt can send page and tool data and spend tokens. Never use personal data for these checks.

### Existing connected Canvas

The native Canvas harness uses its own fresh profile and loopback fixture. Install its dependencies with `npm ci --prefix tests/canvas`. Run each line separately with the test desktop visible. Accept only the requested operations in that temporary window.

```powershell
$exe = '.\target\release\ternlet.exe'
.\tests\canvas\living.ps1 -Interactive -Exe $exe -Phases install,restart
.\tests\canvas\living.ps1 -Interactive -Exe $exe -Phases library
.\tests\canvas\living.ps1 -Interactive -Exe $exe -Phases site -SetupSeconds 90
.\tests\canvas\living.ps1 -Interactive -Exe $exe -Phases broken
```

For **site**, go to the fixture's **Harbor Books** tab during setup. Open the shield, **Manage permissions**, scroll to **Built-in Canvas** and select **Allow connected Canvas edits here**. Return to the Canvas tab. This is separate from the document grant. The test only changes a reading list in that disposable tab. The older example name `save_book` is classified as a possible external action. A fresh copy of the example uses the specific `add_to_reading_list` operation.

Approve creation, validation and application of the sample. During **install** also approve the synthetic JSON export. When the test asks to switch tabs, select the tab with the yellow indicator and approve that switch. The sidebar reappears automatically. **Site** switches to the shop, the editor, the shop and the editor in that order. **Broken** opens a missing dashboard to exercise recovery. Do not select any of your ordinary browser windows.

## Timing

Build the unmodified comparison from the same lockfile and Rust toolchain as the candidate. A Git archive of the release can be built in a separate, empty directory under `target/extension-baseline-src`. The timing driver expects its binary at `target/extension-baseline-src/target/release/ternlet.exe`. The candidate belongs at `target/release/ternlet.exe`.

```powershell
python -B tests/extensions/performance.py comparison --rounds 3
python -B tests/extensions/performance.py comparison --warm-start --rounds 8
```

The driver alternates the order of baseline, empty, one and two installed panels. The first two profiles start fresh. The others have completed an installation. Each launch uses a new process. Timings cover process launch to HWND and the first fixture script response, button release to visible content, drag to updated geometry, and local interactions with and without a seven-tool turn. Timing includes pixel capture and scheduling overhead. The first distinct panel address is learned before measuring switches to known addresses. CPU is summed over the owned process tree for a 2.5-second interval, relative to one core. The report in `target/extension-runs/comparison-two/performance.json` includes the individual samples. The second command reuses those four profiles, balances launch order and saves just the startup samples to `warm-start.json`. See the [verification record](../../docs/extensions/verification.md) for interpretation.
