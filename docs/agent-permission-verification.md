# Agent permission verification

Windows desktop, 20 December 2026. The comparison build was Ternlet v1.22.1 at `c6aa4ee`. Each native run started a separate development executable, isolated Ternlet profile and WebView2 data directory. Live runs used existing provider logins and synthetic projects. No provider permission settings were written by the test harness. The [provider matrix](agent-permission-providers.md) distinguishes installed adapter inspection, live requests and fixtures.

## Reproducing the original interruption

In a blank [Kinetic Studio](https://thomasrohde.github.io/kinetic-studio/?new=1) project, ask Antigravity for `studio_describe` with topic geometry, `scene_inspect` with detail summary, and one `scene_apply` to create a red cube. The [desktop driver's probe](../tests/permissions/desktop.py) contains the exact prompt.

| Live Antigravity 1.5.18 | Website calls | ACP requests | Auto-forwarded | Ternlet automatic | Ternlet reviews | Visible cards | Duplicate questions | Completed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| v1.22.1 with automatic reads | 3 | 3 | 0 | 2 | 1 | 4 | 1 | 3 |
| New Balanced | 3 | 3 | 3 | 2 | 1 | 1 | 0 | 3 |
| Final Balanced on Studio 2.0 | 3 | 3 | 3 | 2 | 1 | 1 | 0 | 3 |

The old UI asked about both reads at the provider boundary. The edit prompted first at the provider, then again at the website. In Balanced only the actual edit needed a user decision. The final rerun on Studio 2.0 also went from an empty scene at revision 0 to a single red cube at revision 1. In a separate timeout trial the provider stopped waiting before the configured Ternlet timeout. The unanswered edit disappeared without changing the scene.

The native Codex ACP and OpenAI Chat Completions `gpt-4.1-mini` probes each completed three website calls with two automatic reads and one edit card. Claude Code ACP made four attempts, including one failed inspection followed by a successful retry. Three calls completed and one edit required review. None of those three providers issued an ACP permission request in these runs.

## Live Antigravity bicycle

The independent runs used **Gemini Neon High**, the [modelling prompt](agent-permissions.md#try-a-modelling-session-in-kinetic-studio) and fresh projects. Ask added a limit of 14 calls with at most two geometry evaluations. Balanced and Trusted used the same unbounded prompt. In Trusted the user selected **Trust for browser session** before the task. This comparison measures real work with different plans. The fixed workload below isolates mode changes.

| Mode | Website calls | ACP requests / forwarded once | Ternlet automatic | Ternlet reviews / visible cards | Duplicate questions | Final revision | Result |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Ask | 14 | 14 / 14 | 0 | 14 / 14 | 0 | 3 | 62 objects, 52 solids, 44,900 triangles |
| Balanced | 50 | 50 / 50 | 44 | 6 / 6 | 0 | 5 | 72 objects, 63 solids, 45,078 triangles |
| Trusted | 58 | 58 / 58 | 58 | 0 / 0 | 0 | 5 | 65 objects, 58 solids, 74,332 triangles |

All three produced a racing bicycle and reported valid final scenes with no invalid or unavailable geometry, warnings or issues. The counts come from the live Activity panel, completed Website tool entries and the resulting scene. A completed call means the tool returned a result. It can contain a domain error. Balanced attempted six edit batches, including a repeated drivetrain batch, and committed five. Ask and Trusted committed three and five edits respectively. No operator denial was needed on these runs.

| Actual website tool | Ask | Balanced | Trusted |
| --- | ---: | ---: | ---: |
| `studio_describe` | 4 | 4 | 4 |
| `scene_inspect` | 1 | 7 | 7 |
| `geometry_eval` | 2 | 28 | 37 |
| `scene_apply` | 3 | 6 | 5 |
| `scene_validate` | 2 | 2 | 2 |
| `scene_capture` | 2 | 3 | 3 |

Provider planning updates are excluded. Balanced and Trusted each also recorded one interrupted provider-side start with no corresponding permission request or website invocation. Those starts were not counted as website calls. Matching their names to a later call would not establish identity.

### Additional run after the Studio 2.0 deployment

The site changed from [12 registrations](https://github.com/ThomasRohde/kinetic-studio/blob/f7eafa6cc18ffee32d137481b8816cc6605b972f/src/agent/tools.ts) to [15 registrations](https://github.com/ThomasRohde/kinetic-studio/blob/d1695dfc9fb945410956d423f70fb07f20b7047f/src/agent/tools.ts) during testing. The same unbounded prompt with a new session grant on the new version produced a fourth bicycle. The live Activity panel recorded 64 tool decisions, 59 automatic, 64 ACP requests, 63 automatically forwarded, five Ternlet reviews, one provider review, six total cards and zero explicit blocks. One edit required both reviews. There were 63 completed receipts and one failed material call. The agent recovered, refined the model and reported a clean validation at revision 10 with 70 objects, 59 solids and 56,428 triangles.

One 20-command creation batch had an uncertain effect. Material edits containing `shareAs` triggered possible external-effect reviews. The [surface editor](https://github.com/ThomasRohde/kinetic-studio/blob/d1695dfc9fb945410956d423f70fb07f20b7047f/src/surface/author.ts) uses that field to name a shared material. A generic website tool can use sharing fields for an external transfer. Ternlet conservatively asks. One provider-side material request did not qualify for verified forwarding. Its exact correlation failure was not recorded. Only the matching user-visible operation and a one-time provider answer were observed. No site-specific exemption was added.

## Fixed workload with the real website

The [scripted model](../tests/permissions/kinetic.md) used the browser and the real deployed tools with no provider credentials. It checked the result of each batch, project identity, selection of expected objects, revision, validation and camera. Each run finished at revision 4 with 97 solids. This route has no ACP boundary.

| Configuration | Verified successful calls | Automatic | Visible cards |
| --- | ---: | ---: | ---: |
| v1.22.1, automatic reads | 11 | 7 | 4 |
| Ask | 11 | 0 | 11 |
| Balanced | 11 | 7 | 4 |
| Trusted with session trust | 11 | 11 | 0 |
| Custom with website reads off, then one read, session reads and saved application edits | 11 | 8 | 3 |

The edit count includes three scene batches and camera setup. The final Windows development build repeated the session-trust run on Studio 2.0. All 11 calls were verified, with 11 automatic decisions, zero reviews and the same 97 objects at revision 4. An additional blocked trial stopped at revision zero after the first three reads. The operator blocked the application while the 61-command batch awaited review, then unblocked it. The original operation did not resume.

## Other native checks

- [Permission journeys](../tests/permissions/README.md) cover conversation and task scope, saved rules, blocked retries, an unwritable profile, clipboard requests, browser argument review, Trusted folder limits and a private document marker withheld from a trusted site.
- [File journeys](../tests/agent-files/README.md) cover read-only folders, denied and approved diffs, revocation, restart, generated HTML, user-initiated preview, equal-size reloads and explicit local WebMCP grants.
- [Parallel agent journeys](../tests/parallel/README.md) cover two simultaneous reviews, identical URLs and tool names, stopping a different owner, tab attachments, blocked applications, navigation, duplicate tabs, protected pages, external MCP and built-in Canvas.
- Light and dark themes were checked at 150% scaling with the minimum 320 logical pixel dock and a wider panel. Keyboard focus, menu clipping, multi-page changes and Activity were inspected on the running application.

## Automated results

The [verification commands](../tests/permissions/README.md) ran in the dedicated Windows worktree with a normal long temporary path. The locked Rust workspace passed 423 tests. Four opt-in live tests stayed ignored. The native provider measurements above ran separately. The JavaScript suites passed 79 tests and the Python suites passed 3 agent-file tests and 11 Studio fixtures. Clippy finished with warnings. The release-configuration compile check passed. All 15 new Rust modules passed rustfmt. Workspace-wide formatting still reported the same 29 files as a clean source snapshot of `c6aa4ee`.

Screenshots are retained locally under the disposable run directories. Raw provider logs, synthetic profiles and application state are excluded from source control.
