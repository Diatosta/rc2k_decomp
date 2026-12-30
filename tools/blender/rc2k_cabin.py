"""The steering wheel and the driver of a car, for the car add-on (`rc2k_car`): the game turns the mesh
`steering_wheel` as the car steers and bends `driver_arm_left` and `driver_arm_right` so that their hands stay on its
rim; `driver` is the body and the head. With "driver seen from inside" on hidden the game leaves the driver and the
arms out. The parts are named so and nothing else but a full stop and what you like after it (`driver.head`).

Where the wheel turns and where each arm is held is measured from the meshes: the wheel is a flat round ring, an arm's
hand is where it is nearest to that ring, and its shoulder is its far end. An empty says it instead for an odd shape:
`steering_wheel_hub` (its place is the hub, its Z axis points to the driver), `driver_arm_left_hand`,
`driver_arm_left_shoulder`, and the same for the right.

Everything here is in Blender's axes and metres (the car's front is -Y, its left +X); `file_figures` turns it into the
car file's. Run without Blender (`python3 rc2k_cabin.py`) it checks itself."""

import math

WHEEL, DRIVER, ARMS = "steering_wheel", "driver", ("driver_arm_left", "driver_arm_right")
PARTS = (WHEEL, DRIVER) + ARMS
HUB_MARK, HAND_MARK, SHOULDER_MARK = WHEEL + "_hub", "_hand", "_shoulder"
MARKS = (HUB_MARK,) + tuple(arm + end for arm in ARMS for end in (SHOULDER_MARK, HAND_MARK))

LEAST_POINTS = 6  # the fewest points of a wheel to measure
RADII = (0.08, 0.4)  # m: the least and the most a wheel's rim is from its hub
RIM_FROM = 0.8  # the rim is what lies farther from the hub than this much of the radius
# How far the rim's points may be from a flat ring, and from a round one, beside its radius (the mean).
MOST_BENT, MOST_OVAL = 0.2, 0.15
LEAST_BACK = 0.1  # how much of the axis (a unit long) points back, to the driver, at least: the game's limit
GRIP = 0.08  # m: how far from the rim's middle the nearest point of an arm may be
HAND_SIZE, SHOULDER_SIZE = 0.05, 0.06  # m: how much of an arm's ends is measured
LEAST_ARM = 0.2  # m: shoulder to hand
MARK_OFF = 0.3  # m: how far from its part an empty may be
# An imported part gets an empty when what is measured is farther from its file than this (metres, and the axis's).
SAME_PLACE, SAME_AXIS = 0.003, 0.005


def part_of(name):
    """The part of the cabin a mesh's name says it is, or None."""
    stem = name.lower().split(".")[0]
    return stem if stem in PARTS else None


def almost_part(name):
    """Whether a mesh's name begins as a part of the cabin's and is none (`driver_seat`)."""
    return part_of(name) is None and name.lower().startswith((WHEEL, DRIVER))


def mark_of(name):
    """Which mark an empty's name says it is, or None."""
    stem = name.lower().split(".")[0]
    return stem if stem in MARKS else None


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def plus(a, b, times=1.0):
    return tuple(x + times * y for x, y in zip(a, b))


def scaled(a, times):
    return tuple(x * times for x in a)


def unit(a):
    return scaled(a, 1 / math.sqrt(dot(a, a)))


def mean(points):
    return tuple(sum(p[k] for p in points) / len(points) for k in range(3))


def spreads(points):
    """The three directions `points` spread in, each a unit long with how far (the mean square), the least first."""
    middle = mean(points)
    off = [plus(p, middle, -1) for p in points]
    m = [[sum(p[i] * p[j] for p in off) / len(off) for j in range(3)] for i in range(3)]
    v = [[float(i == j) for j in range(3)] for i in range(3)]
    # Jacobi's turns: each makes one of the three pairs independent.
    for _ in range(30):
        for i, j in ((0, 1), (0, 2), (1, 2)):
            if abs(m[i][j]) < 1e-18:
                continue
            turn = 0.5 * math.atan2(2 * m[i][j], m[j][j] - m[i][i])
            c, s = math.cos(turn), math.sin(turn)
            for rows in (m, v):
                for row in rows:
                    row[i], row[j] = c * row[i] - s * row[j], s * row[i] + c * row[j]
            m[i], m[j] = ([c * a - s * b for a, b in zip(m[i], m[j])], [s * a + c * b for a, b in zip(m[i], m[j])])
    return sorted((m[k][k], tuple(row[k] for row in v)) for k in range(3))


def circle(points, across, up):
    """The middle (as far along `across` and `up`) of the circle that fits `points` best, seen flat; None for none."""
    flat = [(dot(p, across), dot(p, up)) for p in points]
    mx, my = (sum(p[k] for p in flat) / len(flat) for k in (0, 1))
    flat = [(x - mx, y - my) for x, y in flat]
    xx, yy, xy = (sum(p[i] * p[j] for p in flat) for i, j in ((0, 0), (1, 1), (0, 1)))
    bx, by = (sum(p[k] * (p[0] ** 2 + p[1] ** 2) for p in flat) / 2 for k in (0, 1))
    size = xx * yy - xy * xy
    if size < 1e-6 * (xx + yy) ** 2:
        return None
    return mx + (bx * yy - by * xy) / size, my + (by * xx - bx * xy) / size


def off_axis(p, hub, axis):
    """How far `p` is from the axis through `hub`, and how far along it."""
    from_hub = plus(p, hub, -1)
    along = dot(from_hub, axis)
    return math.sqrt(max(dot(from_hub, from_hub) - along * along, 0.0)), along


def measure_wheel(points, mark=None):
    """The steering wheel of `points`: its `hub`, its `axis` to the driver and its rim's `radius`. `mark`, the hub's
    empty as (place, direction), is taken as it is."""
    help_mark = "put an empty named %s at its hub, its Z axis (Single Arrow shows it) pointing to the driver" % HUB_MARK
    if len(points) < LEAST_POINTS:
        raise ValueError("%s has %d points: too few for a wheel" % (WHEEL, len(points)))
    if mark:
        hub, axis = mark[0], unit(mark[1])
        rim = max(off_axis(p, hub, axis)[0] for p in points)
        outside = [max(min(p[k] for p in points) - hub[k], hub[k] - max(p[k] for p in points), 0) for k in range(3)]
        if math.sqrt(dot(outside, outside)) > MARK_OFF:
            raise ValueError("the empty %s is %.2f m away from the mesh %s"
                             % (HUB_MARK, math.sqrt(dot(outside, outside)), WHEEL))
        if axis[1] < LEAST_BACK:
            raise ValueError("the empty %s does not point to the driver: turn it until its Z axis (choose Single Arrow in "
                             "its data to see it) comes out of the wheel towards the seat (+Y)" % HUB_MARK)
        return {"hub": hub, "axis": axis, "radius": rim}
    rim = points
    for _ in range(6):
        (_, axis), (_, up), (_, across) = spreads(rim)
        middle = circle(rim, across, up)
        if middle is None:
            raise ValueError("%s is no ring: its points lie in a line, so its hub cannot be measured; %s" % (WHEEL, help_mark))
        height = sum(dot(p, axis) for p in rim) / len(rim)
        hub = plus(plus(scaled(across, middle[0]), up, middle[1]), axis, height)
        most = max(off_axis(p, hub, axis)[0] for p in points)
        found = [p for p in points if off_axis(p, hub, axis)[0] >= RIM_FROM * most]
        if found == rim or len(found) < LEAST_POINTS:
            break
        rim = found
    away = [off_axis(p, hub, axis) for p in rim]
    radius = sum(r for r, _ in away) / len(away)
    bent, oval = (math.sqrt(sum((v - at) ** 2 for v in values) / len(away)) / radius
                  for values, at in (([a for _, a in away], 0.0), ([r for r, _ in away], radius)))
    if bent > MOST_BENT:
        raise ValueError("%s is not flat (its rim's points lie %.2f m off a flat ring), so its axis cannot be measured: "
                         "keep the column in the interior, or %s" % (WHEEL, bent * radius, help_mark))
    # A yoke or half a ring: the rim's points do not go all the way round.
    (_, _), (narrow, _), (wide, _) = spreads(rim)
    if oval > MOST_OVAL or narrow < 0.4 * wide:
        raise ValueError("%s is not round, so its hub cannot be measured: %s" % (WHEEL, help_mark))
    if axis[1] < 0:
        axis = scaled(axis, -1)
    if axis[1] < LEAST_BACK:
        raise ValueError("%s does not look to the driver: its axis is (%.2f, %.2f, %.2f), and it must point back (+Y); turn "
                         "the wheel, or %s" % ((WHEEL,) + axis + (help_mark,)))
    if not RADII[0] <= radius <= RADII[1]:
        raise ValueError("%s is %.2f m across (%.2f to %.2f): is its size, or the car's, in metres?"
                         % (WHEEL, 2 * radius, 2 * RADII[0], 2 * RADII[1]))
    return {"hub": hub, "axis": axis, "radius": radius}


def on_rim(p, wheel):
    """The place of the rim nearest to `p`."""
    hub, axis = wheel["hub"], wheel["axis"]
    from_hub = plus(p, hub, -1)
    flat = plus(from_hub, axis, -dot(from_hub, axis))
    if dot(flat, flat) < 1e-12:
        # On the axis every place of the rim is as near.
        flat = cross(axis, (0.0, 0.0, 1.0) if abs(axis[2]) < 0.9 else (1.0, 0.0, 0.0))
    return plus(hub, scaled(unit(flat), wheel["radius"]))


def distance(a, b):
    return math.dist(a, b)


def measure_arm(name, points, wheel, shoulder=None, hand=None):
    """An arm's `shoulder` and `hand` (`name` its part): the hand's middle is on the wheel's rim, and nothing of the
    shoulder's end is ahead of the shoulder's place, so all of it stays. `shoulder` and `hand`, where their empties are,
    are taken as they are."""
    if len(points) < 4:
        raise ValueError("%s has %d points: too few for an arm" % (name, len(points)))
    if hand is None:
        gaps = [(distance(p, on_rim(p, wheel)), p) for p in points]
        least = min(gap for gap, _ in gaps)
        if least > GRIP:
            raise ValueError("%s does not reach the steering wheel: its nearest point is %.2f m from the rim (at most %.2f "
                             "m); move its hand onto the rim" % (name, least, GRIP))
        hand = on_rim(mean([p for gap, p in gaps if gap <= least + HAND_SIZE]), wheel)
    elif distance(hand, on_rim(hand, wheel)) > GRIP:
        raise ValueError("the empty %s is %.2f m from the steering wheel's rim: put it where the hand holds the rim"
                         % (name + HAND_MARK, distance(hand, on_rim(hand, wheel))))
    if shoulder is None:
        far = max(distance(p, hand) for p in points)
        end = [p for p in points if distance(p, hand) >= far - SHOULDER_SIZE]
        shoulder = mean(end)
        if distance(shoulder, hand) >= LEAST_ARM:
            way = unit(plus(hand, shoulder, -1))
            shoulder = plus(shoulder, way, max(dot(plus(p, shoulder, -1), way) for p in end))
    elif min(distance(p, shoulder) for p in points) > MARK_OFF:
        raise ValueError("the empty %s is %.2f m away from the mesh %s"
                         % (name + SHOULDER_MARK, min(distance(p, shoulder) for p in points), name))
    if distance(shoulder, hand) < LEAST_ARM:
        raise ValueError("%s is %.2f m long from its shoulder to its hand (at least %.2f m): it needs the arm up to the "
                         "sleeve's end, not only the hand" % (name, distance(shoulder, hand), LEAST_ARM))
    return {"shoulder": shoulder, "hand": hand}


def measure(parts, marks):
    """What the game needs of the cabin's `parts` (their points by name, only those the car has) and `marks` (the
    empties as (place, Z axis) by name): the wheel (`measure_wheel`) and the arms (`measure_arm`) by their names, {} for a
    car with a driver alone, None for a car with none of the parts."""
    lone = [mark for mark in marks if not any(mark.startswith(part) and part != DRIVER for part in parts)]
    if lone:
        raise ValueError("the empty %s marks a mesh the car does not have" % lone[0])
    if not parts:
        return None
    found = {}
    if WHEEL in parts:
        found[WHEEL] = measure_wheel(parts[WHEEL], marks.get(HUB_MARK))
    for arm in ARMS:
        if arm not in parts:
            continue
        if WHEEL not in parts:
            raise ValueError("the car has the mesh %s and no %s for its hand to hold" % (arm, WHEEL))
        places = [marks[arm + end][0] if arm + end in marks else None for end in (SHOULDER_MARK, HAND_MARK)]
        found[arm] = measure_arm(arm, parts[arm], found[WHEEL], *places)
    if all(arm in found for arm in ARMS) and found[ARMS[0]]["shoulder"][0] < found[ARMS[1]]["shoulder"][0]:
        raise ValueError("%s and %s are the wrong way round: the car's left is on the +X side" % ARMS)
    return found


def told(found):
    """What was measured, in words."""
    if WHEEL not in found:
        return "the driver has no steering wheel to hold"
    axis = found[WHEEL]["axis"]
    text = "the steering wheel is %.2f m across and leans back %.0f degrees" % (
        2 * found[WHEEL]["radius"], math.degrees(math.asin(max(-1.0, min(1.0, axis[2])))))
    for arm in ARMS:
        if arm in found:
            text += "; %s is %.2f m from shoulder to hand" % (arm, distance(found[arm]["shoulder"], found[arm]["hand"]))
    return text


def to_file(p):
    """A place (or a way) in the axes of a car's file: to the right, up, ahead."""
    return (-p[0], p[2], -p[1])


def from_file(p):
    """The inverse of `to_file`."""
    return (-p[0], -p[2], p[1])


def file_text(found):
    """The `[model.cabin]` of a car's file."""
    def numbers(values, digits):
        return "[%s]" % ", ".join(repr(round(v, digits) + 0.0) for v in to_file(values))

    text = "\n[model.cabin]\n"
    if WHEEL in found:
        text += "%s = { hub = %s, axis = %s }\n" % (WHEEL, numbers(found[WHEEL]["hub"], 3), numbers(found[WHEEL]["axis"], 4))
    for arm in ARMS:
        if arm in found:
            text += "%s = { shoulder = %s, hand = %s }\n" % (arm, numbers(found[arm]["shoulder"], 3),
                                                             numbers(found[arm]["hand"], 3))
    return text


def needed_marks(section, parts):
    """The empties an imported car needs so that it is exported with the figures of its file's `section`: {name:
    (place, Z axis)}, none for what is measured the same from its `parts`."""
    given, out = {}, {}
    if WHEEL in section:
        given[HUB_MARK] = tuple(from_file(section[WHEEL][key]) for key in ("hub", "axis"))
    for arm in ARMS:
        for key, end in (("shoulder", SHOULDER_MARK), ("hand", HAND_MARK)):
            if arm in section:
                given[arm + end] = (from_file(section[arm][key]), (0.0, 0.0, 1.0))
    wheel = None
    for mark, (place, axis) in given.items():
        part = next(p for p in (WHEEL,) + ARMS if mark.startswith(p))
        try:
            if part == WHEEL:
                wheel = measured = measure_wheel(parts.get(part, []))
                same = distance(measured["hub"], place) <= SAME_PLACE and distance(measured["axis"], unit(axis)) <= SAME_AXIS
            else:
                measured = measure_arm(part, parts.get(part, []), wheel)
                same = distance(measured["hand" if mark.endswith(HAND_MARK) else "shoulder"], place) <= SAME_PLACE
        except (ValueError, TypeError):
            same = False
        if not same:
            out[mark] = (place, axis)
            if part == WHEEL:
                wheel = measure_wheel(parts[part], (place, axis)) if part in parts else None
    return out


def self_test():
    def ring(hub, axis, radius, count=24, thick=0.012, gap=0.0):
        """A tube round `axis`, `gap` of the turn left open."""
        side = unit(cross(axis, (0.0, 0.0, 1.0)))
        up = cross(side, axis)
        out = []
        for n in range(count):
            turn = 2 * math.pi * (n + 0.5) / count * (1 - gap)
            way = plus(scaled(side, math.sin(turn)), up, math.cos(turn))
            for k in range(6):
                round_tube = 2 * math.pi * k / 6
                out.append(plus(plus(hub, way, radius + thick * math.cos(round_tube)), axis, thick * math.sin(round_tube)))
        return out

    def refused(words, call, *args):
        try:
            call(*args)
        except ValueError as why:
            assert words in str(why), why
            return
        raise AssertionError("%s is let through" % words)

    hub, axis = (-0.35, -0.2, 0.95), unit((0.0, 0.95, 0.3))
    rim = ring(hub, axis, 0.18)
    # Spokes and a middle that stands out of the ring change nothing.
    middle = [plus(plus(hub, (dx, 0, dz)), axis, 0.05) for dx in (-0.03, 0.03) for dz in (-0.03, 0.03)]
    for points in (rim, rim + middle, rim[:60] + middle + rim[60:]):
        wheel = measure_wheel(points)
        assert distance(wheel["hub"], hub) < 1e-3 and distance(wheel["axis"], axis) < 1e-3, wheel
        assert abs(wheel["radius"] - 0.18) < 1e-3
    # A flat bottom hardly moves the hub.
    flat = [p if p[2] > hub[2] - 0.15 else (p[0], p[1], hub[2] - 0.15) for p in rim]
    assert distance(measure_wheel(flat)["hub"], hub) < 0.01
    refused("not round", measure_wheel, ring(hub, axis, 0.18, gap=0.55))
    refused("not flat", measure_wheel, rim + [plus(p, axis, -0.2) for p in rim])
    refused("too few", measure_wheel, rim[:5])
    refused("metres", measure_wheel, ring(hub, axis, 18.0))
    refused("must point back", measure_wheel, ring(hub, unit((0.02, 0.0, 1.0)), 0.18))
    # The empty is taken as it is, when it can be.
    marked = measure_wheel(ring(hub, axis, 0.18, gap=0.55), (hub, scaled(axis, 3)))
    assert marked["hub"] == hub and distance(marked["axis"], axis) < 1e-9 and 0.18 < marked["radius"] < 0.2
    refused("does not point to the driver", measure_wheel, rim, (hub, (0.0, 0.0, 1.0)))
    refused("away from the mesh", measure_wheel, rim, ((0.6, 0.0, 0.9), axis))

    # An arm: rings along a line bent at the elbow, from the shoulder to a fist on the rim's left.
    wheel, grip = measure_wheel(rim), plus(hub, (0.18, 0.0, 0.0))

    def arm(end, side):
        stops = [(hub[0] + side * 0.21, 0.42, 1.0), (hub[0] + side * 0.27, 0.15, 0.85), end]
        out = []
        for a, b in zip(stops, stops[1:]):
            for n in range(7):
                at = plus(a, plus(b, a, -1), n / 6)
                out += [plus(at, (0.04 * math.cos(t), 0.0, 0.04 * math.sin(t))) for t in (0.5, 1.5, 2.5, 3.5, 4.5, 5.5)]
        return out

    left = arm(grip, 1)
    found = measure_arm(ARMS[0], left, wheel)
    assert distance(found["hand"], grip) < 0.03 and distance(found["hand"], on_rim(found["hand"], wheel)) < 1e-6, found
    way = plus(found["hand"], found["shoulder"], -1)
    assert all(dot(plus(p, found["shoulder"], -1), way) <= 1e-6 for p in left[:6]), found
    refused("does not reach", measure_arm, ARMS[0], arm(plus(grip, (0.0, 0.2, 0.0)), 1), wheel)
    refused("only the hand", measure_arm, ARMS[0], left[-12:], wheel)
    refused("from the steering wheel's rim", measure_arm, ARMS[0], left, wheel, None, hub)
    right = arm(plus(hub, (-0.18, 0.0, 0.0)), -1)
    parts = {WHEEL: rim, DRIVER: left, ARMS[0]: left, ARMS[1]: right}
    whole = measure(parts, {})
    assert set(whole) == {WHEEL, *ARMS} and measure({}, {}) is None and measure({DRIVER: left}, {}) == {}
    refused("wrong way round", measure, {WHEEL: rim, ARMS[0]: right, ARMS[1]: left}, {})
    refused("no steering_wheel", measure, {ARMS[0]: left}, {})
    refused("does not have", measure, {DRIVER: left}, {HUB_MARK: (hub, axis)})
    assert "0.36 m across and leans back 18 degrees; driver_arm_left" in told(whole), told(whole)
    # Written and read back it is the same, and needs no empties; other figures come back as empties.
    try:
        import tomllib
    except ImportError:
        tomllib = None
    if tomllib:
        section = tomllib.loads(file_text(whole))["model"]["cabin"]
        assert section[WHEEL]["hub"] == [0.35, 0.95, 0.2] and section[WHEEL]["axis"][2] < -0.9, section
        assert needed_marks(section, parts) == {}
        section[ARMS[1]]["shoulder"][1] += 0.05
        assert list(needed_marks(section, parts)) == [ARMS[1] + SHOULDER_MARK]
        assert tomllib.loads(file_text({}))["model"]["cabin"] == {}
    assert [part_of(n) for n in ("Driver", "driver.head", "driver_seat", "driver_arm_left.001")] == [
        DRIVER, DRIVER, None, ARMS[0]]
    assert almost_part("driver_seat") and not almost_part("driver.001") and not almost_part("interior")
    assert mark_of("steering_wheel_hub.001") == HUB_MARK and mark_of("driver_arm_left") is None


if __name__ == "__main__":
    self_test()
    print("self-test ok")
