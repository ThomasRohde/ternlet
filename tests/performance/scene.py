"""Public Kinetic Studio scene for matched, disposable viewport tests.

Install INIT before navigating the *private* target to URL and wait for READY.
prepare(evaluate) uses only Studio's registered site tools. It first verifies
the same static bike as the native agent journey. By default it then rigs the
97 solids, checks sampled poses and leaves transport paused and sound muted.

For actual agent activity point Ternlet's keyless Direct API at start(...).
reads(evaluate) runs the same site work without an agent in a control browser.
Never use a real profile, a restored project, or a live provider here.
"""

import json
from math import atan2, ceil, degrees, hypot, tau
from pathlib import Path
import time

import studio
from kinetic import Bicycle, CHASSIS, EQUIPMENT, EDITS, READS, SAMPLE, SOLIDS, bike, check

URL = studio.URL
CANVAS = 'canvas[aria-label="3D viewport"]'
PROMPT = "Inspect the assembled racing bicycle and validate its tires and scene. Make no changes."
REQUIRED = sorted(READS | EDITS | {"sound_inspect", "motion_define", "timeline_control"})
INIT = (
    "("
    + Path(__file__).with_suffix(".js").read_text(encoding="utf-8")
    + ")("
    + json.dumps(dict(url=URL, app=studio.kinetic.APP, canvas=CANVAS, required=REQUIRED))
    + ")"
)
READY = "window.__bikeFixture?.ready() === true"
DURATION = 20  # 5 crank turns, 12 wheel turns and two complete steering cycles.
PITCH = tau * 10.1 / 48  # mm per roller at the chainring
LINKS_PER_SECOND = 12
MOVING = ["near-pedal", "front-spoke-0", "rear-spoke-0", "bars", "upper-chain", "lower-chain"]


def _chain(name, x, z, end_x, end_z, direction):
    """Two rigid runs of repeated side plates moving in opposite directions.

    Scroll by one pitch and wrap. Ends overlap the sprockets. This models
    travel along the straight runs, not chain articulation around the teeth.
    """
    dx, dz = end_x - x, end_z - z
    run = name + "-path"
    angle = degrees(atan2(dz, dx))
    center = [(x + end_x) / 2, -5.7, (z + end_z) / 2]
    path = dict(id=run, name=run, position=center, rotation=[90, 0, angle])
    length = ceil(hypot(dx, dz) / PITCH) + 1
    edge = [[(i - length) * PITCH / 2, 0.24 if i % 2 else 0.46] for i in range(2 * length + 1)]
    points = [[a, -b] for a, b in edge] + edge[::-1]
    patch = dict(
        parentId=run,
        position=[0, 0, 0],
        rotation=[0, 0, 0],
        scale=[1, 1, 1],
        geometry=dict(kind="extrude", points=points, height=0.65),
    )
    commands = [dict(op="create", node=path), dict(op="update", id=name, patch=patch)]
    keys = [dict(time=0, value=0)]
    for i in range(DURATION * LINKS_PER_SECOND):
        t = (i + 0.5) / LINKS_PER_SECOND
        keys.extend(
            [
                dict(time=t - 0.000001, value=direction * PITCH / 2),
                dict(time=t, value=-direction * PITCH / 2),
            ]
        )
    keys.append(dict(time=DURATION, value=0))
    return commands, dict(
        kind="keys", id=name + "-travel", targetId=name, property="position", axis="x", keys=keys
    )


def rig():
    """Use empty transform parents to keep the original solids and axle positions."""
    rake = degrees(atan2(-5, 16))  # Head tube from (34,0,67) to (29,0,83).
    groups = [
        dict(id="steering", pivot=[34, 0, 67], rotation=[0, rake, 0]),
        dict(id="fork-set", pivot=[34, 0, 67], rotation=[0, -rake, 0], parentId="steering"),
        dict(id="front-wheel", pivot=[50, 0, 34], parentId="fork-set"),
        dict(id="rear-wheel", pivot=[-50, 0, 34]),
        dict(id="crank-set", pivot=[-10, 0, 27]),
        dict(id="idler", pivot=[-49, 0, 26]),
    ]
    commands = [dict(op="create", node=dict(g, name=g["id"])) for g in groups]
    for part in CHASSIS + EQUIPMENT:
        name = part["node"]["id"]
        if name.startswith("front-"):
            parent = "front-wheel"
        elif name.startswith("rear-") or name == "cassette":
            parent = "rear-wheel"
        elif name == "jockey":
            parent = "idler"
        elif "crank" in name or name.endswith("-pedal") or name == "chainring":
            parent = "crank-set"
        elif (
            name in {"bars", "stem", "steerer", "fork-crown"}
            or "-drop-" in name
            or name.endswith(("-fork", "-hood", "-brake"))
        ):
            parent = "fork-set"
        else:
            continue
        commands.append(dict(op="update", id=name, patch=dict(parentId=parent)))
    motions = [
        dict(kind="spin", id="pedal-drive", targetId="crank-set", axis="y", speed=90),
        dict(kind="oscillate", id="turn", targetId="steering", axis="z", amplitude=8, frequency=0.1),
    ]
    for target, ratio in (
        ("rear-wheel", 48 / 20),
        ("front-wheel", 48 / 20),
        ("idler", 48 / 8),
        ("near-pedal", -1),
        ("far-pedal", -1),
    ):
        motions.append(
            dict(
                kind="link",
                id=target + "-drive",
                targetId=target,
                axis="y",
                sourceId="crank-set",
                ratio=ratio,
            )
        )
    for segment in [("upper-chain", -50, 38.2, -10, 37.1, 1), ("lower-chain", -49, 24.7, -11, 16.9, -1)]:
        parts, track = _chain(*segment)
        commands.extend(parts)
        motions.append(track)
    commands.extend(
        [
            dict(op="timeline", patch=dict(duration=DURATION, fps=60, loop=True)),
            dict(op="mix", patch=dict(mute=True)),
            dict(
                op="sound",
                ids=["cassette"],
                patch=dict(
                    preset="steel",
                    gain=-18,
                    decay=0.04,
                    bindings=[dict(kind="gear", teeth=20, driveId="rear-wheel", axis="y")],
                ),
            ),
            dict(
                op="sound",
                ids=["rear-tire"],
                patch=dict(
                    preset="rubber",
                    gain=-24,
                    bindings=[dict(kind="motor", reference=216, driveId="rear-wheel", axis="y")],
                ),
            ),
        ]
    )
    return commands, motions


def _script(calls):
    return "window.__bikeFixture.run(" + json.dumps(calls, separators=(",", ":"), allow_nan=False) + ")"


def _call(evaluate, name, args, previous=None, *, write=False, edit=False):
    if write or edit:
        args = dict(args, projectId=previous["projectId"], revision=previous["revision"])
    [data] = evaluate(_script([(name, args)]))
    check(data.get("ok") is True and type(data.get("revision")) is int, "Studio operation failed")
    if previous:
        check(
            data["projectId"] == previous["projectId"]
            and data["revision"] == previous["revision"] + edit,
            "Studio changed project or revision",
        )
    return data


def _muted(evaluate, previous=None):
    info = _call(evaluate, "sound_inspect", dict(detail="summary"), previous)
    check(
        info["playback"]["enabled"] is False
        and info["playback"]["audible"] is False
        and info["mix"].get("mute") is True,
        "Expected muted project and disabled audio",
    )
    return info


def _verify_motion(evaluate, previous, motions):
    info = _call(evaluate, "scene_inspect", dict(detail="motion"), previous)
    check(
        {m["id"] for m in info["motions"]["items"] if m["enabled"]} == {m["id"] for m in motions},
        "Expected enabled motion tracks",
    )
    poses = []
    for t in (0, 1.02):
        data = _call(evaluate, "scene_inspect", dict(detail="world", ids=MOVING, time=t), previous)
        poses.append({n["id"]: n["worldOrigin"] for n in data["nodes"]})
    before, during = poses
    check(
        all(before[name] != during[name] for name in MOVING)
        and during["upper-chain"][0] > before["upper-chain"][0]
        and during["lower-chain"][0] < before["lower-chain"][0],
        "Bicycle motion not observed",
    )


def prepare(evaluate, *, animate=True):
    """Validate a new static bike, optionally rig and inspect it. Never start playback."""
    check(evaluate(READY), "Open the private Studio page and wait for site tools")
    verifier = Bicycle()
    previous = None
    for batch in verifier.steps:
        for name, args in batch:
            previous = _call(evaluate, name, args, previous, edit=name in EDITS)
            verifier.verify(name, args, previous)
            if name == "scene_validate":
                validation = previous
    summary = dict(
        transport=evaluate("window.__bikeFixture.transport"),
        solids=SOLIDS,
        revision=verifier.revision,
        triangles=validation["triangles"],
        motions=0,
        playing=False,
    )
    if not animate:
        return summary
    commands, motions = rig()
    previous = _call(
        evaluate,
        "scene_apply",
        dict(label="Rig steering, chain and muted drive", commands=commands),
        previous,
        edit=True,
    )
    check(previous["applied"] == len(commands) and previous["nodes"] == SOLIDS + 8, "Incomplete rig")
    previous = _call(
        evaluate, "motion_define", dict(label="Drive the bicycle", motions=motions), previous, edit=True
    )
    check(previous["applied"] == len(motions), "Incomplete motion")
    _verify_motion(evaluate, previous, motions)
    sound = _muted(evaluate, previous)
    check(
        sound["sources"] == 2 and sound["events"] > 0 and sound["streams"] > 0,
        "Missing cassette events or tire sound stream",
    )
    result = _call(evaluate, "timeline_control", dict(playing=False, time=0), previous, write=True)
    check(
        result["timeline"]["playing"] is False and result["timeline"]["time"] == 0,
        "Transport not paused",
    )
    validation = _call(evaluate, "scene_validate", {}, previous)
    verifier.revision = previous["revision"]
    verifier.verify("scene_validate", {}, validation)
    return dict(
        summary,
        revision=verifier.revision,
        triangles=validation["triangles"],
        motions=len(motions),
        muted=True,
        sound_sources=sound["sources"],
        sound_events=sound["events"],
        sound_streams=sound["streams"],
    )


def camera(evaluate):
    """After mouse-up allow the site's 60 ms OrbitControls commit to complete."""
    return _call(evaluate, "scene_capture", dict(inline=False))["camera"]


def reset(evaluate):
    """Restore the initial view between measurements. This is an undoable edit."""
    info = _call(evaluate, "scene_capture", dict(inline=False))
    if info["camera"] != bike.CAMERA:
        info = _call(evaluate, "camera_control", dict(action="set", patch=bike.CAMERA), info, edit=True)
    check(info["camera"] == bike.CAMERA, "Camera reset failed")
    return info["camera"]


def play(evaluate, playing):
    """Restart or stop visuals at t=0. Never enable audio or unmute the project."""
    if type(playing) is not bool:
        raise ValueError("Expected playing flag")
    info = _muted(evaluate)
    result = _call(evaluate, "timeline_control", dict(time=0, playing=playing), info, write=True)
    check(result["timeline"]["playing"] is playing, "Unexpected playback state")
    return result["timeline"]


def _batches(count, detailed=False):
    if count not in (11, 71):
        raise ValueError("Use 11 or 71 site reads")
    # Keep eight HTTP exchanges and the 48 extra evaluations + 12 inspections.
    inspect = ("geometry_inspect", dict(id="front-tire"))
    evaluate = ("geometry_eval", dict(geometry=bike.TIRE))
    sample = ("scene_inspect", dict(detail="nodes", ids=SAMPLE))
    extra = ([evaluate] * 4 + [inspect]) * 2 if count == 71 else []
    if detailed and count == 71:
        # A separate, payload-heavy run. Inspect the actual moving assemblies
        # and a cross section of the frame with the same project and camera.
        ids = list(dict.fromkeys([*SAMPLE, *MOVING, *(c["node"]["id"] for c in CHASSIS + EQUIPMENT)]))[
            :24
        ]
        extra = [("scene_inspect", dict(detail="nodes", ids=ids))] * 10
    yield [sample, inspect] + extra
    for _ in range(3):
        yield [evaluate, inspect] + extra
    yield [sample] + extra
    yield [inspect] + extra
    yield [("scene_validate", {})]


class Reader(Bicycle):
    prompt = PROMPT
    done = "All tire inspections and scene checks passed."

    def __init__(self, count, detailed=False):
        super().__init__()
        self.steps = _batches(count, detailed)
        self.result_bytes = 0

    def verify(self, name, args, data):
        # Manual orbit commits are view changes. Accept the measured revision
        # on discovery, then enforce the original project and edit stamps.
        if self.project is None:
            self.revision = data.get("revision")
            check(type(self.revision) is int and self.revision >= 4, "Expected an assembled project")
        self.result_bytes += len(json.dumps(data, separators=(",", ":")).encode())
        if name == "scene_inspect":
            nodes = {n["id"]: n for n in data["nodes"]}
            check(set(nodes) == set(args["ids"]), "Wrong parts returned")
            check(
                nodes["down-tube"]["material"]["color"] == bike.SIGNAL
                and nodes["chainring"]["geometry"]["kind"] == "pipe",
                "Unexpected bicycle",
            )
            data = dict(data, nodes=[nodes[key] for key in SAMPLE])
        super().verify(name, args, data)


def start(output, count=71, detailed=False):
    """Run the read-only plan through Ternlet's real native Direct API path."""
    server = studio.start(output, count)
    with server.lock:
        server.run = Reader(count, detailed)
    return server


def serial_reads(evaluate, detailed=False):
    """Same 71 operations, one browser round trip per real tool execution."""
    reader = Reader(71, detailed)
    start_ns = time.perf_counter_ns()
    count = 0
    for batch in reader.steps:
        for name, args in batch:
            [data] = evaluate(_script([(name, args)]))
            reader.verify(name, args, data)
            count += 1
    return dict(
        state="complete",
        verified=count,
        revision=reader.revision,
        solids=SOLIDS,
        started_ns=start_ns,
        finished_ns=time.perf_counter_ns(),
        result_bytes=reader.result_bytes,
    )


def read_script(count=71):
    """One asynchronous page evaluation so CDP can issue mouse events in flight."""
    return _script([call for batch in _batches(count) for call in batch])


def verify_reads(data, count=71):
    """Validate transient results in memory. Persist only this summary."""
    reader = Reader(count)
    calls = [call for batch in reader.steps for call in batch]
    check(len(calls) == len(data) == count, "Incomplete Studio reads")
    for (name, args), result in zip(calls, data):
        reader.verify(name, args, result)
    return dict(state="complete", verified=count, revision=reader.revision, solids=SOLIDS)


def reads(evaluate, count=71):
    script = read_script(count)
    start_ns = time.perf_counter_ns()
    data = evaluate(script)
    finish_ns = time.perf_counter_ns()
    return dict(verify_reads(data, count), started_ns=start_ns, finished_ns=finish_ns)
