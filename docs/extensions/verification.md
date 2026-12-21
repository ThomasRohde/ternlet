# Windows verification • Ternlet Extensions

21 December 2026. These pre-release checks for v1.24.0 ran in a dedicated worktree based on [v1.23.2](https://github.com/ThomasRohde/ternlet/releases/tag/v1.23.2) at `5a27b8a`. The native checks used development binaries, local synthetic pages and disposable profiles. The regular browser installation and profile stayed untouched. See [how to try it](README.md) and [test reproduction](../../tests/extensions/README.md).

![Repaired, installed panel with the three saved homes](screenshots/repaired.png)

## What ran in the browser

Windows, GPUI and WebView2 at 150% display scaling. The screenshots are native window captures, reduced for viewing. The automated extension journeys used a 1360 × 848 logical-pixel client, extended to 1060 high for the repair and history checks. No browser mockup was used for the native evidence.

| Journey | Observation |
|---|---|
| 1–2. Create and try | The local Direct API script received a sentence, inspected the actual page, created a draft through `ternlet_local_extension`, validated it and tested an input and a different fictional row in the [preview](screenshots/first-preview.png). The trial required a separate access decision. A home saved in the trial did not appear on disk before installation. |
| 3–4. Edit and keep | The pencil selected the extension for the conversation. The scripted agent inspected the selected version, patched the source, tested a renovation value and left the new version for review. The previous installation stayed active until the user accepted it. The kept app used the whole dock without the conversation. |
| 5–7. Follow the site and restart | Saved Strandgade 42, Toldbodgade 8 and Havneholmen 16 across two tabs and an in-tab navigation. Reopened the copied browser using the same profile and port. The shortlist and both changed financing controls persisted. Opening the panel and viewing the saved comparison caused zero model requests. |
| 8–11. Update, roll back, revoke, repair | Updated v1 to v3. A live price reduction changed the estimate. A renamed field exposed [the missing price](screenshots/repair.png). The repair used a fresh DOM inspection and an explicitly reviewed two-layout selector. The new v5 read 4,195,000 kr. [Restored v1](screenshots/history.png) and revoked access. The enabled flag cleared, the grant became null and the three records and settings matched the saved values after each step. Source revisions can skip because entering edit mode creates a draft. |
| 12. Browser extension | [Workspaces](screenshots/workspaces.png) listed three regular listing tabs, excluded Canvas, [saved a workspace](screenshots/workspace-saved.png), switched to the second tab and restored the closed third after a native confirmation. The test read the saved session after shutdown and found exactly four tabs, including Canvas. Also exercised the toolbar, [command palette](screenshots/palette.png) and [page menu](screenshots/context-menu.png). |
| 13. Structured app | Installed The Island Line from built-in Canvas, opened it from [the shared manager](screenshots/canvas-manager.png), changed the [fare in the sidebar](screenshots/canvas-island.png) and switched between the Canvas and executable companions. Canvas retains its own grant manager and custom-script exclusion. |
| 14. Browser and agent compatibility | Ordinary site navigation, existing agent turns, native Canvas authoring, library changes, connection review, redacted inspection and export, new-tab placement and restart all ran in isolated profiles. The browser workspace tests also covered multiple concurrent agent turns, local files, office documents and existing WebMCP behavior. |

**What the script does.** [The loopback fixture](../../tests/extensions/fixture.py) supplies the designs and the sequence of calls. It uses actual page tools, IDs, revisions, previews, test steps and persisted state. The browser has no branch for any of the examples. The deterministic provider demonstrates the authoring path and repeatability. It cannot establish how well a model will design an arbitrary application.

**What a real model did.** From an empty profile on the loopback listing, GPT-4.1 via Ternlet Direct API inspected the site and [generated this working calculator](screenshots/live-preview.png). It read the current field row synchronously. I made the v1 getter synchronous for already-delivered data. No one edited the generated package. I installed and reopened that source with the provider offline and without the key. Its slider produced [(4,295,000 + 300,000) / 105 = 43,762](screenshots/live-slider.png) and [(3,695,000 + 150,000) / 87 = 44,195](screenshots/live-second-home.png), rounded to whole kroner. These are illustrative figures. This smaller generated design is separate from the scripted Property Advisor. The full edit, rollback and repair sequence used the scripted provider.

**Model limitations.** GPT-4.1-mini initially proposed a script where the label reader was sufficient. I declined the script. Another attempt guessed selectors and a follow-up attempted a second draft with incomplete wiring. This prompted stronger guidance, an explicit switch for making a separate app, selector-match reporting and fictional field events for testing. Model output still needs review. Other live providers were not exercised.

## Additional integration checks

- **Kinetic Studio** ran the local build of Studio at `b92bce3` on a new Atlas project. It advertised 18 native tools. The scripted agent requested inspection, material, camera and timeline tools. I read the selected bearing, [applied copper](screenshots/copper.png) and verified the model advanced from r5 to r6. Changing selection during review caused a [stale selection rejection](screenshots/stale-selection.png). I resynchronized and adjusted the [exploded view to 65%](screenshots/studio.png). The Studio build is available locally under `target/kinetic-studio/dist`. A separate source checkout needs its own build.
- **Two panels on one site** used a declarative listing reader and a separately saved custom heading script. I reviewed the script, [approved its binding](screenshots/custom-tool-review.png), then allowed a single invocation that returned “Toldbodgade 8”. No generated script was enabled for Canvas.
- **Optional AI** required native review of the proposed comparison. Approval prepared [an unsent draft](screenshots/draft-prompt.png) with the three chosen homes and their costs. The agent remained offline.
- **Private browsing** hid the installed companion and disabled extension access on [the same listing](screenshots/inprivate.png). The regular profile retained its state.
- **Export and import** used the Windows file dialogs. Exported source matched the installed package. The import had a new identity, disabled draft status, no grant and no saved homes.
- **Runtime recovery** verified blocked access to the parent document, ambient web storage, an ungranted tab list, local files, RTC and a network request. A deliberately thrown error reached the diagnostics report. A healthy preview worked after closing it in the same process. These focused checks do not constitute an independent security audit.

## Native timing

The [timing driver](../../tests/extensions/performance.py) follows the [responsiveness work](../responsiveness.md) and uses the same kind of Windows capture evidence. The comparison build was compiled from a clean Git archive at 5a27b8a, with the same release profile and lockfile. Both binaries ran in local test directories with three listing tabs and one Canvas tab. Neither used instrumentation or debugging ports. The first measurements preceded the reading-list sample correction. The extension runtime did not change between that run and the final build. The initial driver copied the executable before every launch, outside the measured interval. The warm-start check and launcher reuse identical copies.

**First pass.** Three process launches per configuration, alternating orders. Four page switches per launch. Values are medians, with [all samples](measurements.json) included. The two empty profiles began fresh, the installed profiles had already made a test installation. The original process ID was no longer available for the last two-extension restart. The driver now compares both ID and creation time, as it does for input. The missing launch was repeated in the same profile.

| Configuration | HWND (ms) | Site script (ms) | Tab (ms) | Main / tree RSS (MiB) | Processes | Tree CPU (% of one core) |
|---|---:|---:|---:|---:|---:|---:|
| Unchanged release | 1,513 | 2,676 | 129 | 111 / 728 | 10 | 1.8 |
| New build, empty | 1,901 | 3,142 | 98 | 111 / 729 | 10 | 0.6 |
| Property Advisor inactive | 1,454 | 2,857 | 115 | 113 / 731 | 10 | 3.0 |
| Two inactive | 1,661 | 2,804 | 113 | 114 / 737 | 10 | 3.0 |

**Warm startups with the final binary.** I repeated startup on the four prepared profiles in two groups of four rounds. Each profile occupied each launch position once per group. These are medians of [eight new processes per configuration](warm-start.json).

| Configuration | HWND (ms) | Site script (ms) | Site script range (ms) |
|---|---:|---:|---:|
| Unchanged release | 474 | 1,296 | 1,137–3,947 |
| New build, empty | 531 | 1,538 | 1,161–3,005 |
| Property Advisor inactive | 637 | 1,564 | 1,168–1,950 |
| Two inactive | 629 | 1,547 | 1,166–2,396 |

The empty build's median site script was 242 ms later than the unchanged release. One and two inactive extensions added 26 and 9 ms respectively over that empty build. All four ranges overlap. The second group alone put the empty build 53 ms behind the baseline for the script and 10 ms ahead for the window. Treat the observed startup difference as unresolved. There was no additional process for an installed but inactive extension.

To isolate the library's contribution I also timed 21 reads each of an empty directory, one installed sample and two installed samples in the unoptimized Rust test binary. Median times were 0.011, 0.493 and 0.852 ms respectively. The private stores were deliberately malformed. Loading the library still recovered every enabled source and left the private bytes untouched. This measurement excludes process creation, startup rendering and the rest of the profile. Reproduce with `cargo test -p ternlet --bin ternlet startup_loads_installed_sources -- --nocapture`.

**With the panel open.** Median 710 ms to the visible estimate and 65 ms to close, four samples each. Opening creates a fresh isolated controller and disposing it releases the panel. Six tab switches measured 98 ms to the page. Five switches to previously captured addresses took 107 ms to both the page and matching panel. Four dock resizes took 74 ms. A live price change took 251 ms, or 294 ms during a scripted seven-call agent turn. The local financing slider took 49 ms and 44 ms respectively. Each price change and slider interaction was measured once. The active tree had 12 processes, 885 MiB summed RSS and 3.0% of one core. The additional active controller has a measurable resource cost.

**Error case.** With a deliberately throwing draft the median of four switches was 126 ms. The tree measured 12 processes, 857 MiB summed RSS and 4.2% of one core. Closing the failed panel and creating a healthy one succeeded without a browser restart.

**Interpretation.** Startup uses process launch to detection of a native window and to the loopback server finishing the first listing script. Window detection can add up to a 100 ms polling interval. The page response does not imply first paint. Input timings include PrintWindow, image conversion, pixel checks and scheduling. CPU was sampled over 2.5 seconds per run. Summed working sets can double-count shared pages. One inactive-app tab switch took 373 ms. Both binaries logged the same GPUI follow-up frame warning during startup. There was no observed crash. These short runs do not establish tail latency, memory behavior over days or exact monitor frame times.

## Builds and checks

| Local check | Result |
|---|---|
| Rust workspace, locked dependencies and offline resolution | Debug workspace and optimized Windows `ternlet.exe` built successfully. No new Rust dependency. |
| `cargo test --locked --offline --workspace` | 442 passed, 0 failed, 4 ignored. Includes 13 extension tests covering validation, revision conflicts, portable packages, data retention and migration, startup with damaged private stores, profiles, tool bindings, document identity and the private authoring channel. |
| `cargo clippy --locked --offline --workspace --all-targets` | Exit 0. Existing style and lint warnings remain. No diagnostic pointed to a new extension module. No blanket lint suppression was added. |
| Rust formatting | `rustfmt --check --edition 2024` passed on all new modules. `cargo fmt --all -- --check` exited 1. The clean release had 429 diff groups in 29 files. The worktree had 424 groups in the same 29 files. I left unrelated formatting alone. |
| JavaScript contracts | 7 SDK, field-reader and example checks plus 27 existing WebMCP, local bridge and parallel fixture tests passed. |
| Canvas | 52 unit tests and 131 headless Chrome tests passed. Separate native WebView2 checks passed for the bundled editor, library, installation, restart, connected website and missing-dashboard recovery. |
| Existing Python performance harness | 32 passed. The native measurements above are additional. |
| Native extension acceptance | All three scripted programs passed, including diagnostic error recovery. Both local launcher checks passed. The agent launcher smoke test checks startup without sending a model request. |
| Repository | `git diff --check` passed on the pre-release changes. |

The four ignored tests are the existing optional live Claude picker, Codex ACP, Codex executable and multimodal vision checks. They require separate provider installations or explicitly selected authenticated live sessions. They were left out of the deterministic workspace run. Direct API was tested separately above. No external desktop agent, marketplace or public host was required for the local demonstrations.

## Review and fixes

- **Authoring and focus.** An early follow-up inserted text before a prepared prompt. The corrected composer places the caret at the end. Connected trials and installed stores stay out of agent inspection. One-time permissions expire and are checked again before dispatch. Interrupted and stale requests release their pending host work.
- **Confirmation of saved data.** The first Property Advisor deferred both financing changes and explicit shortlist writes. Explicit saves now send the storage request immediately. The panel only confirms the change after the write succeeds and preserves the previous list when it fails. A regression test forces rejection and retry. The native journeys passed again with that version.
- **Window and lifecycle.** The review covered inactive tabs, the agent/Canvas dock, in-flight operations, revocation, source selection, navigation, keyboard dismissal, failure recovery and appearance. I adjusted the native loading state, review and editing controls, checked light and [dark rendering](screenshots/final-dark.png), then opened Workspaces through the [native context menu](screenshots/context-menu.png) and filtered down to the three listing tabs. The extra Studio tab disappeared from the filtered list.
- **Canvas compatibility.** The original hidden harness timed out on the external MCP creation approval. I repeated it visibly with a longer manual approval window. The site test also needed tab-specific switch approvals and the separate Canvas site grant on Harbor Books. The permission checker correctly treats the word “book” as a possible external transaction even with a non-destructive hint. The old sample's `save_book` and `bookId` triggered that rule. The fictional shop and the matching new template now use `add_to_reading_list` and `titleId`. No permission rule changed. The updated native run verified cancellation, a single authorized save of *Field Notes*, loss of the source after navigation and reconnection. Existing saved documents were not rewritten. Copies using the old example contract need a fresh template or an explicit edit and review.
- **Test environment.** The sandboxed Rust toolchain failed at startup, so the local Windows toolchain ran in the worktree. Offline npm installation lacked a cached tarball. Installing the lockfile with scripts disabled succeeded. Early native runs exposed flaky coordinates, timing and old process IDs. The launcher's first smoke run found a Python module name collision with the permissions harness. The corrected import path selects the extension driver. No provider credential or regular browser profile is required for the scripted tests.

## Remaining limits

The dock hosts one executable panel at a time. Site integrations depend on the current document and the site's actual contracts. Incompatible store versions require a separate copy. Rollback restores source and preserves current data. There is no transactional cross-version data migration. Renderer suspension and resource limits are best effort. A live panel can be expensive. See [the security boundaries](security.md) before granting any private page or tab access.

The test machine used a single 150% display scale. The matrix did not include other DPI settings, screen readers, prolonged soak testing or deliberate renderer process termination. The authoring agent's inspection is a bounded report from an untrusted preview. Check any generated app against the site before keeping it.
