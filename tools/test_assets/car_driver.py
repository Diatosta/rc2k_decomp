"""The Box Racer's steering wheel and its made-up driver, for make_car.py: a wheel on its hub, a body and a helmeted head,
and two arms whose gloves hold the rim. Each is made of tubes: rings of corners along a path, with a colour of the
picture "driver" for the faces between two rings. Blender's axes, metres.

Every car of a race keeps its own copy of its model in one memory, so the small parts are shaded flat: a smooth corner
takes as much of it as a point does.
"""

import math

from mathutils import Vector

# The picture: a grid of plain colours, each with its edge left out of its cell so that its neighbours do not show.
COLOURS = {
    "suit": (0.10, 0.22, 0.55), "stripe": (0.92, 0.92, 0.95), "glove": (0.13, 0.13, 0.15), "cuff": (0.95, 0.45, 0.10),
    "helmet": (0.95, 0.45, 0.10), "visor": (0.05, 0.06, 0.09), "belt": (0.75, 0.08, 0.08), "neck": (0.80, 0.80, 0.82),
    "rim": (0.10, 0.10, 0.11), "mark": (0.98, 0.82, 0.12), "spoke": (0.55, 0.56, 0.60), "boss": (0.95, 0.45, 0.10),
}
COLUMNS, CELL, EDGE = 4, 64, 12

# The wheel: its middle, the way to the driver it leans back to, the rim's radius and thickness. Its lowest point is
# just above the cabin's floor (0.8 m up), and its boss below the display on the dashboard.
HUB, LEAN, RADIUS, THICK = Vector((-0.35, -0.2, 0.93)), math.radians(30), 0.14, 0.012
AXIS = Vector((0, math.cos(LEAN), math.sin(LEAN)))
# To the driver's right and up, along the wheel.
RIGHT, UP = Vector((-1, 0, 0)), Vector((0, -math.sin(LEAN), math.cos(LEAN)))


def picture(x, y):
    colours = list(COLOURS.values())
    place = int(y // CELL) * COLUMNS + int(x // CELL)
    return colours[place] if place < len(colours) else (0.5, 0.5, 0.5)


def cell(name):
    row, column = divmod(list(COLOURS).index(name), COLUMNS)
    return column * CELL + EDGE, row * CELL + EDGE, (column + 1) * CELL - EDGE, (row + 1) * CELL - EDGE


class Mesh:
    """Points and faces, each face with its colour and whether its edges are smoothed over."""

    def __init__(self):
        self.points, self.faces, self.colours, self.smooth = [], [], [], []

    def face(self, corners, colour, smooth=True):
        self.faces.append(tuple(corners))
        self.colours.append(colour)
        self.smooth.append(smooth)

    def turn_out(self, first):
        """Turns the faces from `first` on, a closed skin, so that they are seen from outside."""
        middle = sum(self.points[min(self.faces[first]):], Vector()) / len(self.points[min(self.faces[first]):])
        volume = 0.0
        for face in self.faces[first:]:
            a, *rest = (self.points[k] - middle for k in face)
            volume += sum(a.cross(b).dot(c) for b, c in zip(rest, rest[1:]))
        if volume < 0:
            self.faces[first:] = [face[::-1] for face in self.faces[first:]]

    def tube(self, rings, colours, closed=False, smooth=True):
        """The skin over `rings` (lists of as many places), its ends closed; `colours[n]` is that of the faces from ring
        n on."""
        numbers, first = [], len(self.faces)
        for ring in rings:
            numbers.append(range(len(self.points), len(self.points) + len(ring)))
            self.points += ring
        count, size = len(rings), len(rings[0])
        for n in range(count if closed else count - 1):
            one, two = numbers[n], numbers[(n + 1) % count]
            for k in range(size):
                self.face((one[k], one[(k + 1) % size], two[(k + 1) % size], two[k]), colours[n % len(colours)],
                          smooth)
        if not closed:
            self.face(reversed(numbers[0]), colours[0], False)
            self.face(numbers[-1], colours[min(count, len(colours)) - 1], False)
        self.turn_out(first)

    def box(self, middle, right, up, out, colour):
        corners = [middle + right * a + up * b + out * c for c in (-1, 1) for b in (-1, 1) for a in (-1, 1)]
        base, first = len(self.points), len(self.faces)
        self.points += corners
        for quad in ((4, 5, 7, 6), (1, 0, 2, 3), (5, 1, 3, 7), (0, 4, 6, 2), (6, 7, 3, 2), (0, 1, 5, 4)):
            self.face([base + k for k in quad], colour, False)
        self.turn_out(first)


def ring(middle, way, wide, high=None, sides=8, up=Vector((0, 0, 1))):
    """A ring round `middle` across `way`, `wide` and `high` from its middle to its edges."""
    way = way.normalized()
    across = way.cross(up).normalized()
    above = across.cross(way)
    high = wide if high is None else high
    # Half a step round, so that a ring lies on flats.
    turns = [2 * math.pi * (k + 0.5) / sides for k in range(sides)]
    return [middle + across * wide * math.cos(t) + above * high * math.sin(t) for t in turns]


def tube_along(mesh, stops, colours, sides=8, smooth=True):
    """A tube through `stops` (place, radius), its rings square to the path."""
    rings = []
    for n, (place, radius) in enumerate(stops):
        before, after = stops[max(n - 1, 0)][0], stops[min(n + 1, len(stops) - 1)][0]
        rings.append(ring(place, after - before, radius, sides=sides))
    mesh.tube(rings, colours, smooth=smooth)


def steering_wheel():
    mesh = Mesh()
    count, sides = 24, 5
    rings, colours = [], []
    for n in range(count):
        turn = 2 * math.pi * (n + 0.5) / count
        way = RIGHT * math.sin(turn) + UP * math.cos(turn)
        rings.append([HUB + way * (RADIUS + THICK * math.cos(t)) + AXIS * THICK * math.sin(t)
                      for t in (2 * math.pi * k / sides for k in range(sides))])
        # A mark at the top, which shows how far the wheel is turned.
        colours.append("mark" if n == count - 1 else "rim")
    mesh.tube(rings, colours, closed=True, smooth=False)
    # Three flat spokes, left, right and down, and the boss with the horn's button.
    for angle in (90, 180, 270):
        way = RIGHT * math.sin(math.radians(angle)) + UP * math.cos(math.radians(angle))
        mesh.box(HUB + way * RADIUS * 0.56 - AXIS * 0.008, way * RADIUS * 0.4, AXIS.cross(way) * 0.016, AXIS * 0.004, "spoke")
    for radius, foot, top, colour in ((0.032, -0.03, 0.008, "rim"), (0.019, 0.008, 0.016, "boss")):
        mesh.tube([ring(HUB + AXIS * at, AXIS, radius) for at in (foot, top)], [colour], smooth=False)
    return mesh


def driver():
    """The body from the waist up, with its belts, the neck and the helmet."""
    mesh = Mesh()
    x = HUB.x
    # The body: wide and flat rings from the seat up to the shoulders.
    body = [(0.78, 0.43, 0.150, 0.100), (0.86, 0.43, 0.165, 0.105), (0.94, 0.43, 0.180, 0.105), (0.99, 0.43, 0.175, 0.095),
            (1.03, 0.43, 0.120, 0.075), (1.045, 0.43, 0.060, 0.055)]
    rings = [ring(Vector((x, y, z)), Vector((0, 0, 1)), wide, deep, 12, Vector((0, -1, 0))) for z, y, wide, deep in body]
    mesh.tube(rings, ["suit", "suit", "suit", "suit", "neck"])
    for side in (-1, 1):
        mesh.box(Vector((x + side * 0.075, 0.325, 0.90)), Vector((0.02, 0, 0)), Vector((0, 0.004, 0.10)),
                 Vector((0, -0.006, 0)), "belt")
    # The head: a neck and a helmet of rings, the visor its front.
    middle = Vector((x, 0.43, 1.135))
    heights = [-0.100, -0.085, -0.045, 0.005, 0.050, 0.080, 0.098]
    rings = []
    for height in heights:
        half = math.sqrt(max(1 - (height / 0.105) ** 2, 0.02))
        rings.append(ring(middle + Vector((0, 0, height)), Vector((0, 0, 1)), 0.092 * half, 0.108 * half, 14, Vector((0, -1, 0))))
    before = len(mesh.faces)
    mesh.tube(rings, ["neck", "helmet", "visor", "visor", "stripe", "helmet"])
    for n in range(before, len(mesh.faces)):
        # The visor is only as wide as the face.
        front = min((mesh.points[c] - middle).y for c in mesh.faces[n])
        if mesh.colours[n] == "visor" and front > -0.075:
            mesh.colours[n] = "helmet"
    return mesh


def arm(side):
    """The arm on the car's left (`side` 1) or right (-1): from the shoulder over the elbow to a fist round the rim."""
    mesh = Mesh()
    grip = HUB + Vector((side * RADIUS, 0, 0))
    shoulder, elbow = Vector((HUB.x + side * 0.165, 0.43, 0.975)), Vector((HUB.x + side * 0.235, 0.17, 0.85))
    wrist = grip + (elbow - grip).normalized() * 0.075
    between = lambda a, b, t: a + (b - a) * t  # noqa: E731
    stops = [(shoulder - (elbow - shoulder).normalized() * 0.03, 0.036), (shoulder, 0.058),
             (between(shoulder, elbow, 0.25), 0.056), (between(shoulder, elbow, 0.45), 0.052),
             (between(shoulder, elbow, 0.6), 0.050), (between(shoulder, elbow, 0.85), 0.046),
             (elbow + Vector((side * 0.006, 0, -0.004)), 0.045),
             (between(elbow, wrist, 0.15), 0.044), (between(elbow, wrist, 0.45), 0.042), (between(elbow, wrist, 0.8), 0.035),
             (between(elbow, wrist, 0.88), 0.037), (wrist, 0.034)]
    tube_along(mesh, stops, ["suit", "suit", "suit", "stripe", "suit", "suit", "suit", "suit", "suit", "cuff", "cuff"])
    # The fist: a rounded palm on the driver's side of the rim, four fingers round its far side and the thumb over it.
    way = (grip - wrist).normalized()
    palm = grip + AXIS * 0.026 + Vector((side * 0.012, 0, 0))
    mesh.tube([ring(wrist, way, 0.030), ring(between(wrist, palm, 0.5), way, 0.034, 0.038), ring(palm, way, 0.030, 0.042),
               ring(palm + way * 0.02, way, 0.018, 0.034)], ["glove"])
    out = Vector((side, 0, 0))
    for n in range(4):
        # Each finger goes round the rim (which runs up and down here) from the outside.
        foot = grip + UP * (0.030 - 0.020 * n)
        path = [foot + out * 0.030 + AXIS * 0.020, foot + out * 0.029 - AXIS * 0.018, foot - out * 0.014 - AXIS * 0.026,
                foot - out * 0.026 + AXIS * 0.002]
        rings = []
        for k, place in enumerate(path):
            along = path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)]
            rings.append(ring(place, along, 0.0105, sides=5, up=UP))
        mesh.tube(rings, ["glove"], smooth=False)
    thumb = [palm + UP * 0.022, grip + UP * 0.045 + AXIS * 0.022 - out * 0.002, grip + UP * 0.058 + AXIS * 0.014 - out * 0.018]
    tube_along(mesh, list(zip(thumb, (0.014, 0.012, 0.009))), ["glove"], 5, smooth=False)
    return mesh


def parts():
    """The meshes by their names."""
    return {"steering_wheel": steering_wheel(), "driver": driver(), "driver_arm_left": arm(1), "driver_arm_right": arm(-1)}
