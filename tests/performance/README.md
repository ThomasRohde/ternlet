# Ternlet responsiveness checks

Use a Windows x64 checkout with the [native permissions prerequisites](../permissions/README.md), Python 3.12+, pywin32, psutil, Pillow, websockets 15+, WebView2, Node and the Visual Studio C++ tools with the Windows SDK. The [file journeys](../agent-files/README.md) list the document packages. Leave the desktop unlocked at 150% scaling with room for a 1360 × 848 logical client. Run builds and native checks **one at a time**. Use mains power, record display refresh, and compare on the same display and power profile.

Use new run and build names. The driver creates disposable application copies, WebView data and chats under `target/permission-runs`. Document checks use `target/agent-runs`. Keep profiles, logs, screenshots and provider data out of Git. The performance driver uses synthetic inputs and a loopback provider without a key. Studio tests load the [public application](https://thomasrohde.github.io/kinetic-studio/?new=1) into a fresh profile. Only the separate [live provider procedure](../permissions/kinetic.md) uses an account.

## Quick regression checks

```powershell
$env:TMP = (New-Item -ItemType Directory -Force target/tmp).FullName
$env:TEMP = $env:TMP
python -B -m unittest discover -s tests/performance -p '*_test.py'
cargo test --workspace --locked
```

These check matching, quantiles, workloads, movement attribution and product invariants without comparing the speed of CI machines.

## Matched release builds

```powershell
python -B tests/performance/prepare.py v122 v1.22.1
python -B tests/performance/prepare.py v123 v1.23.0
python -B tests/performance/prepare.py candidate HEAD
python -B tests/performance/matrix.py pair --builds v123 v122 candidate --cases 152 1000 250 reads open dense studio studio-open --rounds 3
python -B tests/performance/compare.py pair1 pair2 pair3 --builds v123 v122 candidate --cases 152 1000 250 reads open dense studio studio-open --check-work --out target/performance/pair
```

`prepare.py` extracts the selected Git revision into `target/perf-build/<label>`. Use `working` to snapshot local changes. Each executable has a distinct Cargo binary name so adjacent snapshots of the same version cannot reuse the previous app executable. Only the temporary manifests and sources get the GPUI profiler, QPC and instrumented spans. The checks fail on an unknown source hook. Rust allocation counts require a separate build with `--allocations`. Compare requested bytes in equivalent scopes. Nested scopes overlap, and reallocation counts the requested size again. This is separate from retained memory.

The matrix alternates build order. The JSON comparison includes every build. The Markdown comparison uses the first and last. It pools raw samples within a phase and checks binary identity, workload settings, verified operations and exact saved drafts. `--check-work` rejects repeated full reports, collapsed-card formatting, permission previews in settled intervals and row builds while typing over a stable transcript. Only use it on the cases listed above. Apply time budgets during dedicated measurements. Look at counts and maxima when fewer than 100 values underpin a p99.

For a wider run, repeat the matrix and comparison with these groups.

- `empty 500 stream long edits trusted bike reviews` covers empty and restored chats, 100 ACP chunks/s, large writes, automatic and reviewed Studio calls. `bike` uses the ordinary 11-call workflow. `studio` verifies 71 calls. `250` starts with 148 durable entries and adds a prompt, 100 full live calls and the response. Persisted tool receipts intentionally omit raw payloads.
- `background two three` tests a foreground draft alongside other tabs and overlapping streams and tools. Use the `concurrent` interval to require all agents to be active.
- `browser controls studio-controls stop review` covers browser actions and permission paths. Use the current and candidate versions for controls that depend on the unified permission UI. `bench.py` also accepts `--paste` for the focused, clipboard-preserving control journey and `--snap` for visual checks. Use both separately from the primary typing runs.

```powershell
$exe = 'target/perf-build/candidate/ternlet.exe'
python -B tests/performance/bench.py anchors $exe reading --seconds 26 --entries 152 --snap
python -B tests/performance/bench.py readingDraft $exe reading-input --seconds 32 --entries 152 --snap
python -B tests/performance/bench.py inspector $exe inspect --entries 116 --drawer --calls 200 --period 18 --snap
python -B tests/performance/bench.py studioEdit $exe studio-controls --entries 152 --paste --snap
python -B tests/performance/retention.py soak $exe --case two --rounds 4 --discard
python -B tests/performance/recovery.py reopen $exe
python -B tests/performance/documents.py files $exe
python -B tests/performance/documents.py images $exe --images
python -B tests/performance/mixed_documents.py mixed $exe
```

Inspect the reading position before and after the tab switch, the short visible answer with a large Markdown source, selection and the final footer. Inspect `result-*.png` for syntax-highlighted JSON after scrolling down. The soak separates growing archives from repeated fresh chats. Recovery checks failed writes, restart and interrupted streams. Document observations include file polling and persistence.

The `reading-input` matrix case scrolls up seven times partway through a long stream. Compare its `reading` interval against `long` to check typing away from the latest text. With `--snap` the candidate also compares the visible passage just before typing and after the stream ends. Those screenshots are outside the `reading` interval.

`open` and `dense` differ only in the number of live calls (100 and 200). Compare the same 120 keystrokes after completion to see whether the cost of showing Page tools scales with accumulated payload size.

## Separating parsing from layout

The optional text probe adds spans inside a private copy of the exact `gpui-base` package in the lock file. It checks the archive's SHA-256 before extraction. It leaves the Cargo registry and product sources alone. With the default Cargo home and the locked package already downloaded, run the following in PowerShell.

```powershell
$archive = (Get-Item "$HOME/.cargo/registry/cache/*/gpui-base-1.0.0.crate").FullName
python -B tests/performance/prepare.py mdref v1.23.0 --text-probe $archive
python -B tests/performance/prepare.py mdopt HEAD --text-probe $archive
python -B tests/performance/matrix.py mdtiming --builds mdref mdopt --cases long reading-input --rounds 2
python -B tests/performance/compare.py mdtiming1 mdtiming2 --builds mdref mdopt --cases long reading-input --metrics md_append rich_layout rich_prepaint multiline_prepaint --out target/performance/text
```

In the private copies, `md_append` and `md_replace` time the Markdown parser. Appends run on a worker. Small replacements can run synchronously. The `rich_*` spans cover the text view's layout request, prepaint and paint methods. The `multiline_*` spans cover the same methods of multiline editors. The composer is the only one in the two stream fixtures. These methods can overlap and do not cover the whole frame. Keep this pass separate from the main latency comparisons.

## Timing and capture

For a focused post-turn check, run the matrix with `--cases settle` on the current and candidate builds. It keeps Page tools open on 100 calls. It types immediately after the turn, leaves the composer focused for 30 seconds, types again and switches away and back before the final typing block. Compare `after`, `elapsed` and `refocus`, plus host CPU and draw counts in `idle_10_30`. The test aborts if the private window loses foreground during a sampled phase.

`perf.csv` contains static event labels, numbers and GPUI type names. It excludes characters, URLs, arguments, credentials and response text. The Rust probe starts only in a test copy with `TERNLET_PERF=1`. Production builds contain no probe. Windows QPC aligns sender timestamps, the subclass's WM_CHAR dispatch, the composer change and GPUI's foreground journal. The matcher requires the change inside that dispatch and takes the first frame whose **draw starts after the change**. Multiple edits can reach the same frame. `total` includes the posted input's queue time through completion of frame submission. `submit` starts at dispatch. `draw`, `layout`, `prepaint`, `paint` and `dxgi` separate the costs. GPUI dirty and frame-signal times are frame-level observations. The journal filters short task and view events. Intervals without redraw requests are normal at idle.

`result.json` retains samples, checks, machine load, peak RSS and private bytes by process group. Processor use is expressed as a percentage of one logical core. Child creation and exit make short CPU deltas approximate. GPU counters summarize the busiest attributed 3D engine. System page-ins include other programs. A background sampler avoids holding up the Python driver. Warm-up, configuration and the final save wait are outside the measured phases.

To observe composed changes, build the small capture observer. It validates the test window and samples only a client rectangle. These checks briefly activate the test window. Avoid competing focus changes.

```powershell
tests\performance\capture\build.cmd
target\performance\observe.exe --adapters
cargo build --locked --release --bin ternlet
New-Item -ItemType Directory -Force target/perf-build/plain
Copy-Item target/release/ternlet.exe target/perf-build/plain/
python -B tests/performance/matrix.py pixels --builds v123-public v122-public plain --cases 152 studio studio-open open --rounds 3 --glyphs --plain
python -B tests/performance/compare.py pixels1 pixels2 pixels3 --builds v123-public v122-public plain --cases 152 studio studio-open open --metrics visible --out target/performance/pixels
```

Supply the published `ternlet.exe` files in `target/perf-build/v123-public` and `v122-public` first. The harness verifies each against the release SHA-256. For future releases update the verified hashes and version mapping. Use `--glyphs` without `--plain` to compare the instrumented build with a normal build on the same optical path. The observation ends at completed Windows Graphics Capture readback. It includes capture overhead and compositor timing. It does not measure monitor scan-out. Missing or noisy observations are reported separately. PrintWindow screenshots are for visual review only.

## Kinetic Studio rotation

Run the following on an otherwise quiet desktop. Substitute the current GPU vendor and device ID from `--adapters` and match the actual canvas drawing buffer and scale. The Chrome control uses [Chromium’s adapter switch](https://raw.githubusercontent.com/chromium/chromium/main/ui/gl/gl_display.cc). Verify the returned ANGLE renderer. An unmatched buffer, GPU, focus state or model fails comparison.

```powershell
python -B tests/performance/rotate.py spin1-v123-detail v123 --work detail --native-mouse --drawer --snap
python -B tests/performance/rotate.py spin1-candidate-detail candidate --work detail --native-mouse --drawer --snap
python -B tests/performance/rotate.py spin1-chrome-detail chrome --work detail --native-mouse --height 738 --adapter 8086:7d55
python -B tests/performance/orbits.py spin1 --work detail
python -B tests/performance/orbits.py spin1 --work detail --json > target/performance/rotation.json
```

Repeat in reverse build order with `spin2` and `--refocus-first`. Pass both prefixes to `orbits.py` to pool them or examine the two orders separately. Change both the suffix and `--work` to `tools` for lightweight calls or `stream` for the ACP stream in Ternlet. Standalone Chrome runs the same page operations directly. There is no agent in Chrome. The fixture verifies the model and motion tracks. Sound is scheduled and muted.

Each trial rotates the same scene before, during and immediately after work in its disposable profile. A single drag crosses completion. It also checks a focused 30-second wait and switching away and back. The driver posts drags only to the verified Chromium child. It matches page pointer events including coalesced coordinates and records requestAnimationFrame cadence, composed changes and input dispatch time. Continuous playback changes pixels independently of input. For input-to-first-observed-change timing repeat with a new prefix and `--steps` to pause playback and space out movements. These samples require both a matching pointer handler and a changed capture. `--gc` collects a separate reduced V8 trace, `--no-capture` tests observer overhead and `--quick` omits the wait and focus arms. Keep different modes in separate comparisons.

The standard focus switch activates a small test window for 0.6 seconds. Add `--covered --no-capture` to cover the test client for five seconds and check recovery without a capture stream. The control creates its own window and never sends input to the user's other applications.
