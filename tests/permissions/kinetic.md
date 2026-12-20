# Kinetic Studio permission checks

Use a distinct disposable profile, project, chat and run name for every test. The browser visits the [public Studio](https://thomasrohde.github.io/kinetic-studio/?new=1). The app consumes `?new=1` and removes the query. Wait for the blank project's tools. The fixture checks the 12 original names. The 2.0 deployment advertises 15 tools. No local files, clipboard access, code execution or export are needed.

## Protocol check

Run `python -B tests/permissions/kinetic_test.py` from the repository root. This uses synthetic replies and a temporary loopback HTTP server. It checks the ordered batch, revision changes, counts and fail-closed paths without opening a browser or contacting a provider.

## Native run with a scripted model

Build the Windows debug app and install the prerequisites for [the native driver](../agent-files/native.py). Launch [desktop.py](desktop.py) in a terminal and keep it open.

```powershell
python -B tests/permissions/desktop.py kinask --launch --bike --mode ask
```

Open the agent panel if needed. Confirm Direct API, the blank project and the tool inventory, then send the exact [fixture prompt](kinetic.py) from a second terminal.

```powershell
python -B tests/permissions/desktop.py kinask bike
```

Approve eligible requests once and count the visible cards. Capture the finished scene while the app is open.

```powershell
python -B tests/permissions/desktop.py kinask "snap scene" close
```

Repeat with distinct run names for `balanced` and `trusted`. For a trusted run, record the scope and timing of any trust grant, including whether the first card established it. Keep the application path scoped to `/kinetic-studio/`. To compare with the earlier build, put its executable at `target/permission-runs/baseline.exe` and add `--baseline`. The old read-only switch is off for Ask and on for other modes. That switch alone provides no trusted session.

The responder accepts a single keyless model named `fixture` on an ephemeral IPv4 loopback port. It only returns the following calls. The real page executes them through Ternlet's usual policy and WebMCP bridge.

| Direct API exchange | Requested work | Expected revision after success |
| --- | --- | --- |
| 1 | `studio_describe` geometry, `scene_inspect` summary, `geometry_eval` tire | 0 |
| 2 | `scene_apply` frame and spoked wheels | 1 |
| 3 | `scene_apply` drivetrain, bars, saddle and pedals | 2 |
| 4 | `geometry_inspect` tire and `scene_inspect` selected parts | 2 |
| 5 | `scene_apply` paint and lighting | 3 |
| 6 | `camera_control` set | 4 |
| 7 | `scene_validate` all solids and `scene_capture` view summary | 4 |
| 8 | Check the last replies and finish | 4 |

Inspect `target/permission-runs/<name>/model/summary.json` for `state=complete`, `index=8`, `requested=verified=11`, `revision=4`. Expect seven reads, four edits and 97 solids. A denied or inconsistent reply stops the sequence before further batches. Per-request JSON records contain counts, operation names and status. They exclude arguments, project IDs, page contents and raw replies. The final camera check uses metadata. The native screenshot is the visual evidence. Scene validation checks topology and finite transforms, with no collision or fabrication analysis.

Count Ternlet decisions, visible cards, automatic decisions, repeated prompts and successful calls separately using the UI and permission activity. Keep baseline and new runs separate. This lane has no ACP provider permission requests. The scripted turn cannot establish Antigravity integration or predict a real model's choice of calls.

## Live provider

Launch with a new run name and `--live antigravity` in place of `--bike`. This uses a real provider and may consume quota. Confirm the selected provider and mode, then enter this synthetic request in a fresh chat.

> Use only this blank Kinetic Studio tab's WebMCP tools. Build a detailed road racing bicycle with a frame, spoked wheels, drivetrain, drop bars, saddle, realistic materials and a suitable camera. Inspect, refine and validate it. Do not remove anything, export, navigate, access files or run shell commands.

Repeat in each mode. Record actual provider requests as well as Ternlet decisions, card counts, grants, duplicate prompts, unavoidable reviews and completion. Preserve the exact reason for any provider failure, with secrets removed.

## Effect checks

The [Studio registrations](https://github.com/ThomasRohde/kinetic-studio/blob/f7eafa6cc18ffee32d137481b8816cc6605b972f/src/agent/tools.ts) and [command schemas](https://github.com/ThomasRohde/kinetic-studio/blob/f7eafa6cc18ffee32d137481b8816cc6605b972f/src/core/schema.ts) describe the audited build. The deployed page may change. Recheck its inventory when rerunning.

* The six inspection tools in exchanges 1, 4 and 7 declare read-only. Capture can also return an inline viewport image. This test requests a summary.
* `scene_apply` accepts mixed batches. Check every command, including an operation hidden behind an ordinary first edit or a harmless label. `remove` can delete descendants, `removeMotion` deletes a track, and a geometry patch of `null` can remove a solid. The compact discovery schema leaves some nested fields open. A reversible batch does not make deletion safe to auto-approve.
* `camera_control` can frame the view or persist a patch. `timeline_control` changes playback. `motion_define` creates or replaces tracks.
* `scene_history` lists history or changes it via undo and redo of eligible agent edits. `project_export` prepares a download for human review. Neither is exercised by this bicycle turn.

The [2.0 registrations](https://github.com/ThomasRohde/kinetic-studio/blob/d1695dfc9fb945410956d423f70fb07f20b7047f/src/agent/tools.ts) also include `simulation_control`, `asset_import` and `material_apply`. All three declare a change. Check [simulation operations](https://github.com/ThomasRohde/kinetic-studio/blob/d1695dfc9fb945410956d423f70fb07f20b7047f/src/simulation.ts) for cancellation, reset and discarding a recording. The [surface editor](https://github.com/ThomasRohde/kinetic-studio/blob/d1695dfc9fb945410956d423f70fb07f20b7047f/src/surface/author.ts) can replace an image or clear a map using a null patch. The classifier tests include imports, reset, object removal and null patches. The bicycle fixture still uses only the original modelling operations.
