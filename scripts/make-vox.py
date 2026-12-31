"""Makes fixtures/house.vox, and tells what the tests expect of it:

  python3 scripts/make-vox.py

A house with a window of glass, a lamp and a roof of metal, and one tree that stands there twice. The
second one is turned. A third one is hidden. In MagicaVoxel Z is up.
"""

import json
import struct
import sys
from pathlib import Path

OUT = Path(__file__).parent.parent / "fixtures" / "house.vox"

WALL, ROOF, GLASS, LAMP, DOOR, TRUNK, LEAF, SNOW = range(1, 9)
COLORS = {
    WALL: (222, 205, 170),
    ROOF: (190, 90, 60),
    GLASS: (120, 190, 230),
    LAMP: (255, 200, 60),
    DOOR: (120, 70, 40),
    TRUNK: (95, 65, 40),
    LEAF: (60, 140, 60),
    SNOW: (240, 245, 250),
}
MATERIALS = {
    ROOF: {"_type": "_metal", "_metal": "0.5", "_rough": "0.4"},
    GLASS: {"_type": "_glass", "_trans": "0.6", "_rough": "0.1"},
    LAMP: {"_type": "_emit", "_emit": "0.8"},
}


def house():
    """9 x 7 x 9, with nothing inside"""
    size, voxels = (9, 7, 9), {}
    for x in range(1, 8):
        for y in range(1, 6):
            for z in range(5):
                if x in (1, 7) or y in (1, 5) or z == 0:
                    voxels[x, y, z] = WALL
    for z in range(1, 4):
        voxels[2, 1, z] = DOOR
    for x in (4, 5, 6):
        for z in (2, 3):
            voxels[x, 1, z] = GLASS
    voxels[3, 0, 3] = LAMP
    for step in range(4):
        for x in range(9):
            for y in range(step, 7 - step):
                voxels[x, y, 5 + step] = ROOF
    return size, voxels


def tree():
    """5 x 4 x 7. It leans to one side, so it can be seen how it is turned."""
    size, voxels = (5, 4, 7), {}
    for z in range(3):
        voxels[1, 1, z] = TRUNK
    for x in range(5):
        for y in range(4):
            for z in range(3, 6):
                if (x, y) not in ((0, 0), (4, 0), (0, 3), (4, 3)):
                    voxels[x, y, z] = LEAF
    voxels[1, 1, 6] = SNOW
    voxels[2, 1, 6] = SNOW
    return size, voxels


# The rows of a matrix that turns by 90 degrees around Z: (x, y, z) goes to (-y, x, z).
TURNED = ((0, -1, 0), (1, 0, 0), (0, 0, 1))
STRAIGHT = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
PLACES = [
    # Name, model, turn, place, layer
    ("House", house, STRAIGHT, (0, 0, 4), 0),
    ("Tree", tree, STRAIGHT, (9, 0, 3), 0),
    ("Turned tree", tree, TURNED, (-8, -2, 3), 0),
    ("Hidden tree", tree, STRAIGHT, (20, 0, 3), 1),
]


def text(s):
    return struct.pack("<I", len(s)) + s.encode()


def words(d):
    return struct.pack("<I", len(d)) + b"".join(text(k) + text(v) for k, v in d.items())


def chunk(name, content, inside=b""):
    return name + struct.pack("<II", len(content), len(inside)) + content + inside


def rotation(rows):
    columns = [next(i for i, v in enumerate(row) if v) for row in rows]
    signs = [int(sum(row) < 0) for row in rows]
    return columns[0] | columns[1] << 2 | signs[0] << 4 | signs[1] << 5 | signs[2] << 6


def write():
    models = [house, tree]
    chunks = []
    for size, voxels in (m() for m in models):
        chunks.append(chunk(b"SIZE", struct.pack("<3I", *size)))
        body = b"".join(bytes((*at, color)) for at, color in voxels.items())
        chunks.append(chunk(b"XYZI", struct.pack("<I", len(voxels)) + body))
    last = 2 ** 32 - 1
    top = {"_t": "0 0 0"}
    chunks.append(chunk(b"nTRN", struct.pack("<I", 0) + words({}) + struct.pack("<4I", 1, last, last, 1) + words(top)))
    children = [2 + 2 * i for i in range(len(PLACES))]
    chunks.append(
        chunk(b"nGRP", struct.pack("<I", 1) + words({}) + struct.pack(f"<{1 + len(children)}I", len(children), *children))
    )
    for i, (name, model, turn, place, layer) in zip(children, PLACES):
        frame = {"_r": str(rotation(turn)), "_t": " ".join(map(str, place))}
        head = struct.pack("<I", i) + words({"_name": name})
        chunks.append(chunk(b"nTRN", head + struct.pack("<4I", i + 1, last, layer, 1) + words(frame)))
        shape = struct.pack("<I", i + 1) + words({}) + struct.pack("<II", 1, models.index(model))
        chunks.append(chunk(b"nSHP", shape + words({})))
    for i, about in enumerate(({"_name": "Shown"}, {"_name": "Hidden", "_hidden": "1"})):
        chunks.append(chunk(b"LAYR", struct.pack("<I", i) + words(about) + struct.pack("<I", last)))
    colors = [(*COLORS.get(i, (75, 75, 75)), 255) for i in range(1, 256)] + [(0, 0, 0, 0)]
    chunks.append(chunk(b"RGBA", b"".join(map(bytes, colors))))
    for i in range(1, 256):
        about = MATERIALS.get(i, {"_type": "_diffuse", "_rough": "0.1"})
        chunks.append(chunk(b"MATL", struct.pack("<I", i) + words(about)))
    OUT.write_bytes(b"VOX " + struct.pack("<I", 200) + chunk(b"MAIN", b"", b"".join(chunks)))


def expected():
    """The box around all in the coordinates of glTF, and the area of every color"""
    low, high, areas = [1e9] * 3, [-1e9] * 3, dict.fromkeys(COLORS, 0)
    for _, model, turn, place, layer in PLACES:
        if layer:
            continue
        size, voxels = model()
        for at, color in voxels.items():
            for corner in range(8):
                p = [at[k] + (corner >> k & 1) - size[k] // 2 for k in range(3)]
                x, y, z = (sum(r * v for r, v in zip(row, p)) + t for row, t in zip(turn, place))
                for k, v in enumerate((x, z, -y)):
                    low[k], high[k] = min(low[k], v), max(high[k], v)
            for k in range(3):
                for step in (-1, 1):
                    next_to = list(at)
                    next_to[k] += step
                    other = voxels.get(tuple(next_to))
                    areas[color] += other is None or (other == GLASS and color != GLASS)
    return {"low": low, "high": high, "areas": list(areas.values())}


if __name__ == "__main__":
    write()
    json.dump(expected(), sys.stdout)
    print()
