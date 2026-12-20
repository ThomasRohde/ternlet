"""Sparse Windows Graphics Capture for one already-isolated test window."""

from contextlib import contextmanager
import os
from pathlib import Path
import subprocess
from time import perf_counter_ns

import psutil
import win32api
import win32event
import win32process


TARGET = Path(__file__).resolve().parents[3] / "target"
OBSERVER = TARGET / "performance" / "observe.exe"


def _validate_target(pid, hwnd, profile):
    if pid <= 0 or not hwnd or win32process.GetWindowThreadProcessId(hwnd)[1] != pid:
        raise ValueError("Expected the test process's top-level window")
    root = (TARGET / "permission-runs").resolve(strict=True)
    process = psutil.Process(pid)
    image = Path(process.exe()).resolve(strict=True)
    if profile is None:
        if image.name.lower() != "ternlet.exe" or image.parent.parent != root:
            raise ValueError("Expected a disposable Ternlet copy in target/permission-runs/<run>")
    else:
        if image.name.lower() not in ("chrome.exe", "msedge.exe"):
            raise ValueError("Only Chrome or Edge with an isolated profile is supported")
        # Reject ambiguous switches and relative paths, including a second profile flag.
        switches = [
            arg for arg in process.cmdline()[1:] if arg.partition("=")[0].lower() == "--user-data-dir"
        ]
        path = Path(profile).resolve(strict=True)
        if (
            root not in path.parents
            or not path.is_dir()
            or len(switches) != 1
            or not Path(switches[0].partition("=")[2]).is_absolute()
            or Path(switches[0].partition("=")[2]).resolve(strict=True) != path
        ):
            raise ValueError("Expected --user-data-dir=<isolated folder under target/permission-runs>")
    if not process.is_running():
        raise RuntimeError("The test process exited")


def _start(pid, hwnd, profile, roi, max_ms, ready, stop):
    # Pin process identity across validation and capture, even if a PID is reused.
    # SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION
    process = win32api.OpenProcess(0x00101000, False, pid)
    try:
        _validate_target(pid, hwnd, profile)
        handles = [int(h) for h in (process, ready, stop)]
        info = subprocess.STARTUPINFO()
        info.lpAttributeList = {"handle_list": handles}
        try:
            for h in handles:
                os.set_handle_inheritable(h, True)
            args = [pid, hwnd, *roi, max_ms, *handles]
            return subprocess.Popen(
                [str(OBSERVER), *map(str, args)],
                startupinfo=info,
                creationflags=subprocess.CREATE_NO_WINDOW,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
        finally:
            for h in handles:
                os.set_handle_inheritable(h, False)
    finally:
        process.Close()


@contextmanager
def observe(pid, hwnd, roi, *, profile=None, max_ms=30000):
    """Yield a list populated on exit. ROI = (x, y, width, height) in physical client pixels."""
    x, y, w, h = roi
    if (
        any(type(n) is not int for n in (pid, hwnd, x, y, w, h, max_ms))
        or min(x, y) < 0
        or min(w, h) < 1
        or max(w, h) > 1024
        or not 1 <= max_ms <= 120000
    ):
        raise ValueError("Expected a bounded capture of a small client area")
    if not OBSERVER.is_file():
        raise FileNotFoundError(r"First run tests\performance\capture\build.cmd")
    ready = win32event.CreateEvent(None, True, False, None)
    stop = win32event.CreateEvent(None, True, False, None)
    start = perf_counter_ns()
    frames = []
    with _start(pid, hwnd, profile, (x, y, w, h), max_ms, ready, stop) as helper:
        try:
            while win32event.WaitForSingleObject(ready, 50) != win32event.WAIT_OBJECT_0:
                if helper.poll() is not None:
                    raise RuntimeError(helper.stderr.read().strip() or "Observer exited during setup")
                if perf_counter_ns() - start > 10_000_000_000:
                    raise TimeoutError("No baseline frame within ten seconds")
            yield frames
        finally:
            win32event.SetEvent(stop)
            try:
                output, error = helper.communicate(timeout=5)
            except subprocess.TimeoutExpired:
                helper.kill()
                helper.communicate()
                raise TimeoutError("Observer did not shut down")
    if helper.returncode:
        raise RuntimeError(error.strip() or f"Observer failed ({helper.returncode})")
    for line in output.splitlines():
        frame_ns, observed_ns, changed, bright, samples = map(int, line.split())
        frames.append(
            dict(
                frame_ns=frame_ns,
                observed_ns=observed_ns,
                changed=changed,
                bright=bright,
                samples=samples,
            )
        )
    if not frames or not start <= frames[0]["observed_ns"] <= perf_counter_ns():
        raise RuntimeError("Observer and driver require the same QPC clock")
