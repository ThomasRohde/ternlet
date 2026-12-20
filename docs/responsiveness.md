# Ternlet responsiveness on Windows

**Ternlet could keep lagging after an agent finished.** With Page tools open, a keystroke could rebuild an export report containing the entire tool trace. With a long reply on screen, a redraw could lay out thousands of lines of Markdown. Those costs also affected v1.22.1. The permission badge introduced in v1.23.0 did extra work, but the matched tests found no clear new slowdown on the scale of the reported problem.

The fix counts inspector findings directly, renders tool details on demand and reuses the visible transcript and current permission badge. Tool execution still checks permissions on every request. Streaming updates reach the mounted Markdown parser, and the renderer limits layout to the visible portion of large active replies. Readers can scroll back, edit a draft and switch tabs without losing their place.

On the final build, **p95 typing latency after 100 large calls fell from 53.0 to 19.7 ms** with the drawer open. The median time to finish the calls fell from 2.28 seconds to 0.49 seconds. A separate foreground test confirmed the typing delay on the old build after both a 30-second wait and a switch to another window and back.

**Kinetic Studio** showed two effects. During 71 operations on an animated racing bicycle, Ternlet's own frame p95 fell from 27.1 to 7.5 ms. The page's animation gaps changed less, from 26.4 to 25.4 ms at p95 in the two final captured trials. Standalone Chrome varied from 24.6 to 40.2 ms. With capture off, v1.23.0, the final build and Chrome measured 24.7, 24.1 and 25.3 ms respectively. I could not reproduce a sustained camera slowdown that reliably cleared on switching windows. A separate test with playback paused did not establish a clear reduction in time to visible camera motion.

## Final comparison

The table pairs v1.23.0 with the final optimized code (`e5ae6c8`). Times are milliseconds from posting a character through Windows dispatch and composer update to the next submitted frame. This excludes the physical keyboard and monitor. Each row pools three trials per build. The Studio row uses 71 operations. The two stream rows use 3,200 updates each over 32 seconds. Faster completion leaves fewer active samples. A dash omits a p99 below 100 samples. Reductions use unrounded p95 values.

| Scenario | Median 1.23 / final | p95 1.23 / final | p99 1.23 / final | p95 reduction | Inputs 1.23 / final |
|---|---:|---:|---:|---:|---:|
| Reading earlier text during a stream | 33.2 / 12.5 | 55.1 / 19.7 | 87.7 / 21.1 | +64% | 1,122 / 1,122 |
| Following the stream | 21.8 / 12.2 | 45.9 / 19.5 | 54.9 / 21.0 | +58% | 2,667 / 2,667 |
| 1,000 entries | 11.4 / 10.9 | 19.3 / 18.6 | 20.1 / 19.7 | +4% | 360 / 360 |
| 100 calls with drawer open | 33.0 / 13.6 | 61.9 / 22.6 | 75.1 / – | +64% | 372 / 93 |
| After 100 calls, drawer still open | 40.3 / 12.6 | 53.0 / 19.7 | 58.8 / 22.0 | +63% | 360 / 360 |
| 200 calls with drawer open | 40.7 / 12.7 | 64.2 / 19.7 | 77.0 / 21.3 | +69% | 923 / 128 |
| After 200 calls, drawer still open | 48.5 / 11.9 | 65.2 / 19.3 | 79.7 / 20.2 | +70% | 360 / 360 |
| Studio with drawer open | 16.0 / 13.6 | 23.1 / 21.1 | 30.0 / 22.0 | +9% | 239 / 194 |
| Three active agents | 17.3 / 11.4 | 25.8 / 19.1 | 28.5 / 20.4 | +26% | 297 / 164 |

## Acceptance and limits

All 45 final typing trials preserved the draft exactly. On the optimized build the slowest of **7,499 inputs** took 29.3 ms. All 11,687 measured frames in the typing intervals fit the display budget. The pooled results met the original median, p95 and p99 targets of 16.7, 33 and 67 ms for frame submission on this machine.

The [broader comparison](responsiveness-evidence.md#full-typing-comparison) covers 26 situations and 17,384 optimized inputs on the preceding build. Its highest median, p95 and p99 among typing phases with at least 100 samples were 14.5, 21.2 and 23.7 ms. The final change also handles typing while scrolled back into a growing answer.

- **Outliers still matter.** In the broader run, three characters queued for over 100 ms in one ten-second stream. The slowest took 203 ms. The pause did not recur in six fresh trials. A separate 270 ms camera animation gap occurred before agent work. The final animated check also had a 66.8 ms callback gap and a 116.7 ms gap between changed capture frames. The capture gap did not recur in a second captured trial. Neither that repeat nor the trial without capture showed another animation pause of that length. The cause is unresolved.
- **Visible feedback.** With 100 calls and Page tools open, median time to changed pixels fell from 53.3 to 30.4 ms, including Windows capture overhead. The candidate completed the work faster, leaving only 21 observations versus 144 before. Studio's visible results were closer.
- **Live Antigravity.** A separate Studio turn built a 70-object racing bicycle. The 169-character draft matched exactly. The ten-minute check ended with 47 completed tool entries and the agent still running. All typing bursts fell between tool dispatches.
- **Browser controls.** Tab switching while streaming measured 21.1 / 19.8 ms at p95. The address bar had a slower tail at 16.9 / 23.9 ms. Two runs confirmed Stop reached the provider in 7–15 ms and a new turn could start.
- **Memory.** For the 100-call case, peak sampled host private memory fell from 249 to 196 MiB. In a separate allocation check, the inspector requested 2,381 MiB in total across 120 keystrokes before and 12.6 MiB afterwards. Those requests are cumulative. WebView, external agents and other programs consume additional memory. I did not recreate the original 334 MiB system-wide low.
- **Practical workaround for existing builds.** If the agent has finished and typing is still slow, collapse Page tools. That avoids the expensive inspector redraw. A long rendered reply can independently slow the older build.

See the [detailed measurements and reproducibility notes](responsiveness-evidence.md), [machine-readable results](responsiveness-results.json) and [Windows benchmark instructions](../tests/performance/README.md).

## Verification and local evaluation

The Rust workspace passed 426 tests. Four opt-in live-provider tests stayed ignored. Clippy finished with existing warnings, none on changed lines. All 79 Node tests, 46 Python tests, 131 Canvas browser tests, 17 parallel-agent journeys, seven permission journeys, eight file journeys and seven native browser journeys passed. Three tests needed click positions adjusted for the longer worktree path. The [verification notes](responsiveness-evidence.md#functional-verification) record those adjustments. The browser preview, local reload, failed-save recovery, interrupted response and restart checks also passed.

Use the local branch `codex/responsiveness`. From the worktree root on Windows, run the following in PowerShell.

```powershell
cargo build --locked --release --bin ternlet
.\scripts\try-agent-files.ps1 -Executable .\target\release\ternlet.exe
```

Skip the build command if the optimized executable is already there. The launcher copies the ordinary executable into a new private preview directory and prints the profile location. It leaves the installed app and its conversations alone. Provider tools still use their own accounts. Start a blank Studio project there if testing live. Keep deliverables outside `target`.
