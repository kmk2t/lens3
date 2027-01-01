"""Makes fixtures/bracket.glb: a mesh of several materials, without indices and names.

  python3 scripts/make-bracket.py

In millimeters, with Z up: a blue plate of 80 x 40 x 10 with a hole in the middle, and a pin of
20 x 20 x 30 that is there twice, once in the hole and once lying beside the plate. The pin is red,
and its top is green.
"""

import json
import math
import struct
from pathlib import Path

OUT = Path(__file__).parent.parent / "fixtures"
RADIUS, HEIGHT = 10, 30
BLUE, RED, GREEN = (0.0, 0.2, 1.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)


def lay(p):
    """Where a point of the pin is when it lies beside the plate"""
    return 60 + p[0], -15 + p[2], 10 - p[1]


def triangles():
    """The bracket in triangles, by color"""
    corner = math.atan2(20, 40)
    angles = [i * math.tau / 96 for i in range(96)]
    angles += [corner, math.pi - corner, math.pi + corner, math.tau - corner]
    angles.sort()
    ring = [(RADIUS * math.cos(a), RADIUS * math.sin(a)) for a in angles]
    edge = []
    for a in angles:
        x, y = math.cos(a), math.sin(a)
        far = min(40 / abs(x) if abs(x) > 1e-9 else 1e9, 20 / abs(y) if abs(y) > 1e-9 else 1e9)
        edge.append((x * far, y * far))
    colors = {BLUE: [], RED: [], GREEN: []}

    def quad(color, a, b, c, d):
        colors[color] += [(a, b, c), (a, c, d)]

    for i, (a, b) in enumerate(zip(ring, ring[1:] + ring[:1])):
        c, d = edge[(i + 1) % len(edge)], edge[i]
        quad(BLUE, (*a, 10), (*d, 10), (*c, 10), (*b, 10))
        quad(BLUE, (*a, 0), (*b, 0), (*c, 0), (*d, 0))
        quad(BLUE, (*d, 0), (*c, 0), (*c, 10), (*d, 10))
        quad(BLUE, (*b, 0), (*a, 0), (*a, 10), (*b, 10))
        top = [(0, 0, HEIGHT), (*a, HEIGHT), (*b, HEIGHT)]
        for put in (lambda p: p, lay):
            quad(RED, *(put(p) for p in [(*a, 0), (*b, 0), (*b, HEIGHT), (*a, HEIGHT)]))
            colors[RED].append(tuple(put(p) for p in [(0, 0, 0), (*b, 0), (*a, 0)]))
            colors[GREEN].append(tuple(put(p) for p in top))
    return colors


def glb(path):
    """In meters with Y up, and with colors that are linear"""
    data, views, accessors, materials, primitives = b"", [], [], [], []
    for color, faces in triangles().items():
        points = [(x / 1000, z / 1000, -y / 1000) for face in faces for x, y, z in face]
        normals = []
        for a, b, c in zip(points[::3], points[1::3], points[2::3]):
            u, v = [[q - p for p, q in zip(a, o)] for o in (b, c)]
            n = [u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2] for i in range(3)]
            length = sum(w * w for w in n) ** 0.5
            normals += [[w / length for w in n]] * 3
        for name, rows in (("POSITION", points), ("NORMAL", normals)):
            raw = b"".join(struct.pack("<3f", *row) for row in rows)
            views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(raw)})
            accessor = {"bufferView": len(accessors), "componentType": 5126, "type": "VEC3"}
            columns = list(zip(*struct.iter_unpack("<3f", raw)))
            accessor |= {"min": [min(c) for c in columns], "max": [max(c) for c in columns]}
            accessors.append(accessor | {"count": len(rows)})
            data += raw
        linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in color]
        look = {"baseColorFactor": [*linear, 1], "metallicFactor": 0, "roughnessFactor": 0.6}
        at = len(accessors) - 2
        attributes = {"POSITION": at, "NORMAL": at + 1}
        primitives.append({"attributes": attributes, "material": len(materials)})
        materials.append({"pbrMetallicRoughness": look})
    text = json.dumps({
        "asset": {"version": "2.0"},
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": primitives}],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(data)}],
    }).encode()
    text += b" " * (-len(text) % 4)
    chunks = struct.pack("<I4s", len(text), b"JSON") + text
    chunks += struct.pack("<I4s", len(data), b"BIN\0") + data
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks)


glb(OUT / "bracket.glb")
