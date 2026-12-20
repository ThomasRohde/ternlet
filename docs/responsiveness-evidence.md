# Windows responsiveness measurements

[Summary and comparison](responsiveness.md) · [Data](responsiveness-results.json) · [Native checks](../tests/performance/README.md)

## How to read the measurements

I started from `origin/main` at v1.23.0 (`f63ddff`), so the development baseline and this release have identical product code. The comparison also uses v1.22.1 (`c6aa4ee`). The full suite below uses the first optimized build at `925d654`, called “candidate” here. The [final comparison](responsiveness.md) tests `e5ae6c8`, which also handles a reader scrolled back into a long answer that is still growing. I report the two sets separately. The data labels the final build `readopt2`. The two text probe labels are `mdref` and `mdopt`. The final Windows benchmark revision is `f1c7b8e`. See [the Windows procedure](../tests/performance/README.md) and [the measured distributions](responsiveness-results.json) for build identities, phase definitions, counts and maxima.

The broad run includes 386 independent benchmark launches and 47 rotations, including the control passes, plus separate document and recovery checks. I followed it with 45 new typing trials across seven workloads and nine more animated rotations on the final code and controls. The eight parser checks use a separate instrumented library build. The 45 consist of three rounds with two builds in six cases, plus three builds in the scrolled-back case. For input totals I count the entire active interval once. The simultaneous-agent and scrolled-back subsets are not additional keystrokes.

The original diagnostic found six of nine initial captures missing the new glyph during 71 calls and one of ten afterwards. Median elapsed time including capture was 135.7 ms during work and 51 ms at idle. A capture alone could take 81 ms. The previous version had only been tested at idle. These are useful symptoms. They cannot establish a release regression or measure the time a user waits for the screen.

I checked the reported hang without sending any edits or clicks. The installed host was running v1.23.0 with a Studio tab, Page tools open, a completed conversation and about 3.3 GiB of physical memory available. By the time the window was in the background it answered the Windows message probe promptly. That says little about the earlier foreground render path. I used disposable instances for everything below.

- Windows x64 build 26300.10253, Core Ultra 9 185H, 22 logical processors, 32 GiB of RAM, 3840 × 2160 at 150% and approximately 60 Hz. The client was 1360 × 848 logical pixels, with a 460-pixel agent panel and a 300-pixel drawer when open. Each run had its own app, data and browser profile. Builds and native runs were serial. The desktop remained in ordinary use. System load and available memory varied.
- Rust 1.100.1, release profile, optimization level 3, thin LTO and one codegen unit. For internal timing I built each revision with the same test-only GPUI journal and application spans. The normal executable has no such hooks. I checked the final instrumented source against a fresh instrumented snapshot of the commit. The profiler build adds the histogram dependency to the regular lock file. The two v1.23.0-based timing builds and the final one had the same resolved package versions. Separate foreground observations use SHA-256 verified public binaries and the regular optimized build. Allocation counts come from separate builds.
- A monotonic Windows performance counter times each posted character, dispatched window message, composer change and the first subsequent draw through frame submission. A draw that began before the change cannot satisfy it. Several changes can reach the same frame. The start includes message queue delay and excludes physical keyboard latency. The end includes the DXGI submission call. This is the metric used for the 16.7 / 33 / 67 ms median, p95 and p99 budgets.
- Windows Graphics Capture provides a second endpoint, the time the first relevant changed pixels are read back. That includes capture and compositor delay. Neither method measures monitor scan-out. Expensive window screenshots are confined to functional checks and visual inspection. Primary composer trials use targeted Windows messages. The test window starts in the background and can activate on a click. Rotation and composed-pixel trials explicitly require foreground focus.
- Each comparison pools observations from verified trials with fixed workload, geometry and input interval, alternating build order across rounds. Startup, warm-up, permission configuration and save dwell are outside the typing samples. Percentiles use nearest ranks. Short runs give uncertain tails, especially below 100 samples. Adjacent events share frames, so samples are correlated. Small differences near one refresh interval should be read cautiously. Counts vary because faster agents leave less time for typing.
- The driver checks the exact restored draft, ordered fixture replies and expected tool effects. The 152-entry fixture mirrors three previous turns. Restored receipts omit live payloads by design. The 250-entry fixture adds a user request, 100 live calls with geometry and an answer to 148 restored entries. The open-drawer case starts with 116 entries. The Studio comparison replays 71 real page calls. Historical versions take their own permission path. Prompts are timed separately from trusted execution.

## Full typing comparison

Times below are milliseconds from posting a character through Windows dispatch, composer update and the next submitted frame. The first column in each pair is v1.23.0, followed by the candidate. A row marked “after” tests the same chat after work finishes. Percentages use unrounded p95 values. A dash omits a p99 based on fewer than 100 observations.

| Scenario | Median before | After | p95 before | After | p99 before | After | p95 reduction | Samples before / after |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Empty chat | 10.6 | 10.9 | 18.6 | 18.5 | 20.1 | 19.9 | <1% | 360 / 360 |
| 152 receipts and messages | 11.7 | 10.9 | 19.5 | 18.7 | 20.5 | 20.0 | +4% | 720 / 720 |
| 500 entries | 12.0 | 10.9 | 19.6 | 18.5 | 20.9 | 20.0 | +6% | 360 / 360 |
| 1,000 entries | 11.9 | 10.8 | 19.3 | 18.4 | 20.7 | 19.5 | +5% | 720 / 720 |
| 100 live calls, 250 entries | 18.0 | 11.4 | 25.9 | 19.3 | 33.0 | 20.2 | +26% | 203 / 127 |
| 100 live calls, 250 entries, after | 14.3 | 11.3 | 21.4 | 18.4 | 22.4 | 19.1 | +14% | 720 / 720 |
| Same 250, then open drawer | 38.9 | 12.2 | 51.9 | 19.2 | 54.9 | 20.1 | +63% | 720 / 720 |
| 100 calls, drawer open | 31.4 | 13.7 | 58.8 | 20.7 | 68.7 | 21.9 | +65% | 703 / 133 |
| 100 calls, drawer open, after | 39.3 | 12.3 | 51.6 | 19.6 | 56.5 | 20.4 | +62% | 720 / 720 |
| 200 calls, drawer open | 42.9 | 14.5 | 68.9 | 21.2 | 83.2 | 23.7 | +69% | 965 / 134 |
| 200 calls, drawer open, after | 47.1 | 12.4 | 61.7 | 19.4 | 65.9 | 20.2 | +68% | 360 / 360 |
| 180 reads, empty start | 18.0 | 11.4 | 25.2 | 18.4 | 28.2 | 19.5 | +27% | 265 / 161 |
| 180 writes | 18.4 | 11.5 | 27.1 | 19.3 | 30.8 | – | +29% | 157 / 89 |
| Studio, 71 operations | 13.2 | 12.1 | 21.1 | 19.0 | 22.7 | 19.9 | +10% | 407 / 373 |
| Studio, 71 operations, after | 12.0 | 11.2 | 19.2 | 18.2 | 20.0 | 19.2 | +6% | 720 / 720 |
| Studio, Page tools open | 15.9 | 13.4 | 23.8 | 21.1 | 26.6 | 21.8 | +11% | 444 / 403 |
| Studio, Page tools open, after | 14.0 | 12.7 | 21.0 | 19.6 | 21.5 | 20.6 | +7% | 720 / 720 |
| Studio, empty start | 13.4 | 12.2 | 20.8 | 19.3 | 23.6 | 20.0 | +7% | 212 / 215 |
| Ordinary bike, 11 calls | 12.4 | 12.4 | 21.2 | 19.8 | – | – | +6% | 41 / 39 |
| Studio, four approvals | 13.0 | 11.3 | 20.5 | 18.8 | 21.9 | 19.5 | +8% | 132 / 125 |
| Streaming, 10 s | 13.8 | 12.1 | 21.8 | 19.6 | 23.7 | 22.5 | +10% | 834 / 834 |
| Streaming, 32 s | 21.9 | 12.1 | 46.6 | 19.5 | 54.4 | 21.2 | +58% | 2,667 / 2,667 |
| Streaming, 32 s, after | 32.2 | 11.1 | 46.5 | 18.9 | 53.8 | 20.3 | +60% | 360 / 360 |
| Another tab streaming | 11.6 | 10.8 | 19.1 | 18.7 | 20.7 | 20.0 | +2% | 720 / 722 |
| Two simultaneous agents | 17.1 | 11.7 | 26.3 | 18.4 | 28.0 | 19.5 | +30% | 291 / 166 |
| Three simultaneous agents | 17.2 | 11.3 | 25.7 | 18.9 | 28.3 | 19.7 | +26% | 286 / 165 |

## Why the browser could feel slow even after a turn

Across six alternating rounds of seven primary cases, 126 launches verified all 22,453 typed characters. Versions 1.22.1 and 1.23.0 had 1,304 and 1,310 frames over the display budget, respectively. All 7,812 submitted candidate frames in the measured windows fit the budget. The maximum candidate input-to-submit time was 31.0 ms across 6,957 keystrokes, compared with 73.6 ms across 7,782 on v1.23.0. This count includes idle, typing, agent work and post-completion intervals. It excludes the separate stress and interactive cases below.

Opening Page tools on the **same completed chat** increased input p95 from 21.4 to 51.9 ms on v1.23.0. It changed from 18.4 to 19.2 ms on the candidate. A separate trial kept the drawer open throughout. Each turn delivered 1,492,592 argument bytes and 2,982,892 result bytes. After the agent finished, every one of the 485 old frames exceeded its refresh budget. The optimized build submitted 744 frames and none ran over. The host used 101.5% of one logical CPU during that typing interval before and 26.9% afterwards.

| After 100 calls with Page tools open | v1.23.0 | Candidate |
|---|---:|---:|
| Input waiting for Windows dispatch, p95 | 24.36 ms | 2.51 ms |
| Dispatch to composer change, p95 | 0.54 ms | 0.54 ms |
| Change to draw start, p95 | 1.69 ms | 14.34 ms |
| GPUI layout, p95 | 22.22 ms | 2.37 ms |
| Prepaint, p95 | 2.48 ms | 1.01 ms |
| Paint, p95 | 1.95 ms | 0.55 ms |
| DXGI submit call, p95 | 0.14 ms | 0.10 ms |
| Whole frame, p95 | 27.47 ms | 4.23 ms |
| Full reports automatically rebuilt | 485 | 0 |
| Time constructing the inspector, cumulative | 8,334 ms | 342 ms |

The individual percentiles cannot be added. In the old build, input often queued behind an expensive draw and arrived just in time for the next one. In the candidate, the UI usually accepts it promptly, then waits for the next display tick. The save path still captured, serialized and persisted six snapshots for those six post-turn typing intervals.

After 100 live calls with the **drawer closed**, the six 120-key samples built 5,956 transcript rows and performed 5,211 pretty prints on v1.23.0. Row work fell from 852 to 13 ms with 1,560 row builds and no pretty prints. During the 426 Studio operations with the drawer open, v1.23.0 did 9,538 tool previews in 267 ms. The candidate performed 426 policy reviews, one per operation, and no display previews during execution. Over 720 further keystrokes the old build performed another 14,640 previews.

### Comparing the previous releases

The drawer slowdown was already present in v1.22.1. During 100 calls with Page tools open the p95 values were 58.6 ms in v1.22.1 and 58.8 ms in v1.23.0. After completion the values were 51.8 and 51.6 ms. Studio with the drawer open measured 23.1 and 23.8 ms. Unified permissions added measurable work, especially for Studio's tool inventory. These differences do not support attributing the severe symptoms to a new general v1.23.0 regression.

### Elapsed time and foreground recovery

I repeated the open-drawer case twice per build in the foreground. I kept the completed conversation and the unsent draft in place, typed 120 characters, waited 30 seconds in focus, typed another 120, switched to a small test window and back, and typed 120 more. The table shows both individual-run p95s in milliseconds.

| After 100 calls | v1.23.0 | Candidate |
|---|---:|---:|
| Initial post-turn typing | 61.2 / 51.1 | 19.1 / 18.9 |
| Waited 30 seconds in focus | 56.7 / 53.5 | 19.2 / 19.8 |
| After subsequently switching away and back | 52.7 / 49.2 | 18.9 / 19.5 |

The typing problem persisted on the older build. During the final 20 seconds of quiet focus, both builds made 79 draws across two trials. v1.23.0 constructed 79 complete reports and used 7.8% of a logical processor on average across the two runs. The candidate built no reports and used 1.5%. The draw rate alone did not reveal the problem. These composer trials used a fixed order. The independent camera trials below also reverse the order.

The tracked `settle` check confirmed the effect in a third pair. The p95s after waiting were 54.1 and 19.4 ms. After switching they were 58.0 and 20.2 ms. Two earlier attempts could not activate the test window for the switch and were left out. The driver now verifies the foreground window before accepting the comparison.

## What changed

I reproduced two forms of lag. A large live tool history made the browser expensive to redraw even after the agent finished. Separately, a long streaming answer kept invalidating and laying out more Markdown as it grew. Both occupied the same UI thread that accepts keystrokes.

The following are controlled development runs, one per step, useful for attribution. The [main comparison](responsiveness.md) pools repeated trials. Timings inside another timed function overlap.

| Change | Evidence from the before and after runs |
|---|---|
| Page tools summary | After 100 calls, typing 90 characters with the drawer open built 98 complete export reports in 1,018 ms. Counting findings directly over borrowed descriptors removed all 98 builds. Input p95 fell from 44.6 to 23.3 ms. Explicit report export still includes the full trace. |
| Collapsed cards | Across 90 edits with 250 entries, making rows borrow entries and constructing details only on reveal reduced JSON pretty-prints from 714 to zero. Total row-construction time fell from 117.2 to 6.5 ms. Opening details still resolves the live call in the owning chat. |
| Permission badge | After Studio finished, 90 edits caused 1,940 tool previews and 47.4 ms of preview work. Reusing the displayed badge cut both to zero. The execution policy runs independently. The cache compares the caller, active binding, document, URL, local state, permissions, grants and denials. |
| Transcript | GPUI now reuses the viewport when only the composer or unrelated controls change. In the 250-entry pilot, row builds fell from 808 to 256, with fresh layout still allowed for changes in viewport size or scroll position. In a stable 1,000-entry chat, 90 edits rebuilt zero rows. |
| Waiting indicator | During seven seconds waiting on an agent, the old text shimmer caused 423 full draws. A scene-animated spinner beside the status cut those to 52. Host CPU fell from 21.9% to 6.7% of one core. |
| Streaming | Keeping the existing 32 ms update cadence and feeding the mounted Markdown parser directly reduced p95 from 49.0 to 37.3 ms over 889 edits. Using the native block list at the tail of a measured long reply brought it to 19.7 ms. The full document remains available to accessibility clients. |
| Live inspector | On 200 calls with about 15 KiB of arguments per call, avoiding syntax highlighting below the fold lowered p95 from 42.8 to 19.7 ms. The complete result stays available as accessible text. Scrolling down produced the selectable highlighted document. |

The scroll regression check caught a pre-existing jump when a long response was remounted after a tab switch. The new view reserves the reading position during a background parse. I checked the same text before and after switching tabs, multiline selection, return to the newest answer and a large source with only a short visible paragraph. The focused review also tightened action ownership for copy, reconnect and prompt restoration.

### Design limits

The composer still participates in the browser's layout. Editable state, task admission, cancellation, approval ordering, messages, file rights, disclosure checks and persistence keep their existing behavior. There is no event dropping, artificial tool pacing or global cache of past chats. The view holds a weak parser reference and one current permission display. Expanding a large card, reading earlier blocks inline, or inspecting JSON still does real work. The native Markdown list avoids repeated layout of earlier blocks at the tail, where typing and long streams coincide.

### Typing earlier in the current response

The separate reading check exposed a problem that the usual stream test missed. Following the latest text used a list of visible blocks. Scrolling up returned the active answer to inline layout, where incoming updates could lay out the entire answer. It affected even a stationary reader editing a draft.

I repeated the same 32-second stream, scrolled up seven times at update 1,550 and typed during the remaining 13 seconds. The following individual runs isolate the change. Screenshots were taken before and after the editing interval. The test compared the same visible paragraph and verified the exact saved draft and all 3,200 updates.

| Version | Inputs | Median | p95 | p99 | Worst | Frames over budget |
|---|---:|---:|---:|---:|---:|---:|
| v1.23.0 | 360 | 35.7 | 52.2 | 61.8 | 66.4 | 490 / 514 |
| First optimized build | 359 | 22.3 | 40.1 | 48.9 | 53.5 | 250 / 544 |
| Keep the measured list while reading | 359 | 12.5 | 20.1 | 21.3 | 22.9 | 0 / 544 |
| Also restore it on tab return | 360 | 12.7 | 20.2 | 21.8 | 22.2 | 0 / 542 |

Times are milliseconds to submission. The last build preserves the row's total height and places the visible Markdown blocks at the same offset. A newly mounted view measures through the saved reading position on its first layout. The app does not have to retain a hidden tab's Markdown view. Once the stream finishes, the reader still has the inline selection and scrolling behavior.

In the functional check, I moved up three additional times and back, switched to another tab and returned. The inspected region was pixel-identical before and after each round trip. In the last ten seconds of this stream, after returning to the tab, frame p95 fell from 26.4 to 6.3 ms. Over-budget frames fell from 211 of 250 to zero of 286. The remount itself still cost one 31.7 ms frame. The final repeated comparisons are in the [summary](responsiveness.md).

I then ran three more trials per build without screenshots. During the scrolled-back edit, p95 was 52.9 ms on v1.22.1, 55.1 ms on v1.23.0 and **19.7 ms on the final candidate**. All seven submissions over 100 ms were in one v1.23.0 trial. Its p95 was 73.6 ms, compared with 52.4 and 48.0 ms in the other two. I kept all three trials. The candidate's three p95s were 20.0, 19.5 and 19.6 ms. Its slowest of 1,122 inputs took 22.5 ms.

Frame p95 while reading fell from 28.7 to 5.6 ms. Over-budget frames fell from 1,390 of 1,715 to zero of 1,733. Typing after the answer finished took 48.6 ms at p95 before and 18.9 ms afterwards, with 360 inputs per build.

### Markdown parsing, layout and composer rendering

I ran two further rounds each of following the stream and reading earlier text. Both builds used private copies of the same checksum-verified GPUI Base crate. The extra timing hooks surround the actual Markdown parser and the text and multiline editor rendering methods. The composer was the only multiline editor. The table shows the 32-second streams while following the newest text. Each build delivered all 6,400 text updates across those two trials.

| Operation | Calls before / final | p95 ms before / final | Total ms before / final |
|---|---:|---:|---:|
| Parse appended Markdown on the worker | 3,040 / 1,402 | 1.48 / 1.50 | 2,048 / 1,178 |
| Rich text layout request | 3,093 / 1,483 | 9.83 / 1.49 | 11,430 / 398 |
| Rich text prepaint | 3,093 / 1,484 | 8.26 / 1.60 | 9,665 / 1,454 |
| Rich text paint | 3,092 / 1,484 | 6.04 / 0.67 | 6,948 / 264 |
| Composer prepaint | 3,053 / 2,697 | 0.235 / 0.162 | 313 / 220 |
| Composer paint | 3,053 / 2,697 | 0.041 / 0.024 | 64 / 42 |

These spans may overlap and exclude work outside the named methods. The app presented fewer, larger updates to the parser. Median parse duration rose from 0.60 to 0.82 ms. Fewer parses reduced total worker time, but the largest savings came from foreground text layout and painting. While scrolled back into the live answer, rich text prepaint fell from 6.83 to 1.69 ms at p95. The unchanged reply needed no additional parser calls on either build during post-turn typing. On the final build while scrolled back, 240 post-turn characters needed no new rich text layout or paint calls either.

This pass is separate from the main comparison. The first detailed v1.23.0 trial was slower than usual, including three inputs over 100 ms. Across the two streams its input p95 was 67.8 ms, versus 45.9 ms in the ordinary traced comparison. The final candidate measured 19.5 ms in both passes. The added observations and variation between trials limit comparisons across the two sets.

### Streaming, queues and outliers

The 32-second reply delivered 3,200 updates per trial. Across three trials, provider-to-UI p95 fell from 21.3 to 3.4 ms. Every update reached the UI in order. Frame p95 fell from 25.3 to 6.0 ms and 1,351 over-budget frames fell to zero. Once the stream ended, the old view spent 28.1 ms per frame at p95 as the user typed against the final document. The candidate took 3.5 ms. Median host CPU during that post-turn typing fell from 84.3% to 14.2% of a logical processor.

One 10-second candidate stream had an unexplained pause near its start. The provider and input driver continued, but the GPUI trace had a 228 ms gap. Three characters queued for over 100 ms. The slowest took 202.9 ms, including 197.3 ms before dispatch and 5.5 ms from dispatch through submission. Thirteen agent updates also waited over 100 ms. There was no measured long draw or foreground task covering this gap. The machine had about 3.5 GiB available. The evidence cannot distinguish an uninstrumented wait from external scheduling. I retained the trial, including its 130.5 ms individual-run p99. Six fresh repeats had a worst case of 24.6 ms across 1,668 candidate inputs and no such pause. One v1.22.1 post-stream character took 102.9 ms.

Across the primary, extended and doubled-payload typing matrices the candidate submitted 21,932 measured frames, none over the display budget. The three delays above were the only candidate inputs above 100 ms in 17,384 samples. These totals count each edit once, excluding overlapping concurrency subwindows, separate repeat trials and control journeys. A low frame cost alone would have missed the pause.

### Agent throughput

The agents ran at their original pace. Times are median wall seconds from the first request to the verified final response. The control journey with four approvals includes the driver's decision time.

| Work | v1.22.1 | v1.23.0 | Candidate |
|---|---:|---:|---:|
| 180 large reads | 0.99 | 1.06 | 0.66 |
| 180 modifying calls | 1.12 | 1.29 | 0.70 |
| 100 calls, drawer closed | 0.56 | 0.62 | 0.39 |
| 100 calls, drawer open | 2.18 | 2.13 | 0.40 |
| 200 calls, drawer open | 5.70 | 5.92 | 0.87 |
| 71 Studio operations | 1.09 | 1.18 | 1.08 |
| 71 Studio operations, drawer open | 1.26 | 1.32 | 1.17 |
| 71 Studio operations, four approvals | 2.07 | 2.05 | 2.00 |
| Ordinary 11-call bicycle | 0.43 | 0.47 | 0.44 |

The empty-start trusted Studio case initially took 1.19 s on v1.23.0 and 1.31 s on the candidate. I repeated it six more times on each. Across all nine runs the medians were 1.13 and 1.10 s. This comparison does not show a consistent throughput loss.

### Foreground work and durability

These are measured p95s and maxima across the full primary, extended, interactive and doubled-payload traces from the end of warm-up. Method spans overlap. The journal samples foreground tasks and views, so short work is underrepresented. The active task row ends at the last measured interaction and excludes the explicitly timed Profiles menu.

| Work | v1.23.0 p95 / max, ms | Candidate p95 / max, ms | n before / after |
|---|---:|---:|---:|
| Foreground task | 0.90 / 27.57 | 0.83 / 2.52 | 24,405 / 22,013 |
| Agent event handler | 0.018 / 4.06 | 0.015 / 2.50 | 49,313 / 49,313 |
| Schedule agents | 0.003 / 3.38 | 0.002 / 4.04 | 49,229 / 49,229 |
| Dispatch page tool | 0.70 / 27.20 | 0.63 / 1.29 | 9,763 / 9,763 |
| Finish page tool | 0.54 / 1.76 | 0.42 / 1.21 | 9,763 / 9,763 |
| Bridge message | 0.45 / 1.77 | 0.36 / 1.21 | 19,526 / 19,526 |
| Taskbar state | 0.31 / 2.51 | 0.20 / 2.23 | 10,190 / 10,190 |
| Browser snapshot | 1.34 / 2.62 | 1.32 / 2.70 | 228 / 228 |
| Chat snapshot | 0.29 / 0.57 | 0.35 / 0.59 | 569 / 546 |
| Serialize | 0.28 / 0.59 | 0.32 / 0.73 | 569 / 546 |
| Persist on worker | 3.08 / 26.29 | 2.82 / 8.93 | 569 / 546 |
| Settings save | 2.53 / 3.96 | 2.89 / 8.98 | 95 / 95 |

The four longest task spans on **each** build lasted about 200 ms. Each coincided with the native Windows Profiles menu, from mouse release until the driver deliberately dismissed it 200 ms later. The menu runs a nested Windows message loop. Its open duration cannot serve as a measure of how long it took to appear. The slowest recorded candidate task during the final save and shutdown period was 90.8 ms.

Snapshot construction still scales with stored history. It stayed under 0.6 ms here. The debounced worker, ordered messages, tool dispatch, navigation and permission decisions were left intact. The small increase in snapshot cost did not justify changing save semantics. Streaming updates feed the mounted Markdown parser at the existing cadence, while final text and approvals take their existing paths.

## Rotating the bicycle while an agent works

The page slowed during bursts of geometry requests even in standalone Chrome. The host improvements reduced the work Ternlet added. These trials did **not** reproduce a persistent slowdown that cleared only after switching applications.

The test used the public Studio application and a new scene in each run, with 97 solids, 23,424 triangles and nine motion tracks. The rig steers and pedals, turns the spokes and moves the two straight runs of the chain. It does not simulate individual links around sprockets. Two sound sources scheduled 239 events with output muted. The test checked poses, playback and geometry. Both WebView2 (159.0.4402.72) and Chrome (159.0.8154.110) used Intel Arc 7D55, D3D11 and a 609 × 724 canvas. I matched the adapter explicitly because Chrome initially selected a different GPU.

I posted a continuous drag to the verified Chromium window, including through the last response. The page reported trusted pointer events including coalesced coordinates. Chrome executed the equivalent page calls directly. The detailed sequence returned about 490 kB per run. Both Ternlet builds had Page tools open. I alternated the order of the focused wait and the focus switch in two rounds.

| Phase | v1.23.0 | Candidate | Chrome |
|---|---:|---:|---:|
| Animated baseline | 17.5 | 17.7 | 17.7 |
| Streaming text, 100 updates/s | 17.4 | 17.4 | — |
| 71 detailed page operations | 27.1 | 25.1 | 25.4 |
| First 500 ms after operations | 17.5 | 17.4 | 17.6 |
| First six seconds after operations | 17.4 | 17.5 | 17.5 |
| After 30 seconds in focus | 17.5 | 17.5 | 17.6 |
| Immediately on refocus | 17.5 | 17.4 | 17.6 |

These are p95 gaps in animation callbacks, in ms. The active intervals contained 187 / 158 / 142 gaps, with maxima of 34.7 / 40.9 / 28.3 ms. All 186 / 158 / 143 posted movements reached matching handlers, with p95 delays of 22.7 / 21.7 / 22.1 ms. The capture showed 55.7 / 56.9 / 56.8 changed images per second during work. The candidate's worst gap was longer. A difference of a few milliseconds in these short runs is weak evidence of a change to the page itself.

Ternlet's own frame p95 fell from 26.2 to 8.2 ms during the page calls. Full report builds fell from 182 to zero, pretty prints from 703 to zero and tool previews from 3,276 to zero. Over the first six seconds of recovery, the old host still built 90 reports and 1,620 previews. The candidate built no reports and 36 previews across the two runs, with frame p95 falling from 10.3 to 5.7 ms. For text streaming alone, 1,200 updates caused 718 browser draws before and 281 afterwards. Host use fell from 52.6% to 24.1% of one logical CPU.

### Visible response and remaining uncertainty

Because the bicycle is moving already, a new frame alone cannot prove that the camera responded. I repeated the drag with playback paused, spacing moves about 204 ms apart. A counted change required a matching pointer handler, a quiet region and a changed viewport before the next step. These numbers include readback. Missing observations cannot be counted as fast responses.

| Posted move to observed change, median ms | v1.23.0 | Candidate | Chrome | n before / after / Chrome |
|---|---:|---:|---:|---:|
| Before detailed calls | 30.6 | 31.2 | 30.0 | 60 / 60 / 60 |
| During text streaming | 31.3 | 30.8 | — | 60 / 60 / — |
| During detailed calls | 33.2 | 36.5 | 39.9 | 15 / 10 / 10 |
| Immediately afterwards | 30.4 | 29.9 | 29.7 | 58 / 60 / 59 |
| After 30 seconds | 30.4 | 30.3 | 30.2 | 60 / 60 / 60 |
| After refocus | 32.0 | 32.2 | 32.1 | 60 / 60 / 58 |

Four additional short trials gave active medians of 35.6 / 35.0 / 29.2 ms from 28 / 22 / 18 steps. During the short trials active p95 was 55.4 / 54.1 ms for Ternlet. This is too little evidence to claim a camera-latency win. The main post-call p95 values were 38.1 / 37.5 / 47.7 ms. Chrome had two unobserved refocus steps in the main detailed trials.

- **Focus.** With capture off and a test window fully covering the client for five seconds, animated p95 on the candidate was 23.9 ms during calls, 17.4 ms immediately afterwards, 17.4 ms after refocus and 17.3 ms after a focused 30-second wait. Both v1.23.0 and Chrome also reached 17.4 ms on refocus. During the two 30-second focused waits with continuous animation, the old host constructed 119 full reports and ran 2,142 previews. The candidate performed neither. The host still redrew about twice per second in both builds.
- **Long stream.** During a separate 19-second stream without capture, the page matched all 1,106 / 1,121 mouse moves. Host frame p95 fell from 19.8 to 9.2 ms and CPU from 76.7% to 22.5% of one core. The page itself held 17.3 / 17.4 ms at p95. A lighter 71-call trial gave page p95 of 23.0 / 23.9 / 21.8 ms. The candidate did not lead every trial.
- **GPU and collection.** During detailed calls, the median busiest sampled child 3D engine was 15.2% / 15.6% / 17.9%. Host 3D use was 4.5% / 3.5%. These counters give no indication of sustained saturation, but cannot resolve a brief scheduling stall. A separate V8 trace found a maximum of 1.8 ms for main-thread collection intervals. The candidate spent 13.9 ms in 30 such intervals during the calls, and 2.8 ms during recovery. The trace adds overhead and was excluded from the main comparison.
- **Rare delays.** In one candidate run, 240 ms into the initial paused drag before agent activity, two animation callbacks were 270 ms apart. Two steps had no separately visible change, and one noisy observation was rejected. The longest host frame was 11 ms, the page reported no long task and the capture continued receiving unchanged frames. That run also had 118 ms and 108 ms observations at first interaction and refocus. v1.23.0 had a 103 ms observation on another initial drag. These events did not coincide with a running agent.

I repeated the paused streaming sequence twice per build without capture. Across those repeats, the longest callback gaps were 29.2 ms before and 31.3 ms after optimization. All posted steps reached the page. I could not reproduce the 270 ms pause or establish whether capture contributed.

### Final animated check

I repeated the detailed 71-operation comparison on v1.23.0, the final build and Chrome. All three used the same canvas size and Intel adapter. The new build matched all 83 moves issued during the burst, with a p95 of 22.5 ms to the handler versus 21.9 ms for the 108 moves on v1.23.0. Host frame p95 fell from 27.3 to 7.7 ms. The page's animation gap p95 was 27.6 / 25.6 / 40.2 ms in this run. Chrome was considerably more variable than in the main trials.

On the final build the page returned to 17.4 ms p95 immediately after the calls, 17.6 ms after a focused 30-second wait and 17.5 ms after refocusing. In the first second of the drag after waiting, one gap between changed capture frames lasted 116.7 ms. The observer went 148.4 ms between reads, then read two frames just 1.1 ms apart. Page callbacks continued for part of that interval. The longest callback gap was 66.8 ms and the slowest pointer dispatch took 59.3 ms from posting. The input driver kept sending moves, the page reported no long task and the host's longest frame in the phase was 5.1 ms. The observation includes a real gap in page callbacks. The longer capture interval cannot establish how long the screen stood still.

I repeated the comparison in reverse build order with capture, then once without it. Neither repeat reproduced the pause. The maximum gap between changed frames on the new build was 33.3 ms during the second captured trial. Without capture, the slowest animation interval after the 30-second wait was 18.2 ms in both Ternlet builds and 18.3 ms in Chrome. All 13,474 moves across these nine final trials matched page handlers, including coalesced events.

Pooling the two final captured trials gives the following results during detailed calls. Host rendering got much faster. The short page-level timings varied and the optimized build's p95 to the pointer handler was slightly higher.

| Work during animated rotation | v1.23.0 | Final | Chrome |
|---|---:|---:|---:|
| Host frame p95, ms | 27.1 | 7.5 | — |
| Animation gap p95, ms | 26.4 | 25.4 | 30.4 |
| Posted move to handler p95, ms | 21.9 | 23.0 | 26.2 |
| Changed capture frames per second | 55.1 | 56.3 | 49.0 |
| Matched movements | 199 | 157 | 176 |

The new build's animation gap p95 was 17.7 ms before work, 17.6 ms immediately after it, 17.5 ms after waiting and 17.5 ms after refocusing. Without capture, active intervals were 24.7 / 24.1 / 25.3 ms at p95. This evidence supports a reduction in Ternlet rendering cost. It does not show that switching windows is necessary for recovery or that pointer-to-screen latency improved.

## Browser controls, cancellation and parallel agents

These timings start inside the corresponding UI handler and end at the next submitted frame. They exclude driver dwell and verification. The resize row measures frame cost throughout the drag. Each path ran twice per build. Small counts warrant maximums instead of tail claims.

| Action | Median before / after, ms | p95 before / after, ms | Max before / after, ms | n before / after |
|---|---:|---:|---:|---:|
| Tab switch while streaming | 17.6 / 16.0 | 21.1 / 19.8 | 23.4 / 20.6 | 20 / 20 |
| Tab switch with panel hidden | 15.5 / 16.6 | 18.4 / 21.0 | 21.7 / 22.5 | 24 / 24 |
| Address bar while streaming | 15.4 / 10.6 | 16.9 / 23.9 | 17.8 / 26.4 | 60 / 60 |
| Transcript wheel while streaming | 13.3 / 8.6 | 16.8 / 16.9 | 17.4 / 20.1 | 48 / 48 |
| Resize frame | 6.9 / 7.4 | 13.1 / 13.0 | 17.9 / 14.0 | 250 / 175 |
| Studio tab switch | 12.1 / 11.0 | — | 15.2 / 12.2 | 8 / 8 |
| Expand or collapse in Studio | 8.3 / 12.2 | — | 10.2 / 15.2 | 4 / 4 |
| Stop | 15.4 / 16.6 | — | 16.8 / 17.9 | 2 / 2 |

There is no uniform speedup across controls. The address-bar tail and hidden-panel tab switches were slower in these runs. With a stream in progress, opening a new tab took at most 12.9 ms on the candidate, the Agents overview 22.9 ms and theme changes 21.4 ms. During menu and profile interactions the longest frame was 15.3 ms. The page received test clicks and scrolls. A page acknowledgment includes automation and loopback overhead. It is not a paint time.

The controlled agent observed cancellation in 7.1 and 15.0 ms from the simulated press, then restarted and completed a second turn. Across two seven-second waits with Page tools open, full browser draws fell from 848 to 108 and host CPU from 26.7% to 6.3% of one logical CPU. With the panel closed and the browser idle neither build submitted frames during the eight seconds observed. Median host CPU was 1.5% and 0.6% respectively.

The two- and three-agent measurements use only the common active intervals, with a different site per tab. Each run verified 600 tool calls and 1,000 or 2,000 stream updates. The tool work finished earlier, reducing the overlap from a median 3.70 to 2.16 s for two and 3.68 to 2.19 s for three. Both ten-second streams retained their intended pace. All drafts and final responses were checked in their owning sessions.

### Editing, approval and reading checks

I ran a separate extended Studio turn with 711 successful calls. During the turn I typed, moved the caret, replaced a selection, deleted text, pasted a paragraph, opened the permission menu, scrolled the transcript, expanded and collapsed a live tool card and switched away from the tab twice. This left the expected 92-character draft and the scene with 97 objects. In this functional run the trace recorded both expansion changes, 24 wheel events and four tab switches. Screenshots were enabled, so I excluded it from the typing percentiles. The paired Studio control runs above use the same longer turn without paste screenshots.

A 2,600-update reading check kept section 1,291 at the same position while I switched tabs and returned during the stream. I checked the visible link, code block, a selection across blocks and the final text after returning to the end. A separate tab contained only a short visible answer despite the large Markdown source. During a separate 3,600-update run on the final build I selected code and prose, widened and narrowed the panel, jumped to the latest block and saw it continue to follow subsequent updates.

I also checked the highlighted inspector result after scrolling down in the 200-call case. In a separate single-call run, expanding the card and selecting **Open in Tools** populated the original tool, station, serial number and geometry. The trace contained exactly one dispatch. Opening the form did not execute the call again.

### Live Antigravity check

I asked Antigravity with Gemini Neon High to build and validate a racing bicycle on the blank Studio site in a new test profile on the final candidate. The prompt restricted the agent to that tab and its WebMCP tools. I reviewed one-off geometry and paint requests on that model. After ten minutes Studio showed a red road bike with 70 objects and 54,248 triangles. The transcript contained 47 completed tool entries, including a scene validation, four plan updates and a provider-side geometry entry. The trace recorded 43 MCP dispatches. Those counts cover different events. The timed check closed this isolated window while the agent was still working. It did not receive a final answer or establish end-to-end live completion.

The three typing bursts started 5.5, 23.5 and 41.7 seconds after the prompt. The saved 169-character draft matched exactly. Input to submission took 10.7 ms at the median, 18.5 at p95 and 19.6 at p99, with a 19.9 ms maximum. **No tool dispatch began inside those bursts.** This is a check of editing during a real provider turn. The matched loopback tests establish the effect of overlapping tool activity. The live test is separate from the animated bike and the latency comparison.

Across this run the host, WebView2 processes and provider process tree peaked at 122, 741 and 297 MiB private respectively. These peaks were sampled independently. System memory available fell to 2,963 MiB. The provider time and time spent waiting for approval are included in wall time only.

## Memory and residual work

Allocation traffic was a better clue than a single working-set reading. In a separate counted-allocator build, 120 keystrokes with the drawer open after 100 large calls requested **2,381 MiB** in the inspector on v1.23.0, including 2,313 MiB constructing reports. The candidate requested **12.6 MiB** in the inspector with no report builds. It produced 123 frames during the interval, versus 78 before. Each frame did much less work.

| Same 120-character task | v1.23.0 requested MiB | Candidate requested MiB |
|---|---:|---:|
| 152 entries, panel construction | 4.78 | 1.95 |
| 250 entries, closed-drawer row construction | 369.85 | 1.62 |
| Same chat, then open the drawer, inspector | 2,350.65 | 12.83 |
| After Studio, tool previews | 29.41 | 0 |
| After a long reply, row construction | 25.31 | 4.09 |

These counts sum allocator requests within the named scopes. Reallocations count the new request. Spans can overlap. They do not measure unique bytes, OS graphics buffers or retained heap. The live chat, provider history, recent tool results and activity records still have independent lifetimes. Removing render-time copies does not eliminate the cost of retaining legitimate data.

The next table uses ordinary timing builds. Columns show v1.23.0 / candidate in MiB. Peaks are maxima of periodic samples during the named phase, so brief spikes may be missed. The last column is the median final host private sample before closing each test process.

| Work | Host RSS | Host private | WebView private | Agent private | Last host private |
|---|---:|---:|---:|---:|---:|
| Studio, open drawer | 161 / 153 | 125 / 117 | 429 / 449 | 0 / 0 | 119 / 114 |
| 100 large calls, open | 278 / 231 | 249 / 196 | 189 / 189 | 0 / 0 | 229 / 165 |
| 32-second stream | 225 / 181 | 194 / 147 | 183 / 181 | 15 / 16 | 176 / 128 |
| Two agents overlapping | 440 / 430 | 414 / 405 | 269 / 265 | 15 / 15 | 291 / 274 |
| Three overlapping | 448 / 388 | 423 / 353 | 304 / 297 | 31 / 31 | 295 / 276 |

WebView and agent columns cover descendants of the test instance. The keyless loopback server runs in the driver. Its memory is outside these figures. An external process that exits between samples can be missed. The host can fall while WebView rises. The Studio figure above illustrates this. I observed as little as 3,099 MiB available in the main, extended and larger-payload comparisons. I did not force memory pressure or change system settings. This does not reproduce the original machine-wide low-memory condition.

### Idle CPU

Median host CPU as a percentage of one logical processor, measured over whole intervals. Short intervals are sensitive to process accounting, browser startup and cursor blinking. The first six rows use 2–4 seconds per run. Different sites have different background costs.

| State | v1.23.0 host | Candidate host | v1.23.0 WebView | Candidate WebView |
|---|---:|---:|---:|---:|
| Empty conversation | 0.0 | 1.8 | 6.5 | 6.6 |
| 152 restored entries | 1.9 | 1.4 | 5.3 | 6.1 |
| 1,000 restored entries | 2.8 | 1.9 | 6.2 | 9.2 |
| Three inactive sessions | 2.9 | 2.8 | 8.6 | 5.7 |
| Studio, drawer open, before work | 7.6 | 5.2 | 1.8 | 4.8 |
| Panel hidden | 1.5 | 0.6 | 0.5 | 0.8 |
| Studio, animated bicycle, focused for 30 s after work | 3.5 | 2.3 | 53.8 | 54.7 |

The animated scene continues consuming CPU even in a quiet browser. Across the eight brief waits after two simultaneous agents finished, median host use was 2.1% / 0.8%. The clearest effects at rest were the completed drawer and the busy indicator. Differences of one or two points on the short waits are not enough to distinguish a change from sampling noise.

### Repeated activity, restart and failed saves

I ran eight turns on each of two tabs, one streaming 400 updates per turn and the other completing 24 page calls. After each turn the test waited 2.3 seconds and checked both saved transcripts. The first four turns accumulated history. The next four started fresh chats and cleared retired history. The comparison below uses one paired series and shows the last host private sample at each stage.

| Host private MiB | v1.23.0 | Candidate |
|---|---:|---:|
| Accumulating turns 1–4 | 130, 144, 155, 164 | 112, 127, 137, 148 |
| Fresh chats 1–4 | 162, 163, 164, 164 | 144, 145, 146, 145 |
| After restart and draft restoration | 106 | 93 |
| After closing extra tabs | 107 | 92 |

Keeping more history used more memory. With equivalent content the candidate stayed within a 1.4 MiB range after warm-up, and WebView private memory stayed near 256–259 MiB. Starting fresh chats did not immediately give all memory back to Windows. Both builds restored the drafts and cleaned up the test processes. This is a bounded check for growth over repeated work. It cannot rule out a leak over days.

I separately held the candidate's disposable chat file open to force a failed save. The previous file survived. The retry succeeded before exit. I also closed the app during streaming with unsaved edits. On restart the draft matched, the interrupted answer contained 2,604 characters from 132 chunks and the provider received no duplicate turn.

### Documents and images

Two rounds reversed build order and used fresh synthetic documents and profiles. The file picker staged a 12 MiB text log, a 256-page PDF and a PNG. The fixture read and verified the requested section, generated an HTML artifact, edited it and confirmed reload. In a separate run, a document agent shared the host with 400 tool calls on another tab. The saved files, receipts, unread state, owning chats and drafts were checked.

| Input-to-submit timing, ms | Median before / after | p95 before / after | p99 before / after | n per build |
|---|---:|---:|---:|---:|
| Import typing block | 11.0 / 13.0 | 18.1 / 18.7 | 20.1 / 19.2 | 116 |
| Artifact reload typing block | 11.2 / 10.3 | 18.6 / 18.2 | 19.4 / 19.2 | 116 |
| Document turn alongside page tools | 10.7 / 11.5 | 18.2 / 19.1 | 19.8 / 20.0 | 104 |

The blocks start at the action and continue until the test sentence is complete. Only 1–3 characters per trial arrived during the exact overlap of both provider turns. The tests verify overlap and routing, with too few overlaps to estimate a separate tail. The 400 calls took 1.60–1.62 s before and 1.52–1.53 s after. Peak host private memory during this mixed workload was slightly higher at 352 versus 339 MiB.

File observations include polling and session persistence. Snapshots appeared after 322–333 ms before and 387–459 ms after, a slower result in these two trials. The longest individual candidate staging job took 115 ms on the blocking worker. Scheduling the import on the foreground thread took under 0.03 ms. Reload was observed in 377–401 ms before and 395–396 ms after. I found no material typing stall in these runs.

An attached 10,171-byte PNG and a separate 39,512-byte page screenshot both reached the synthetic provider. The test verified their distinct hashes, checked that image data URLs were absent from the saved chat and counted the retained attachment snapshot. Host private memory peaked at 118 / 117 MiB. This checks the actual capture and attachment paths on a simple fixture. It does not bound peak memory for arbitrary large images.

## Visible typing without instrumentation

The private Ternlet copies used unmodified published executables and the regular release-mode candidate. Each received the same spaced glyph sequence while the agent was active, stopping when the turn ended. Windows Graphics Capture observed a narrow rectangle over the text. Measurements across six rounds are median / p95 milliseconds to the first changed readback.

| Condition | v1.22.1 | v1.23.0 | Candidate | n in that order |
|---|---:|---:|---:|---:|
| 152 entries, idle | 28.7 / 36.0 | 28.1 / 36.1 | 28.4 / 35.8 | 144 / 144 / 144 |
| Studio, 71 calls | 29.3 / 46.3 | 30.1 / 44.4 | 29.3 / 46.2 | 70 / 62 / 54 |
| Studio, Page tools open | 27.8 / 37.3 | 29.3 / 43.2 | 26.8 / 42.0 | 61 / 65 / 60 |
| 100 large calls, Page tools open | 51.9 / 74.5 | 53.3 / 74.7 | 30.4 / 50.5 | 139 / 144 / 21 |

The clearest visible improvement was with large tool payloads. The 21-sample candidate p95 is sensitive to individual observations. In Studio the readback evidence is mixed, with little change at idle or with the drawer closed. These capture-inclusive results exceed the internal timing targets. The two endpoints should be evaluated separately.

One noisy observation was rejected on v1.22.1 and none were missing from the completed public or ordinary candidate runs. A v1.22.1 Studio turn took 11.6 seconds with most of that time in the first batch. Its completed glyphs were retained. One v1.23.0 run waited at a real approval card after 27 reads. I retained the failed test locally and repeated it on a fresh profile. Only complete turns with the requested operations and exact drafts are compared.

**Probe cost.** Repeating the same observation on the instrumented candidate yielded medians of 29.2 / 29.2 / 28.2 / 31.4 ms in table order (144 / 56 / 59 / 19 observations). The observed differences from the normal candidate ranged from −0.1 to +1.4 ms, with a noisy large-call sample rejected. Timing varied across runs, so this measures possible perturbation without isolating an exact overhead. The ordinary candidate has neither the application hooks nor the heap counter.

## Functional verification

- The Rust workspace passed 426 tests, with four explicitly opt-in live-provider tests ignored. Clippy completed with existing warnings, none pointing to changed lines. The release executable and debug build compiled with the lock file and the repository's normal optimizations.
- Node passed all 79 WebMCP, parallel and Canvas checks. Python passed the 3 file-model, 11 Studio protocol and 32 benchmark checks. The Canvas browser suite ran with one worker in standalone Chrome and passed 131 tests.
- All 17 native parallel journeys ended with a recorded pass. They covered overlapping operations, approval routing and ordering, task limits, navigation, queued and active cancellation, private tabs, Canvas, history and migration, same-site sharing, an external client and a real one-minute disconnect and reconnect.
- All seven native browser journeys passed. They exercised 0, 5, 10, 11, 50 and 350 favorites plus an agent with an attachment. The local practice page and local-file reload checks passed. I repeated the latter with full JSON serialization after the original PowerShell check emitted a depth warning. Both runs verified that the external client could not discover a private document or invoke a private file operation.
- All seven permission and eight agent-file journeys passed, including revocation, declined clipboard requests, disclosure, failed settings saves, attachment recovery, local WebMCP, artifacts and drag and drop. These suites use the debug executable. Their results are excluded from the speed comparisons.
- Three of those journeys first failed on fixed coordinates. The longer worktree path wrapped to a third line. The screenshots showed the wrong radio button or no sharing action. I used the original journey methods on fresh profiles with the following logical y coordinates adjusted and the original assertions intact. The workspace upgrade used 538 for Ask and 562 for Allow. Revoke during review used 670. Trust WebMCP used 534. The unmodified suite assumes the shorter path. Always inspect the native calibration images before repeating these cases.

The full native suites and Canvas browser run preceded the final scrolled-back reading change. That last product change touched only the transcript view. I reran the Rust workspace, Clippy, Node, Python, both normal builds and the focused benchmarks afterwards. Ruff and the formatting checks for the new Rust files passed.

I then ran three further checks on the final ordinary release executable. Its hash matched the one used by the uninstrumented reading test. The 480-character draft, all 3,200 updates and a pixel-identical comparison of the visible passage in section 1,481 passed. The parallel journey restored the draft and interrupted approval on restart without resuming the tasks. The agent kept its own attachment and page while excluding the unrelated page. The browser restored favorites, pins, tab order and selection.

The test-only observer keeps static event labels, timing, GPUI type names and numeric counts. The aggregate data omits paths, typed strings, page contents, request arguments and provider messages. Test profiles and screenshots stay local.
