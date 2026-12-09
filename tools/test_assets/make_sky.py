"""Makes the sk1_sky mod's model and picture (run: python3 tools/test_assets/make_sky.py <repository> <mod folder>; the folder needs models/ and pictures/)."""
import math, sys
sys.path.insert(0, sys.argv[1] + "/tools/blender")
import rc2k_assets as a
mod = sys.argv[2]
SEG = 12
# Rings from the apex down: (height, radius); the last ring is below the horizon.
RINGS = [(1.5, 0.0), (1.06, 1.06), (0.0, 1.5), (-0.75, 1.5)]
points = []
ring_first = []
for y, r in RINGS:
    ring_first.append(len(points))
    if r == 0.0:
        points.append((0.0, y, 0.0))
    else:
        for k in range(SEG):
            t = 2 * math.pi * k / SEG
            points.append((r * math.cos(t), y, r * math.sin(t)))
faces = []
def v_of(ring):  # picture row: the top at 0, the bottom at 255
    return 255.0 * ring / (len(RINGS) - 1)
for k in range(SEG):
    k2 = (k + 1) % SEG
    u0, u1 = 255.0 * k / SEG, 255.0 * (k + 1) / SEG
    faces.append({"corners": [(0, 128.0, 0.0), (ring_first[1] + k, u0, v_of(1)), (ring_first[1] + k2, u1, v_of(1))],
                  "place": 0, "normal": (0.0, -1.0, 0.0)})
for ring in (1, 2):
    for k in range(SEG):
        k2 = (k + 1) % SEG
        u0, u1 = 255.0 * k / SEG, 255.0 * (k + 1) / SEG
        top, bot = ring_first[ring], ring_first[ring + 1]
        faces.append({"corners": [(bot + k, u0, v_of(ring + 1)), (bot + k2, u1, v_of(ring + 1)),
                                  (top + k2, u1, v_of(ring)), (top + k, u0, v_of(ring))],
                      "place": 0, "normal": (0.0, -1.0, 0.0)})
open(mod + "/models/dusk.ro3", "wb").write(a.build_ro3(points, faces))
# The picture: violet at the top to orange at the horizon, with pale stripes.
rows = []
for y in range(256):
    t = y / 255.0
    top, hor = (70, 20, 120), (255, 140, 40)
    base = [top[i] + (hor[i] - top[i]) * t for i in range(3)]
    if (y // 16) % 2 == 1 and y > 96:
        base = [min(255, c + 40) for c in base]
    rows += [int(c) for c in base] * 256
open(mod + "/pictures/glow.pcx", "wb").write(a.pcx_bytes(256, 256, bytes(rows)))
