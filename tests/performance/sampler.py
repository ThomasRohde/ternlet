"""Sample only the test process and its descendants outside the input driver's GIL."""

import multiprocessing
import threading
from time import perf_counter_ns as now

import psutil
import win32gui as gui

MIB = 1024**2


class SystemLoad:
    """Optional Windows counters. Record no identifiers outside of our tree."""

    def __init__(self, process, gpu):
        import win32pdh as pdh

        self.pdh = pdh
        self.query = pdh.OpenQuery()
        self.counters = []
        try:
            self.counters.append(
                ("pages_in_sec", pdh.AddEnglishCounter(self.query, r"\Memory\Pages Input/sec"))
            )
            if gpu:
                children = {p.pid for p in process.children(recursive=True)}
                _, instances = pdh.EnumObjectItems(None, None, "GPU Engine", pdh.PERF_DETAIL_WIZARD)
                for instance in instances:
                    parts = instance.split("_")
                    if not (
                        instance.startswith("pid_")
                        and parts[1].isdigit()
                        and instance.endswith("_engtype_3D")
                    ):
                        continue
                    pid = int(parts[1])
                    if pid != process.pid and pid not in children:
                        continue
                    key = "host_3d" if pid == process.pid else "child_3d"
                    counter = pdh.AddEnglishCounter(
                        self.query, rf"\GPU Engine({instance})\Utilization Percentage"
                    )
                    self.counters.append((key, counter))
            pdh.CollectQueryData(self.query)
        except (pdh.error, psutil.Error):
            # Some systems do not expose graphics counters or English names.
            pass

    def sample(self, row):
        try:
            self.pdh.CollectQueryData(self.query)
        except self.pdh.error:
            return
        for key, counter in self.counters:
            try:
                _, value = self.pdh.GetFormattedCounterValue(counter, self.pdh.PDH_FMT_DOUBLE)
                row[key] = max(value, row.get(key, 0))
            except self.pdh.error:
                continue

    def close(self):
        self.pdh.CloseQuery(self.query)


def collect(pid, hwnd, gpu, send, done):
    p = psutil.Process(pid)
    counters = SystemLoad(p, gpu)
    try:
        psutil.cpu_percent()
        while not done.is_set() and p.is_running():
            row = dict(
                at=now(),
                cpu_pct=psutil.cpu_percent(),
                available=psutil.virtual_memory().available // MIB,
                foreground=gui.GetForegroundWindow() == hwnd,
            )
            counters.sample(row)
            for label in ("host", "webview", "agent"):
                row.update({label + suffix: 0 for suffix in ("_rss", "_private", "_cpu")})
            try:
                procs = [p] + p.children(recursive=True)
            except psutil.Error:
                break
            for proc in procs:
                try:
                    label = (
                        "host"
                        if proc == p
                        else (
                            "webview"
                            if proc.name().lower() in ("msedgewebview2.exe", "chrome.exe", "msedge.exe")
                            else "agent"
                        )
                    )
                    mem, cpu = proc.memory_info(), proc.cpu_times()
                except psutil.Error:
                    continue
                row[label + "_cpu"] += cpu.user + cpu.system
                row[label + "_rss"] += mem.rss / MIB
                row[label + "_private"] += mem.private / MIB
                if label == "host":
                    row["host_peak"] = round(mem.peak_wset / MIB, 2)
                    row["host_faults"] = mem.num_page_faults
            row["sample_ms"] = (now() - row["at"]) / 1e6
            send.send({k: round(v, 3) if isinstance(v, float) else v for k, v in row.items()})
            done.wait(0.25)
    finally:
        counters.close()
        send.close()


class Load:
    """Keep process enumeration and PDH calls off the mouse and keyboard clock."""

    def __init__(self, ui, gpu=False):
        ctx = multiprocessing.get_context("spawn")
        self.done = ctx.Event()
        self.recv, self.send = ctx.Pipe(duplex=False)
        self.worker = ctx.Process(
            target=collect, args=(ui.process.pid, ui.hwnd, gpu, self.send, self.done), daemon=True
        )
        self.samples = []
        self.ready = threading.Event()
        self.thread = threading.Thread(target=self.receive, daemon=True)

    def receive(self):
        with self.recv:
            try:
                while True:
                    self.samples.append(self.recv.recv())
                    self.ready.set()
            except EOFError:
                self.ready.set()

    def __enter__(self):
        self.worker.start()
        self.send.close()
        self.thread.start()
        if not self.ready.wait(8) or not self.samples:
            self.finish()
            raise RuntimeError("The benchmark load sampler did not start")
        return self.samples

    def finish(self):
        self.done.set()
        self.worker.join(4)
        if self.worker.is_alive():
            self.worker.terminate()
            self.worker.join(3)
        self.thread.join(3)

    def __exit__(self, exc_type, *_):
        self.finish()
        if exc_type is None and (self.worker.exitcode != 0 or self.thread.is_alive()):
            raise RuntimeError("The benchmark load sampler did not finish")
