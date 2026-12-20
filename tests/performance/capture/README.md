# Window composition probe

From the worktree root on Windows 10 2004 or later, run
`tests\performance\capture\build.cmd`. This uses the x64 Visual Studio C++ tools
and Windows SDK 10.0.19041 or newer. The worker goes into
`target\performance\observe.exe`. The driver uses the benchmark's existing
Python dependencies, pywin32 and psutil. Use CPython 3.10 or later.

Import from a driver under `tests/performance`. Pass the top-level HWND of an
already verified test process and a rectangle in physical **client** pixels.
Width and height are each limited to 1024. Keep the window size and DPI fixed.

```python
from capture import observe
from time import perf_counter_ns, sleep

with observe(ui.pid, ui.hwnd, (x, y, width, height)) as frames:
    sleep(0.25)  # quiet baseline
    dispatched_ns = perf_counter_ns()
    rotate_test_scene()
    sleep(0.25)  # let the last frames arrive

# Read after exit. Reject unrelated changes during the quiet period first.
changes = [f for f in frames if f["observed_ns"] >= dispatched_ns and f["changed"]]
```

Ternlet must run from `target/permission-runs/<run>/ternlet.exe`. For Chrome
or Edge, also pass `profile=path`. It must be an existing directory beneath
`target/permission-runs` matching the process's single absolute
`--user-data-dir=...` argument. The Python driver pins the checked process
with an inherited handle. The worker checks ownership again before starting
and as frames arrive. Use the Python entry point, since the worker relies on
these inherited handles. The driver waits for a baseline frame and sets a
safety limit of 30 seconds by default (`max_ms`, at most 120000).

The worker requests only that window, omits the pointer and leaves the system
capture border enabled. It never brings the target forward. At most 16
horizontal scanlines from the rectangle are copied into a single staging
texture. Only timing and count data leave the worker.

| Field | Meaning |
|---|---|
| `frame_ns` | [Windows Graphics Capture SystemRelativeTime](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture#acquire-capture-frames) converted from 100 ns units to nanoseconds, on the same QPC clock as Windows [perf_counter_ns](https://docs.python.org/3/library/time.html#time.perf_counter_ns). |
| `observed_ns` | QPC immediately after readback and comparison. Use this for first observation. On some systems `frame_ns` leads readback and is useful only for cadence. |
| `samples` | Number of pixels compared, width times the lesser of 16 and height. |
| `changed` | Pixels with a difference of at least four levels on any RGB channel from the preceding sample. Zero for the baseline. |
| `bright` | Pixels with mean RGB of at least 128. Use `bright / samples` for a separate black/white marker check. |

These are observations of composed window content. They cannot establish
physical display latency or distinguish a missed capture from a missing
presentation. Use a scene region containing moving edges and exclude
unrelated overlays. Report absent responses, baseline noise, the chosen
minimum change count and any large delivery gaps. Check foreground state
separately. Compare equivalent runs with and without capture to estimate
probe overhead.
