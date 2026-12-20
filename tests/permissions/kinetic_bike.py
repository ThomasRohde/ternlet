"""A small road bicycle for the Kinetic Studio permission journey.

Coordinates are in millimetres, Z up. Ten millimetres here represent ten
centimetres on the bike. Identical primitives share the studio's mesh cache.
All data is synthetic. No external resources, scripts or project files.
"""

from math import atan2, cos, degrees, hypot, sin, tau

RUBBER = "#23272e"
CARBON = "#384454"
METAL = "#8b99a7"
PAINT = "#147e90"
SIGNAL = "#f96221"
GOLD = "#ffb136"
TIRE = dict(kind="torus", radius=32.6, tube=1.4, segments=72)
CAMERA = dict(position=[42, -224, 85], target=[0, 0, 50], projection="perspective", fov=44)
AXLE = [90, 0, 0]  # Rings start in XY. Put the wheels in XZ.


def solid(name, position, color, geometry, rotation=(0, 0, 0), scale=(1, 1, 1)):
    finish = {RUBBER: (0.03, .82), CARBON: (.32, .36), METAL: (.82, .27)}.get(color, (.43, .24))
    node = dict(id=name, name=name.replace("-", " ").capitalize(), geometry=geometry,
                position=[round(x, 5) for x in position], rotation=[round(x, 5) for x in rotation],
                scale=[round(x, 5) for x in scale],
                material=dict(color=color, metalness=finish[0], roughness=finish[1]))
    return dict(op="create", node=node)


def rod(name, start, end, radius, color):
    # The cylinder is centred along +Z. Apply the studio's intrinsic XYZ
    # rotations to point its local axis along this exact end-to-end vector.
    x, y, z = (b - a for a, b in zip(start, end))
    center = [(a + b) / 2 for a, b in zip(start, end)]
    angles = [degrees(atan2(-y, z)), degrees(atan2(x, hypot(y, z))), 0]
    return solid(name, center, color, dict(kind="cylinder", radius=1, height=1, segments=16),
                 angles, (radius, radius, hypot(x, y, z)))


def ring(name, center, outer, inner, width, color):
    return solid(name, center, color, dict(kind="pipe", outerRadius=outer, innerRadius=inner,
                                          height=width, segments=80), AXLE)


def cushion(name, center, scale, color):
    return solid(name, center, color, dict(kind="sphere", radius=1, segments=28), scale=scale)


def chassis():
    for wheel, x in (("rear", -50), ("front", 50)):
        yield solid(wheel + "-tire", [x, 0, 34], RUBBER, TIRE, AXLE)
        yield ring(wheel + "-rim", [x, 0, 34], 31.7, 27.1, 2.45, CARBON)
        yield ring(wheel + "-stripe", [x, -1.24, 34], 30.9, 30.54, .12, GOLD)
        yield rod(wheel + "-hub", [x, -4.8, 34], [x, 4.8, 34], 1.65, METAL)
        yield ring(wheel + "-rotor", [x, 3.4, 34], 7.6, 6.35, .35, METAL)
        for i in range(16):
            angle = tau * i / 16
            tip = [x + 27.5 * cos(angle), 0, 34 + 27.5 * sin(angle)]
            hub = [x, 2.4 if i % 2 else -2.4, 34]
            yield rod(f"{wheel}-spoke-{i}", hub, tip, .15, METAL)
            if i % 4 == 0:
                yield rod(f"{wheel}-rotor-arm-{i}", [x, 3.4, 34],
                          [x + 7 * cos(angle), 3.4, 34 + 7 * sin(angle)], .45, METAL)

    bottom, seat, head, crown = [-10, 0, 27], [-24, 0, 79], [29, 0, 83], [34, 0, 67]
    yield rod("seat-tube", bottom, seat, 1.95, PAINT)
    yield rod("top-tube", seat, head, 1.55, PAINT)
    yield rod("down-tube", bottom, crown, 2.75, PAINT)
    yield rod("head-tube", head, crown, 2.3, PAINT)
    yield rod("fork-crown", [34, -3, 67], [34, 3, 67], 1.65, CARBON)
    for side, s in (("left", 1), ("right", -1)):
        rear = [-50, s * 4.5, 34]
        yield rod(side + "-chainstay", rear, [-10, s * 2.6, 27], .97, PAINT)
        yield rod(side + "-seatstay", rear, [-23, s * 1.1, 75.5], .77, CARBON)
        yield rod(side + "-fork", [34, s * 2.9, 67], [50, s * 4.5, 34], 1.21, PAINT)


def components():
    yield rod("seat-post", [-24, 0, 78], [-29.2, 0, 98], 1.36, CARBON)
    yield cushion("saddle", [-30, 0, 98.5], [9, 6.6, 1.65], RUBBER)
    yield cushion("saddle-nose", [-20.5, 0, 98.5], [7, 2.25, 1.14], RUBBER)
    yield rod("steerer", [29, 0, 83], [27, 0, 89], 1.56, CARBON)
    yield rod("stem", [27, 0, 89], [37, 0, 90], 1.54, CARBON)
    yield rod("bars", [37, -18, 90], [37, 18, 90], 1.14, RUBBER)
    for side, y in (("left", 18), ("right", -18)):
        path = [(37, 90), (42, 89.8), (45, 87), (45, 83.8), (41, 79.4), (34, 78.9)]
        for i, ((x, z), (u, w)) in enumerate(zip(path, path[1:])):
            yield rod(f"{side}-drop-{i}", [x, y, z], [u, y, w], 1.16, RUBBER)
        yield rod(side + "-hood", [43, y, 88.4], [45, y, 93], 1.53, CARBON)
        yield rod(side + "-brake", [45, y, 92], [47, y, 83], .55, METAL)

    yield rod("crank-axle", [-10, -6.6, 27], [-10, 6.6, 27], 2.93, CARBON)
    yield ring("chainring", [-10, -5.7, 27], 10.1, 8.5, .84, METAL)
    yield ring("cassette", [-50, -5.7, 34], 4.2, 1.34, 2.04, METAL)
    for i in range(5):
        angle = tau * i / 5
        yield rod(f"crank-spider-{i}", [-10, -5.7, 27],
                  [-10 + 9 * cos(angle), -5.7, 27 + 9 * sin(angle)], .91, CARBON)
    yield rod("upper-chain", [-50, -5.7, 38.2], [-10, -5.7, 37.1], .33, GOLD)
    yield rod("lower-chain", [-49, -5.7, 24.7], [-11, -5.7, 16.9], .33, GOLD)
    yield rod("derailleur", [-50, -5.7, 34], [-49, -5.7, 26], 1.17, CARBON)
    yield ring("jockey", [-49, -5.7, 26], 1.64, .62, .83, METAL)
    for side, s in (("near", 1), ("far", -1)):
        foot = [-10 + 12 * s, -6.5 * s, 27 - 12 * s]
        yield rod(side + "-crank", [-10, -6.5 * s, 27], foot, 1.07, CARBON)
        yield solid(side + "-pedal", [foot[0], -10 * s, foot[2]], RUBBER,
                    dict(kind="box", width=5.6, depth=7.6, height=1.68))


def refinement():
    for name in ("down-tube", "top-tube", "seat-tube", "head-tube", "left-fork", "right-fork"):
        yield dict(op="update", id=name, patch=dict(material=dict(color=SIGNAL, roughness=.23)))
    yield dict(op="lighting", patch=dict(background="#dbe4eb", intensity=1.35,
                                         azimuth=35, shadows=True))
