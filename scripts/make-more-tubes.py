"""Makes the tube of make-tube.py in the formats that Blender does not write:

  python3 scripts/make-more-tubes.py

The image is fixtures/tube.png, from make-tube.py. Nothing but Python is needed.
"""

import gzip
import io
import struct
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from tube_shape import shares, tube

OUT = Path(__file__).parent.parent / "fixtures"

vertices, faces, uvs = tube()


def whole_vertices():
    """For formats where a UV belongs to a vertex: the vertices as (number, UV), and the triangles"""
    known, triangles, at = {}, [], 0
    for face in faces:
        own = [known.setdefault((i, uvs[at + k]), len(known)) for k, i in enumerate(face)]
        triangles += [(own[0], own[k], own[k + 1]) for k in range(1, len(own) - 1)]
        at += len(face)
    return list(known), triangles


def chunk(id, *parts):
    body = b"".join(parts)
    return struct.pack("<HI", id, 6 + len(body)) + body


def three_ds():
    whole, triangles = whole_vertices()
    count = struct.pack("<H", len(triangles))
    paint = chunk(
        0xAFFF,
        chunk(0xA000, b"Paint\0"),
        chunk(0xA020, chunk(0x0011, bytes((200, 200, 200)))),
        chunk(0xA040, chunk(0x0030, struct.pack("<H", 40))),
        chunk(0xA200, chunk(0x0030, struct.pack("<H", 100)), chunk(0xA300, b"tube.png\0")),
    )
    shape = chunk(
        0x4100,
        chunk(0x4110, struct.pack("<H", len(whole)), *(struct.pack("<3f", *vertices[i]) for i, _ in whole)),
        chunk(0x4140, struct.pack("<H", len(whole)), *(struct.pack("<2f", *uv) for _, uv in whole)),
        chunk(
            0x4120,
            count,
            *(struct.pack("<4H", *t, 7) for t in triangles),
            chunk(0x4130, b"Paint\0", count, *(struct.pack("<H", i) for i in range(len(triangles)))),
            # Every face is flat.
            chunk(0x4150, bytes(4 * len(triangles))),
        ),
    )
    editor = chunk(0x3D3D, chunk(0x3D3E, struct.pack("<I", 3)), paint, chunk(0x4000, b"Tube\0", shape))
    return chunk(0x4D4D, chunk(0x0002, struct.pack("<I", 3)), editor)


def mmd_corners():
    """MikuMikuDance has Y up and Z away from the viewer. Every face has vertices of its own, with a
    normal: (place, normal, UV with 0 at the top, share of the upper bone)."""
    turn = lambda v: (v[0], v[2], v[1])
    out, triangles, at = [], [], 0
    upper = shares(vertices)
    for face in faces:
        a, b, c = (vertices[i] for i in face[:3])
        u, v = ([q - p for p, q in zip(a, other)] for other in (b, c))
        normal = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        length = sum(n * n for n in normal) ** 0.5
        normal = turn([n / length for n in normal])
        first = len(out)
        for k, i in enumerate(face):
            x, y = uvs[at + k]
            out.append((turn(vertices[i]), normal, (x, 1 - y), upper[i]))
        triangles += [(first, first + k + 1, first + k) for k in range(1, len(face) - 1)]
        at += len(face)
    return out, triangles


BONES = [("下", (0, 0, 0), -1), ("上", (0, 1, 0), 0)]


def pmx():
    corners, triangles = mmd_corners()
    text = lambda t: struct.pack("<I", len(t.encode("utf-16-le"))) + t.encode("utf-16-le")
    out = [b"PMX ", struct.pack("<f9B", 2, 8, 0, 0, 1, 1, 1, 1, 1, 1)]
    out += [text("筒"), text("Tube"), text(""), text("")]
    out.append(struct.pack("<I", len(corners)))
    for place, normal, uv, share in corners:
        out.append(struct.pack("<8f", *place, *normal, *uv))
        # It follows one bone, or two of them.
        out.append(struct.pack("<2Bf", 0, share == 1, 1) if share in (0, 1) else struct.pack("<3B2f", 1, 1, 0, share, 1))
    out.append(struct.pack("<I", 3 * len(triangles)))
    out += [bytes(t) for t in triangles]
    out += [struct.pack("<I", 1), text("tube.png")]
    out += [struct.pack("<I", 1), text("紙"), text("Paint")]
    out.append(struct.pack("<11f", 1, 1, 1, 1, 0, 0, 0, 5, 0.5, 0.5, 0.5))
    out.append(struct.pack("<B5f5B", 0, 0, 0, 0, 1, 1, 0, 255, 0, 1, 0))
    out += [text(""), struct.pack("<I", 3 * len(triangles))]
    out.append(struct.pack("<I", len(BONES)))
    for name, place, parent in BONES:
        # It can turn, and points to a place.
        out += [text(name), text(""), struct.pack("<3fbiH3f", *place, parent, 0, 0x1A, 0, 1, 0)]
    # No faces, frames, bodies or joints
    out.append(bytes(16))
    return b"".join(out)


def pmd():
    corners, triangles = mmd_corners()
    text = lambda t, size: t.encode("shift_jis").ljust(size, b"\0")
    out = [b"Pmd", struct.pack("<f", 1), text("筒", 20), text("", 256)]
    out.append(struct.pack("<I", len(corners)))
    out += [struct.pack("<8f2H2B", *p, *n, *uv, 1, 0, round(share * 100), 0) for p, n, uv, share in corners]
    out.append(struct.pack("<I", 3 * len(triangles)))
    out += [struct.pack("<3H", *t) for t in triangles]
    out.append(struct.pack("<I", 1))
    out.append(struct.pack("<11f2BI", 1, 1, 1, 1, 5, 0, 0, 0, 0.5, 0.5, 0.5, 0, 0, 3 * len(triangles)))
    out.append(text("tube.png", 20))
    out.append(struct.pack("<H", len(BONES)))
    for name, place, parent in BONES:
        out += [text(name, 20), struct.pack("<2HBH3f", parent & 0xFFFF, 0, 0, 0, *place)]
    # Nothing that pulls, and no faces
    out.append(bytes(4))
    return b"".join(out)


def dots(n=8):
    """Points all over the tube, with the color that the image has there: (place, color)"""
    # The image: red, green, blue and yellow, from the lower left
    colors = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)]
    out, at = {}, 0
    for face in faces:
        own = [(*vertices[i], *uvs[at + k]) for k, i in enumerate(face)]
        at += len(face)
        # Every face as triangles, except that those of a wall make up one side
        corners = [own] if len(own) == 4 else [(own[0], own[k], own[k + 1], own[0]) for k in range(1, len(own) - 1)]
        for a, b, c, d in corners:
            for i in range(n + 1):
                for k in range(n + 1):
                    u, v = i / n, k / n
                    share = ((1 - u) * (1 - v), u * (1 - v), u * v, (1 - u) * v)
                    p = [sum(s * q[m] for s, q in zip(share, (a, b, c, d))) for m in range(5)]
                    place = tuple(round(v, 6) + 0.0 for v in p[:3])
                    out.setdefault(place, colors[(p[3] >= 0.5) + 2 * (p[4] >= 0.5)])
    return list(out.items())


def lzf(data):
    """Packs in the way that LZF unpacks: bytes as they are, or some that came before."""
    out, plain, seen, at = bytearray(), bytearray(), {}, 0

    def flush():
        for i in range(0, len(plain), 32):
            out.append(len(plain[i : i + 32]) - 1)
            out.extend(plain[i : i + 32])
        plain.clear()

    while at < len(data):
        key = data[at : at + 3]
        before, length = seen.get(key), 3
        seen[key] = at
        if len(key) < 3 or before is None or at - before > 8192:
            plain.append(data[at])
            at += 1
            continue
        while length < 264 and at + length < len(data) and data[before + length] == data[at + length]:
            length += 1
        flush()
        back = at - before - 1
        if length < 9:
            out.append((length - 2) << 5 | back >> 8)
        else:
            out += bytes((7 << 5 | back >> 8, length - 9))
        out.append(back & 255)
        at += length
    flush()
    return bytes(out)


def pcd():
    points = dots()
    head = f"""# .PCD v0.7 - Point Cloud Data file format
VERSION 0.7
FIELDS x y z rgb
SIZE 4 4 4 4
TYPE F F F U
COUNT 1 1 1 1
WIDTH {len(points)}
HEIGHT 1
VIEWPOINT 0 0 0 1 0 0 0
POINTS {len(points)}
DATA binary_compressed
"""
    fields = [[struct.pack("<f", place[k]) for place, _ in points] for k in range(3)]
    fields.append([struct.pack("<I", r << 16 | g << 8 | b) for _, (r, g, b) in points])
    data = b"".join(v for field in fields for v in field)
    packed = lzf(data)
    return head.encode() + struct.pack("<2I", len(packed), len(data)) + packed


def xyz():
    line = lambda place, color: " ".join([*(f"{v:.6g}" for v in place), *map(str, color)])
    return ("\n".join(line(*p) for p in dots()) + "\n").encode()


def face_colors():
    """The color of the image in the middle of every face"""
    colors = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)]
    out, at = [], 0
    for face in faces:
        u, v = (sum(uv[k] for uv in uvs[at : at + len(face)]) / len(face) for k in range(2))
        at += len(face)
        out.append(colors[(u > 0.5) + 2 * (v > 0.5)])
    return out


def off():
    # Y is up.
    out = ["OFF", f"{len(vertices)} {len(faces)} 0"]
    out += [f"{x:.6g} {z:.6g} {-y:.6g}" for x, y, z in vertices]
    out += [" ".join(map(str, (len(f), *f, *c))) for f, c in zip(faces, face_colors())]
    return ("\n".join(out) + "\n").encode()


def amf():
    """The tube in millimeters, packed. A constellation turns and moves it, and it was made so that it
    ends where it has to be."""
    tag = lambda name, *parts: f"<{name}>{''.join(parts)}</{name.split()[0]}>"
    number = lambda **values: "".join(tag(k, f"{v:.6g}") for k, v in values.items())
    lists = []
    for x, y, z in vertices:
        # Around X by 90 degrees, then around Z by 90 degrees, and 100 mm to the side: undone here
        x, y, z = 1000 * x - 100, 1000 * y, 1000 * z
        x, y, z = y, -x, z
        x, y, z = x, z, -y
        lists.append(tag("vertex", tag("coordinates", number(x=x, y=y, z=z))))
    sides = []
    for face, color in zip(faces, face_colors()):
        color = tag("color", number(**{k: v / 255 for k, v in zip("rgb", color)}))
        for k in range(1, len(face) - 1):
            sides.append(tag("triangle", color, number(v1=face[0], v2=face[k], v3=face[k + 1])))
    mesh = tag("mesh", tag("vertices", *lists), "\n", tag("volume", *sides))
    place = tag('instance objectid="1"', number(deltax=100, rx=90, rz=90))
    text = '<?xml version="1.0" encoding="UTF-8"?>\n' + tag(
        'amf unit="millimeter" version="1.1"',
        tag('object id="1"', tag('metadata type="name"', "Tube"), mesh),
        "\n",
        tag('constellation id="2"', place),
    )
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        # Always with the same date
        z.writestr(zipfile.ZipInfo("tube.amf"), text, zipfile.ZIP_DEFLATED)
    return out.getvalue()


def upright():
    """The vertices with Y up, as text"""
    return ", ".join(f"{x:.6g} {z:.6g} {-y:.6g}" for x, y, z in vertices)


def outlines(numbers):
    """A number for every corner, with -1 after every face"""
    numbers = iter(numbers)
    return " ".join(" ".join(str(next(numbers)) for _ in face) + " -1" for face in faces)


def vrml():
    """The tube lies 10 m away on its side in half the size, and three transforms put it back."""
    places = outlines(i for face in faces for i in face)
    points = ", ".join(f"{x / 2 + 5:.6g} {y / 2:.6g} {z / 2:.6g}" for x, y, z in vertices)
    text = f"""#VRML V2.0 utf8
# Packed with gzip, as many are
WorldInfo {{ title "A \\"tube\\" {{" }}
DEF Back Transform {{
  translation -5 0 0 scale 2 2 2 center 5 0 0
  children DEF Up Transform {{
    rotation 1 0 0 -1.5707963 center 5 0 0
    children [
      DEF Tube Shape {{
        appearance Appearance {{
          material DEF Paint Material {{ diffuseColor .2 .2 .2 }}
          texture ImageTexture {{ url [ "tube.png", "https://example.com/tube.png" ] }}
        }}
        geometry IndexedFaceSet {{
          coord Coordinate {{ point [ {points} ] }}
          coordIndex [ {places} ]
          texCoord TextureCoordinate {{ point [ {", ".join(f"{u:.6g} {v:.6g}" for u, v in uvs)} ] }}
          texCoordIndex [ {outlines(range(len(uvs)))} ]
        }}
      }}
    ]
  }}
}}
DEF Clock TimeSensor {{ cycleInterval 1 loop TRUE }}
DEF Turn OrientationInterpolator {{ key [ 0, 1 ] keyValue [ 1 0 0 -1.5707963, 1 0 0 0 ] }}
ROUTE Clock.fraction_changed TO Turn.set_fraction
ROUTE Turn.value_changed TO Up.set_rotation
"""
    return gzip.compress(text.encode(), mtime=0)


def x3d():
    """The tube as the skin of a body with two joints, the upper of which bends"""
    upper = shares(vertices)
    joint = lambda name, center, all, rest="": (
        f'<HAnimJoint DEF="{name}" name="{name}" center="{center}"'
        f' skinCoordIndex="{" ".join(str(i) for i, w in enumerate(all) if w)}"'
        f' skinCoordWeight="{" ".join(f"{w:.6g}" for w in all if w)}">{rest}</HAnimJoint>'
    )
    top = joint("Upper", "0 1 0", upper)
    bottom = joint("Lower", "0 0 0", [1 - w for w in upper], top)
    bottom = bottom.replace("<HAnimJoint ", '<HAnimJoint containerField="skeleton" ', 1)
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE X3D PUBLIC "ISO//Web3D//DTD X3D 3.3//EN" "https://www.web3d.org/specifications/x3d-3.3.dtd">
<X3D profile="Full" version="3.3">
<head><unit category="length" name="centimeters" conversionFactor="0.01"/></head>
<Scene>
<Transform scale="100 100 100"><HAnimHumanoid DEF="Body" name="Tube" version="2.0">
<Coordinate DEF="Places" containerField="skinCoord" point="{upright()}"/>
{bottom}
<HAnimJoint USE="Lower" containerField="joints"/><HAnimJoint USE="Upper" containerField="joints"/>
<Shape DEF="Tube" containerField="skin">
<Appearance><Material/><ImageTexture url='"tube.png"'/></Appearance>
<IndexedFaceSet coordIndex="{outlines(i for face in faces for i in face)}"
 texCoordIndex="{outlines(range(len(uvs)))}"><Coordinate USE="Places"/>
<TextureCoordinate point="{", ".join(f"{u:.6g} {v:.6g}" for u, v in uvs)}"/></IndexedFaceSet></Shape>
</HAnimHumanoid></Transform>
<TimeSensor DEF="Clock" loop="true"/>
<OrientationInterpolator DEF="Bend" key="0 1" keyValue="1 0 0 0 1 0 0 1.5707963"/>
<ROUTE fromNode="Clock" fromField="fraction_changed" toNode="Bend" toField="set_fraction"/>
<ROUTE fromNode="Bend" fromField="value_changed" toNode="Upper" toField="set_rotation"/>
</Scene></X3D>
""".encode()


FILES = {
    "tube.3ds": three_ds,
    "tube.pmx": pmx,
    "tube.pmd": pmd,
    "tube.pcd": pcd,
    "tube.xyz": xyz,
    "tube.off": off,
    "tube.amf": amf,
    "tube.wrl": vrml,
    "tube.x3d": x3d,
}

for name, write in FILES.items():
    (OUT / name).write_bytes(write())
    print(name, (OUT / name).stat().st_size)
