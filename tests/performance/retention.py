"""Native memory soak, one disposable process at a time. No production profiles.

python -B tests/performance/retention.py <fresh-name> <ternlet.exe> --case two
Use the bench.py Windows prerequisites and the 1360 x 848 logical test client.
Each phase runs --rounds times. First grow the same chats, then repeat with
new chats. --discard also clears the synthetic archives after verifying them.
Finally restart with pending drafts, edit the restored drafts and close extra
tabs. The local model stays up between launches to detect unintended replay.
Inspect target/permission-runs/<name>/retention.json for stage and raw samples.
"""

import argparse
from contextlib import ExitStack
import hashlib
from pathlib import Path
import time
from time import perf_counter_ns as now

import bench
from bench import native


def check_capacity():
    if native.psutil.virtual_memory().available < 512 * bench.MIB:
        raise RuntimeError("Low available memory, stopping before starting more work")


def descendants(ui):
    children = ui.process.children(recursive=True)
    names = []
    for proc in children:
        try:
            names.append(proc.name().lower())
        except native.psutil.NoSuchProcess:
            pass
    webviews = names.count("msedgewebview2.exe")
    return dict(webviews=webviews, agents=len(names) - webviews, handles=ui.process.num_handles())


def content(chat):
    # Compare complete durable receipts and text in memory, never put them in the report.
    return chat["agent"], chat["entries"], chat.get("draft", "")


class Soak(bench.Run):
    def record(self, name, begin, **details):
        end = now()
        memory = bench.metrics.summarize_memory(self.load, begin, end)
        record = dict(
            stage=name,
            begin_ns=begin,
            end_ns=end,
            memory=memory,
            processes=descendants(self.ui),
            **details,
        )
        self.records.append(record)
        print(
            name,
            "private MiB",
            [memory.get(k + "_private_last") for k in ("host", "webview", "agent")],
            "available min",
            memory.get("available_min"),
            "processes",
            record["processes"],
            flush=True,
        )

    def settle(self, name):
        begin = now()
        time.sleep(self.args.idle)
        self.record(name, begin, chat_bytes=self.file.stat().st_size)

    def saved(self):
        data = native.read(self.file)
        return [data["sessions"][tab["conversationId"]] for tab in self.tabs], data["history"]

    def verify(self, turns):
        active, history = self.saved()
        assert len(history) == self.archived
        for i, chat in enumerate(active):
            rows = chat["entries"]
            assert not any(chat.get(key) for key in ("failed", "cancelled", "interrupted"))
            assert [r["User"]["text"] for r in rows if "User" in r] == [self.fixture.prompts[i]] * turns
            assert [r["Assistant"]["text"] for r in rows if "Assistant" in r] == [
                self.fixture.expected(i)
            ] * turns
            tools = [r["ToolCall"] for r in rows if "ToolCall" in r]
            assert len(tools) == (self.args.calls * turns if self.modes[i] == "read" else 0)
            for tool in tools:
                assert tool["status"] == "Completed"
                assert not any(
                    tool.get(k) for k in ("arguments", "result", "tool_call_id", "bridge_call_id")
                )
        return active

    def cycle(self, name, turns):
        check_capacity()
        self.cycle_id += 1
        begin = now()
        for i, prompt in enumerate(self.fixture.prompts):
            self.prompt(i, prompt)

        def completed():
            states = [self.fixture.state(i) for i in range(len(self.tabs))]
            if any(s["phase"] == "failed" for s in states):
                raise ValueError(f"{name} failed: {states}")
            if all(s["turns"] == self.cycle_id and s["phase"] == "complete" for s in states):
                return states

        states = native.wait(completed, self.args.seconds + 60)
        overlap = min(s["finished_ns"] for s in states) - max(s["started_ns"] for s in states)
        self.record(name, begin, workload=states, overlap_ms=max(0, round(overlap / 1e6, 2)))
        assert states[-1]["verified"] == self.args.calls
        # Flush is debounced. Measure the settled state separately from the active samples.
        self.settle(name + "-idle")
        active = self.verify(turns)
        if self.args.snap and turns == self.args.rounds:
            self.ui.snap("growing")
        return active

    def retire(self, name, active):
        for i in range(len(self.tabs)):
            self.tab(i)
            self.click(1314, 137)  # New Chat in the header, not the agent picker.
        time.sleep(self.args.idle)
        self.archived += len(self.tabs)
        self.verify(0)
        history = self.saved()[1]
        assert [content(h) for h in history[: len(active)]] == [content(c) for c in reversed(active)]
        if self.args.discard:
            # Nothing else can be in this freshly generated profile. Up wraps to Clear History.
            self.click(1305, 137)
            self.ui.key("up")
            self.ui.key("return")
            native.wait(lambda: not self.saved()[1], 5)
            self.archived = 0
            self.verify(0)
        self.settle(name + "-retired")

    def exercise(self):
        native.wait(lambda: all(self.fixture.state(i)["ready"] for i in range(len(self.tabs))), 18)
        self.settle("ready")
        for r in range(1, self.args.rounds + 1):
            active = self.cycle(f"growing-{r}", r)
        for r in range(1, self.args.rounds + 1):
            self.retire(f"reset-{r}", active)
            active = self.cycle(f"fresh-{r}", 1)
        for i in range(len(self.tabs)):
            self.tab(i)
            self.focus()
            self.ui.type(f"test draft {i}")
        # Close now to cover a pending draft save on the last tab.

    def restore(self):
        self.settle("reopened")
        self.selected = native.read(self.profile / "session.json")["activeIndex"]
        for i in range(len(self.tabs)):
            self.tab(i)
            self.focus()
            self.ui.key("end")
            self.ui.type(" restored")
        self.settle("restored-drafts")
        active = self.verify(1)
        assert [c["draft"] for c in active] == [f"test draft {i} restored" for i in range(len(active))]
        if len(active) > 1:
            for n in range(len(active) - 1, 0, -1):
                self.tab(0)
                self.click(238, 16)  # Close the first ordinary tab.
                native.wait(lambda: len(native.read(self.profile / "session.json")["tabs"]) == n, 5)
                self.selected = 0
            self.settle("closed-extra-tabs")
            data = native.read(self.file)
            assert list(data["sessions"]) == [self.tabs[-1]["conversationId"]]
            assert content(next(iter(data["sessions"].values()))) == content(active[-1])
            assert [content(h) for h in data["history"][: len(active) - 1]] == [
                content(c) for c in reversed(active[:-1])
            ]
        assert all(self.fixture.state(i)["turns"] == self.cycle_id for i in range(len(active)))

    def measure(self, binary):
        self.file = self.profile / "chats.json"
        self.records = []
        self.modes = bench.MODES[self.args.case]
        self.cycle_id = self.archived = 0
        samples = []
        for stage in (self.exercise, self.restore):
            check_capacity()
            with bench.launch(self.args.name, binary, False, False) as ui:
                self.ui = ui
                with bench.Load(ui) as self.load:
                    stage()
                    children = ui.process.children(recursive=True)
                samples.extend(self.load)
            native.wait(lambda: not any(child.is_running() for child in children), 20)
            if stage == self.exercise:
                active = self.verify(1)
                assert [c["draft"] for c in active] == [f"test draft {i}" for i in range(len(active))]
        return dict(
            stages=self.records,
            load=samples,
            turns_per_tab=self.cycle_id,
            exact_drafts=True,
            exact_transcripts=True,
            child_cleanup=True,
        )


def main(args):
    if not __debug__ or not 2 <= args.rounds <= 12 or args.idle < 2:
        raise ValueError("Enable assertions, choose 2–12 rounds and at least 2 seconds of settling")
    if args.rounds * args.calls * args.parts > 48_000:
        raise ValueError("Reduce rounds, calls or parts to bound the complete provider history")
    binary = args.exe.resolve(strict=True)
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    if args.public and digest != bench.RELEASES.get(args.version):
        raise ValueError("Mismatched public executable")
    folder = native.folder(args.name)
    folder.mkdir(parents=True, exist_ok=False)
    run = Soak(args, folder)
    with ExitStack() as stack:
        run.prepare(stack)
        data = run.measure(binary)
    data["config"] = {**vars(args), "exe": binary.name, "sha256": digest}
    native.write(folder / "retention.json", data)
    print("Validated", args.name, data["turns_per_tab"], "turns per tab", flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("name")
    cli.add_argument("exe", type=Path)
    cli.add_argument("--version", choices=[*bench.RELEASES, "candidate"], default="candidate")
    cli.add_argument("--public", action="store_true")
    cli.add_argument("--case", choices=["read", "two", "three"], default="two")
    cli.add_argument("--rounds", type=int, default=4)
    cli.add_argument("--seconds", type=float, default=4)
    cli.add_argument("--calls", type=int, default=24)
    cli.add_argument("--parts", type=int, default=48)
    cli.add_argument("--idle", type=float, default=2.3)
    cli.add_argument(
        "--discard", action="store_true", help="Clear verified disposable archives via the menu"
    )
    cli.add_argument("--snap", action="store_true")
    cli.set_defaults(entries=0)
    main(cli.parse_args())
