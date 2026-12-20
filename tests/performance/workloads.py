"""Synthetic WebMCP, Direct API and streaming Custom ACP sources for native tests.

Use "with start(root, ['stream','read','edit']) as w". Merge w.settings into
a disposable app config and write w.tabs and w.sessions into session/chats.
Send w.prompts[i] on tab i. Poll w.state(i) and check the persisted answer
against w.expected(i). The website never edits the user's files. All witnesses
are in memory, and none retain model requests, browser text or tool replies.
"""

from contextlib import contextmanager, ExitStack
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import re
import socket
from socketserver import StreamRequestHandler, ThreadingTCPServer
import sys
import threading
from time import perf_counter_ns
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "agent-files"))
from model import Handler  # noqa: E402

HOST = "127.0.0.1"
TOOLS = {"read", "edit", "review"}
ACP = {"stream", "hold"}
RATE = 100  # Simulated provider chunks per second. Tool batches have no pacing.
PAGE = """<!doctype html><meta charset="utf-8"><title>Frame shop #N</title>
<style>
body { margin: 0; color: #1b364b; background: #f5f8fa; font: 16px Segoe UI,sans-serif }
header { position:sticky; top:0; background:#103952; height:76px; color:white }
button { margin:16px 24px; width:152px; height:44px; border:none; border-radius:6px;
         color:#123047; background:#81dfd2; font:600 16px Segoe UI; cursor:pointer }
main { margin: 30px auto; width: 87% }
table { background:white; border-collapse:collapse; width:100%; text-align:left }
td,th { padding: 12px 16px; border-bottom: 1px solid #dae3ec }
</style><header><button id="check">Checks 0</button><span id="revision">Revision 0</span></header>
<main><h1>Frame shop #N</h1><p>Inspection register · Prototype components</p>
<table><thead><tr><th>Assembly<th>Component<th>Length<th>Finish</tr></thead><tbody></tbody></table>
</main><script src="/parts.js"></script><script>installStation(#N)</script>"""


def geometry_rows(size):
    return [
        dict(
            label=f"Component {j + 1}",
            section=("Wheel", "Fork", "Stem", "Saddle")[j % 4],
            position=[j * 3, 5, 70],
            rotation=[0, (j * 10) % 360, 0],
            dimensions=[95, 220 + j, 16],
            surface=dict(finish="Brushed copper", swatch="#BD6B48", roughness=23),
            quality=dict(triangles=1000 + j, toleranceMicrons=75),
        )
        for j in range(size)
    ]


def manuscript(station, seconds):
    """Fixed Markdown input. Compare it to the saved assistant text after shutdown."""
    sections = []
    for j in range(int(seconds * RATE)):
        sections.append(
            (
                f"## Station {station} · Section {j + 1}\n\n",
                "- **Fork** at 72 degrees.\n",
                "- Measured the `hub`.\n\n",
                "```text\n",
                "bearing A    180 mm\n",
                "bearing B    195 mm\n",
                "```\n\n",
                "The frame passed the ",
                "[assembly check](#frame)",
                " with a 2 mm margin.\n\n",
            )[j % 10]
        )
    return sections


class Run:
    def __init__(self, station, mode, count, geometry, seconds):
        self.station = station
        self.mode = mode
        self.count = count
        self.geometry = geometry
        self.seconds = seconds
        self.tool = "frame_inspect" if mode == "read" else "frame_apply"
        self.prompt = f"Inspect the frame at station {station}. [bench-{station}-{mode}]"
        self.done = f"Station {station} verified {count} {mode} calls."
        self.lock = threading.Lock()
        self.sent_ns = []
        self.status = dict(
            phase="idle",
            ready=False,
            clicks=0,
            scrolled=0,
            started_ns=None,
            finished_ns=None,
            requested=0,
            verified=0,
            argument_bytes=0,
            result_bytes=0,
            revision=0,
            turns=0,
        )

    def update(self, **fields):
        with self.lock:
            self.status.update(fields)

    def state(self):
        with self.lock:
            return dict(self.status)

    def begin(self):
        state = self.state()
        if state["phase"] == "running":
            raise ValueError("Overlapping turns on one station")
        self.base = state["revision"]
        self.sent_ns = []
        self.epoch = state["turns"] + 1
        self.update(
            phase="running",
            requested=0,
            verified=0,
            argument_bytes=0,
            result_bytes=0,
            started_ns=perf_counter_ns(),
            finished_ns=None,
            turns=self.epoch,
        )

    def end(self, phase):
        self.update(phase=phase, finished_ns=perf_counter_ns())

    def call_id(self, n):
        return f"call_{self.station}_{self.epoch}_{n}"

    def turn(self, request, prompt):
        """Use at most seven batches, leaving a final exchange for validation."""
        messages = request["messages"]
        if messages[-1]["role"] == "user":
            self.begin()
        if (
            self.state()["phase"] != "running"
            or request["model"] != "fixture"
            or f"({self.url}) | WebMCP tools:" not in prompt
            or self.tool not in {t["function"]["name"] for t in request["tools"]}
        ):
            raise ValueError("Missing or unrelated tools")
        snapshot = self.state()
        verified, requested = snapshot["verified"], snapshot["requested"]
        result_bytes = snapshot["result_bytes"]
        revision = self.base + (0 if self.mode == "read" else verified)
        for msg in messages[len(messages) - (requested - verified) :]:
            n = verified + 1
            if msg["role"] != "tool" or msg["tool_call_id"] != self.call_id(n):
                raise ValueError("Out-of-order response")
            payload = json.loads(msg["content"])
            result_bytes += len(msg["content"])
            revision += int(self.mode != "read")
            if payload != dict(
                station=self.station,
                serial=self.base + n,
                revision=revision,
                triangles=sum(p["quality"]["triangles"] for p in self.geometry),
                parts=self.geometry,
            ):
                raise ValueError("Unexpected site, revision or result")
            verified = n
        if verified != requested:
            raise ValueError("Incomplete batch")
        self.update(verified=verified, revision=revision, result_bytes=result_bytes)
        if verified == self.count:
            self.end("complete")
            return dict(role="assistant", content=self.done)
        batch = []
        size = snapshot["argument_bytes"]
        for n in range(verified + 1, min(self.count, verified + (self.count + 6) // 7) + 1):
            args = json.dumps(
                dict(station=self.station, serial=self.base + n, parts=self.geometry),
                separators=(",", ":"),
            )
            size += len(args)
            batch.append(
                dict(id=self.call_id(n), type="function", function=dict(name=self.tool, arguments=args))
            )
        self.update(requested=verified + len(batch), argument_bytes=size)
        return dict(role="assistant", content=None, tool_calls=batch)


class Page(Handler):
    def do_GET(self):
        run = self.server.run
        if self.headers.get("Host") != self.server.authority:
            return self.send_error(403)
        if self.path == "/":
            body = PAGE.replace("#N", str(run.station)).encode()
            mime = "text/html"
        elif self.path == "/parts.js":
            body = self.server.script
            mime = "text/javascript"
        elif self.path in ("/ready", "/clicked", "/scrolled") and self.headers.get("Referer") == run.url:
            with run.lock:
                if self.path == "/ready":
                    run.status["ready"] = True
                else:
                    key = "clicks" if self.path == "/clicked" else "scrolled"
                    run.status[key] += 1
                    run.status[key + "_ns"] = perf_counter_ns()
            self.send_response(200)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", "0")
            return self.end_headers()
        else:
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        self.send_error(405)


class Provider(Handler):
    def do_POST(self):
        if self.headers.get_content_type() != "application/json" or any(
            k in self.headers
            for k in ("Authorization", "Proxy-Authorization", "Cookie", "Referer", "Sec-Fetch-Site")
        ):
            return self.send_json(403, {})
        super().do_POST()  # Shared fixture checks Host, Origin, endpoint and size.


class Witness(StreamRequestHandler):
    """Record ACP progress over a private loopback connection, never its text."""

    timeout = 135

    def handle(self):
        marker = self.rfile.readline(64)
        run = self.server.markers.get(marker)
        if not run:
            return
        run.begin()
        try:
            while line := self.rfile.readline(64):
                if line in (b"cancelled\n", b"complete\n"):
                    run.end(line.decode().strip())
                    return
                if line.startswith(b"t") and line[1:].strip().isdigit() and len(run.sent_ns) < 12000:
                    run.sent_ns.append(int(line[1:]))
                    continue
                if not line.strip().isdigit():
                    break
                run.update(verified=int(line))
        except OSError:
            pass
        # The app can dispose of the adapter before it acknowledges Cancel.
        run.end("cancelled" if run.mode == "hold" else "failed")


class Workloads:
    def __init__(self, runs):
        self.runs = runs
        self.prompts = [r.prompt for r in runs]

    def exchange(self, request):
        prompt = next((m["content"] for m in reversed(request["messages"]) if m["role"] == "user"), "")
        run = next(
            (r for r in self.runs if r.mode in TOOLS and prompt.rstrip().endswith(r.prompt)), None
        )
        if not run:
            raise ValueError("Unknown synthetic prompt")
        try:
            message = run.turn(request, prompt)
        except (ValueError, KeyError, TypeError, AttributeError, RecursionError):
            run.end("failed")
            raise
        reason = "tool_calls" if "tool_calls" in message else "stop"
        return 200, dict(
            id="fixture",
            object="chat.completion",
            created=0,
            model="fixture",
            choices=[dict(index=0, message=message, finish_reason=reason)],
        )

    def state(self, i):
        return self.runs[i].state()

    def expected(self, i):
        run = self.runs[i]
        if run.mode == "stream":
            return "".join(manuscript(run.station, run.seconds))
        if run.mode == "hold":
            return f"Station {run.station} resumed."
        return run.done

    def resume(self, i):
        return f"Continue the inspection. [bench-{self.runs[i].station}-resume]"


def serve(stack, server):
    stack.callback(server.server_close)
    server.daemon_threads = True
    thread = threading.Thread(target=server.serve_forever, kwargs=dict(poll_interval=0.05), daemon=True)
    thread.start()
    stack.callback(thread.join)
    stack.callback(server.shutdown)
    return server


@contextmanager
def start(root, modes=("read",), count=100, seconds=12, parts=64):
    """One fresh profile per run. 'parts' controls structured payloads in both directions."""
    if HERE.parents[1] / "target" not in Path(root).resolve().parents or not 1 <= len(modes) <= 8:
        raise ValueError("Use a disposable benchmark below target with one to eight tabs")
    if set(modes) - (TOOLS | ACP | {"idle"}) or not 0.1 <= seconds <= 120:
        raise ValueError("Invalid benchmark modes or duration")
    if not (1 <= count <= 1000 and 1 <= parts <= 512 and count * parts <= 64_000):
        raise ValueError("Bound fixture request sizes")
    geometry = geometry_rows(parts)
    w = Workloads([Run(i, m, count, geometry, seconds) for i, m in enumerate(modes)])
    with ExitStack() as stack:
        script = HERE.joinpath("perf-site.js").read_bytes()
        w.tabs, w.sessions = [], {}
        for r in w.runs:
            site = serve(stack, ThreadingHTTPServer((HOST, 0), Page))
            site.authority = f"{HOST}:{site.server_port}"
            site.run, site.script = r, script
            r.url = f"http://{site.authority}/"
            cid = str(uuid.uuid4())
            w.tabs.append(dict(url=r.url, title=f"Frame shop {r.station}", conversationId=cid))
            w.sessions[cid] = dict(
                agent="customAcp" if r.mode in ACP else "directApi", directModel="fixture", entries=[]
            )
        api = serve(stack, ThreadingHTTPServer((HOST, 0), Provider))
        api.authority = f"{HOST}:{api.server_port}"
        api.exchange = w.exchange
        w.settings = dict(
            selectedAgent=next(iter(w.sessions.values()))["agent"],
            directApi=dict(baseUrl=f"http://{api.authority}/v1", model="fixture", apiKey=""),
            parallelAgents=dict(maxRunning=3),
            autoApproveReadonly=True,
        )
        if ACP.intersection(modes):
            witness = serve(stack, ThreadingTCPServer((HOST, 0), Witness))
            witness.markers = {
                f"{r.station} {k}\n".encode(): r
                for r in w.runs
                if r.mode in ACP
                for k in ([r.mode, "resume"] if r.mode == "hold" else [r.mode])
            }
            w.settings["customAgent"] = dict(
                name="Frame shop",
                command=sys.executable,
                envLines="",
                systemContext="",
                args=f'-I -B -u "{Path(__file__).resolve()}" --acp {witness.server_address[1]} {seconds}',
            )
        yield w


def adapter(port, seconds):
    """The real ACP transport carries deterministic Markdown deltas on stdout."""

    def emit(**message):
        print(json.dumps(dict(jsonrpc="2.0", **message)), flush=True)

    def feed(req, stop):
        prompt = req["params"]["prompt"][-1]["text"]
        match = re.search(r"\[bench-(\d+)-(stream|hold|resume)\]$", prompt)
        if not match:
            return emit(id=req["id"], error=dict(code=-32602, message="Use a synthetic prompt"))
        station, mode = int(match[1]), match[2]
        with socket.create_connection((HOST, port), timeout=3) as sock:
            sock.sendall(f"{station} {mode}\n".encode())
            chunks = (
                manuscript(station, seconds)
                if mode == "stream"
                else [f"Station {station} resumed." if mode == "resume" else "Waiting for Stop."]
            )
            start_ns = perf_counter_ns()
            sent = 0
            ticks = []
            for i, text in enumerate(chunks):
                if stop.wait(i / RATE - (perf_counter_ns() - start_ns) / 1e9):
                    break
                ticks.append(perf_counter_ns())
                emit(
                    method="session/update",
                    params=dict(
                        sessionId="frame-shop",
                        update=dict(
                            sessionUpdate="agent_message_chunk", content=dict(type="text", text=text)
                        ),
                    ),
                )
                sent += 1
                if sent % 25 == 0:
                    sock.sendall(f"{sent}\n".encode())
            if mode == "hold":
                stop.wait(120)
            phase = "cancelled" if stop.is_set() else "complete"
            times = "".join(f"t{t}\n" for t in ticks)
            sock.sendall(f"{sent}\n{times}{phase}\n".encode())
            emit(id=req["id"], result=dict(stopReason="cancelled" if stop.is_set() else "end_turn"))

    stop = threading.Event()
    worker = None
    for line in sys.stdin.buffer:
        msg = json.loads(line)
        method = msg.get("method")
        if method == "initialize":
            emit(
                id=msg["id"],
                result=dict(protocolVersion=1, agentCapabilities=dict(mcpCapabilities=dict(http=True))),
            )
        elif method == "session/new":
            emit(id=msg["id"], result=dict(sessionId="frame-shop"))
        elif method == "session/prompt":
            stop = threading.Event()
            worker = threading.Thread(target=feed, args=(msg, stop), daemon=True)
            worker.start()
        elif method == "session/cancel":
            stop.set()
        elif method and "id" in msg:
            emit(id=msg["id"], error=dict(code=-32601, message="Unsupported fixture operation"))
    stop.set()
    if worker:
        worker.join(timeout=1)


if __name__ == "__main__" and sys.argv[1:2] == ["--acp"]:
    adapter(int(sys.argv[2]), float(sys.argv[3]))
