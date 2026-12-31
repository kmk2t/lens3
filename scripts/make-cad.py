"""Makes fixtures/bracket.*: one assembly in every CAD format that can be written, to compare them.

  python3 scripts/make-cad.py                  writes the STEP file
  CADMPEG=path/to/cadmpeg python3 scripts/make-cad.py    and turns it into the other formats

`cadmpeg` is the command of https://crates.io/crates/cadmpeg, in the version of Cargo.toml.

In millimeters, with Z up: a blue plate of 80 x 40 x 10 with a hole in the middle, and a pin of
20 x 20 x 30 that is there twice, once in the hole and once lying beside the plate. The pin is red,
and its top is green.
"""

import json
import math
import os
import struct
import subprocess
import uuid
import zipfile
import zlib
from pathlib import Path

OUT = Path(__file__).parent.parent / "fixtures"
RADIUS, HEIGHT = 10, 30
BLUE, RED, GREEN = (0.0, 0.2, 1.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)


class Step:
    def __init__(self):
        self.lines = []
        self.lying = False

    def __call__(self, text):
        self.lines.append(text)
        return f"#{len(self.lines)}"

    def point(self, p):
        p = lay(p) if self.lying else p
        return self(f"CARTESIAN_POINT('',({real(p)}))")

    def direction(self, d):
        d = (d[0], d[2], -d[1]) if self.lying else d
        return self(f"DIRECTION('',({real(d)}))")

    def axes(self, origin=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
        return self(
            f"AXIS2_PLACEMENT_3D('',{self.point(origin)},{self.direction(z)},{self.direction(x)})"
        )

    def vertex(self, p):
        return self(f"VERTEX_POINT('',{self.point(p)})"), p

    def edge(self, a, b):
        (start, p), (end, q) = a, b
        way = [w - v for v, w in zip(p, q)]
        length = sum(w * w for w in way) ** 0.5
        vector = self(f"VECTOR('',{self.direction([w / length for w in way])},{length:.1f})")
        line = self(f"LINE('',{self.point(p)},{vector})")
        return self(f"EDGE_CURVE('',{start},{end},{line},.T.)")

    def circle(self, vertex, z):
        curve = self(f"CIRCLE('',{self.axes((0, 0, z))},{RADIUS:.1f})")
        return self(f"EDGE_CURVE('',{vertex[0]},{vertex[0]},{curve},.T.)")

    def face(self, surface, *loops, same=True):
        """Every loop is a list of edges, each with whether it runs along its curve."""
        bounds = []
        for i, loop in enumerate(loops):
            uses = [self(f"ORIENTED_EDGE('',*,*,{e},{flag(way)})") for e, way in loop]
            ring = self(f"EDGE_LOOP('',({','.join(uses)}))")
            kind = "FACE_BOUND" if i else "FACE_OUTER_BOUND"
            bounds.append(self(f"{kind}('',{ring},.T.)"))
        return self(f"ADVANCED_FACE('',({','.join(bounds)}),{surface},{flag(same)})")

    def solid(self, name, faces):
        shell = self(f"CLOSED_SHELL('',({','.join(faces)}))")
        return self(f"MANIFOLD_SOLID_BREP('{name}',{shell})")

    def paint(self, item, color):
        rgb = self(f"COLOUR_RGB('',{real(color)})")
        fill = self(f"FILL_AREA_STYLE_COLOUR('',{rgb})")
        area = self(f"SURFACE_STYLE_FILL_AREA({self(f'FILL_AREA_STYLE({chr(39) * 2},({fill}))')})")
        side = self(f"SURFACE_SIDE_STYLE('',({area}))")
        use = self(f"SURFACE_STYLE_USAGE(.BOTH.,{side})")
        return self(f"STYLED_ITEM('color',({self(f'PRESENTATION_STYLE_ASSIGNMENT(({use}))')}),{item})")


def lay(p):
    """Where a point of the pin is when it lies beside the plate"""
    return 60 + p[0], -15 + p[2], 10 - p[1]


def real(numbers):
    return ",".join(f"{float(n):.6f}".rstrip("0") for n in numbers)


def flag(yes):
    return ".T." if yes else ".F."


def drum(s, height):
    """The edges of a cylinder: the circles below and above, and the seam between them"""
    low, high = s.vertex((RADIUS, 0, 0)), s.vertex((RADIUS, 0, height))
    return s.circle(low, 0), s.circle(high, height), s.edge(low, high)


def plate(s):
    corners = [(-40, -20), (40, -20), (40, 20), (-40, 20)]
    low = [s.vertex((*c, 0)) for c in corners]
    high = [s.vertex((*c, 10)) for c in corners]
    below = [s.edge(low[i], low[(i + 1) % 4]) for i in range(4)]
    above = [s.edge(high[i], high[(i + 1) % 4]) for i in range(4)]
    up = [s.edge(low[i], high[i]) for i in range(4)]
    ring_low, ring_high, seam = drum(s, 10)
    down = s(f"PLANE('',{s.axes(z=(0, 0, -1))})")
    top = s(f"PLANE('',{s.axes((0, 0, 10))})")
    faces = [
        s.face(down, [(e, False) for e in reversed(below)], [(ring_low, True)]),
        s.face(top, [(e, True) for e in above], [(ring_high, False)]),
    ]
    for i, normal in enumerate([(0, -1, 0), (1, 0, 0), (0, 1, 0), (-1, 0, 0)]):
        side = s(f"PLANE('',{s.axes((*corners[i], 0), normal, (0, 0, 1))})")
        ways = [(below[i], True), (up[(i + 1) % 4], True), (above[i], False), (up[i], False)]
        faces.append(s.face(side, ways))
    hole = s(f"CYLINDRICAL_SURFACE('',{s.axes()},{RADIUS:.1f})")
    ways = [(seam, True), (ring_high, True), (seam, False), (ring_low, False)]
    faces.append(s.face(hole, ways, same=False))
    solid = s.solid("Plate", faces)
    return solid, [(solid, BLUE)], [(f, BLUE) for f in faces]


def pin(s):
    low, high, seam = drum(s, HEIGHT)
    side = s(f"CYLINDRICAL_SURFACE('',{s.axes()},{RADIUS:.1f})")
    top = s.face(s(f"PLANE('',{s.axes((0, 0, HEIGHT))})"), [(high, True)])
    faces = [
        s.face(side, [(low, True), (seam, True), (high, False), (seam, False)]),
        s.face(s(f"PLANE('',{s.axes(z=(0, 0, -1))})"), [(low, False)]),
        top,
    ]
    solid = s.solid("Pin", faces)
    each = [(f, GREEN if f == top else RED) for f in faces]
    return solid, [(solid, RED), (top, GREEN)], each


def write(path, flat=False):
    """Flat, it is one part with three solids and a color on every face. The writers of the other
    formats leave out assemblies and the colors of solids."""
    s = Step()
    app = s("APPLICATION_CONTEXT('automotive design')")
    s(f"APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,{app})")
    context = s(f"PRODUCT_CONTEXT('',{app},'mechanical')")
    stage = s(f"PRODUCT_DEFINITION_CONTEXT('part definition',{app},'design')")
    length = s("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))")
    angle = s("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))")
    solid_angle = s("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())")
    near = s(
        f"UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-05),{length},"
        "'distance_accuracy_value','confusion accuracy')"
    )
    space = s(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)"
        f"GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT(({near}))"
        f"GLOBAL_UNIT_ASSIGNED_CONTEXT(({length},{angle},{solid_angle}))"
        "REPRESENTATION_CONTEXT('',''))"
    )

    def product(name, kind, items):
        item = s(f"PRODUCT('{name}','{name}','',({context}))")
        s(f"PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,({item}))")
        version = s(f"PRODUCT_DEFINITION_FORMATION('','',{item})")
        definition = s(f"PRODUCT_DEFINITION('design','',{version},{stage})")
        shape = s(f"PRODUCT_DEFINITION_SHAPE('','',{definition})")
        body = s(f"{kind}('{name}',({','.join(items)}),{space})")
        s(f"SHAPE_DEFINITION_REPRESENTATION({shape},{body})")
        return definition, body

    def finish(styles):
        s(
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION"
            f"('',({','.join(s.paint(*style) for style in styles)}),{space})"
        )
        body = "".join(f"#{i}={line};\n" for i, line in enumerate(s.lines, 1))
        path.write_text(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n"
            "FILE_NAME('bracket','2026-01-01T00:00:00',(''),(''),'','lens3','');\n"
            "FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n"
            f"{body}ENDSEC;\nEND-ISO-10303-21;\n"
        )

    if flat:
        solids, styles = [], []
        for make, s.lying in ((plate, False), (pin, False), (pin, True)):
            solid, _, faces = make(s)
            solids.append(solid)
            styles += faces
        s.lying = False
        product("Bracket", "ADVANCED_BREP_SHAPE_REPRESENTATION", [s.axes(), *solids])
        return finish(styles)

    styles, parts = [], {}
    for name, make in (("Plate", plate), ("Pin", pin)):
        solid, paints, _ = make(s)
        styles += paints
        base = s.axes()
        shape = "ADVANCED_BREP_SHAPE_REPRESENTATION"
        parts[name] = (*product(name, shape, [base, solid]), base)
    places = [
        ("Plate", "Plate", s.axes()),
        ("Pin", "Standing", s.axes()),
        ("Pin", "Lying", s.axes((60, -15, 10), (0, 1, 0))),
    ]
    whole, frame = product("Bracket", "SHAPE_REPRESENTATION", [s.axes()] + [p[2] for p in places])
    for i, (part, name, place) in enumerate(places):
        definition, body, base = parts[part]
        use = s(f"NEXT_ASSEMBLY_USAGE_OCCURRENCE('{i + 1}','{name}','',{whole},{definition},$)")
        shape = s(f"PRODUCT_DEFINITION_SHAPE('','',{use})")
        move = s(f"ITEM_DEFINED_TRANSFORMATION('','',{base},{place})")
        relation = s(
            f"(REPRESENTATION_RELATIONSHIP('','',{body},{frame})"
            f"REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION({move})"
            "SHAPE_REPRESENTATION_RELATIONSHIP())"
        )
        s(f"CONTEXT_DEPENDENT_SHAPE_REPRESENTATION({relation},{shape})")
    finish(styles)


def triangles():
    """The bracket in triangles, by color, for a GLB that owes nothing to the readers of CAD"""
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


def freecad(path):
    """Finishes the document of an assembly as FreeCAD writes it: the parts that the links stand for
    are hidden, and the faces have colors."""
    with zipfile.ZipFile(path) as document:
        files = {name: document.read(name) for name in document.namelist()}
    shown = '<Property name="Visibility" type="App::PropertyBool"><Bool value="%s"/></Property>'
    views = "".join(
        f'<ViewProvider name="{name}"><Properties Count="1">{shown % "false"}</Properties></ViewProvider>'
        for name in ("Product0", "Product1")
    )
    for i, colors in enumerate(([BLUE] * 7, [GREEN, RED, RED])):
        rows = [bytes([255, *(round(c * 255) for c in reversed(color))]) for color in colors]
        files[f"DiffuseColor{i}"] = struct.pack("<I", len(rows)) + b"".join(rows)
        views += (
            f'<ViewProvider name="Body{i}"><Properties Count="2">{shown % "true"}'
            '<Property name="DiffuseColor" type="App::PropertyColorList">'
            f'<ColorList file="DiffuseColor{i}"/></Property></Properties></ViewProvider>'
        )
    files["GuiDocument.xml"] = (
        '<?xml version="1.0" encoding="utf-8"?><Document SchemaVersion="1">'
        f'<ViewProviderData Count="4">{views}</ViewProviderData></Document>'
    ).encode()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as document:
        for name, data in files.items():
            document.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data)


def nx(solid):
    """A part of NX: a directory, and the shapes as Parasolid in one of its entries"""
    name, part = b"/Root/UG_PART/UG_PART", zlib.compress(solid, 9)
    start = 0x19 + 6 + 4 + 4 + len(name) + 16
    head = b"SPLMSSTR\x06" + bytes(8) + (start + len(part)).to_bytes(6, "little") + bytes(2)
    head += b"HEADER" + struct.pack("<II", 1, len(name)) + name
    head += struct.pack("<QQ", start, len(part))
    assert len(head) == start, (len(head), start)
    return head + part + b"FOOTER" + bytes(8)


def solid_edge(solid):
    """A part of Solid Edge: a compound file of Windows, with the shapes as Parasolid"""
    kind = uuid.UUID("23c52e80-4698-11ce-b307-0800363a1e02").bytes_le
    # Streams under 4096 bytes are kept in another way, so there are only longer ones and empty ones.
    solid += bytes(max(0, 4096 - len(solid)))
    size = 512
    count = -(-len(solid) // size)
    end, free, table = 0xFFFFFFFE, 0xFFFFFFFF, 0xFFFFFFFD
    sectors = [table, 2, end, *range(4, 3 + count), end]
    assert len(sectors) <= 128
    sectors += [free] * (128 - len(sectors))

    def entry(name, type, left=free, right=free, child=free, clsid=bytes(16), first=0, length=0):
        text = name.encode("utf-16-le")
        return (
            text.ljust(64, b"\0")
            + struct.pack("<HBBIII", len(text) + 2, type, 1, left, right, child)
            + clsid
            + bytes(20)
            + struct.pack("<IQ", first, length)
        )

    # Siblings are in the order of the length of their names, then of the names.
    directory = [
        entry("Root Entry", 5, child=2, clsid=kind, first=end),
        entry("PSMroots", 2, first=end),
        entry("PARASOLID", 1, left=1, right=3, child=4),
        entry("JSitesList", 2, first=end),
        entry("STREAM0.X_B", 2, first=3, length=len(solid)),
    ]
    empty = bytes(68) + struct.pack("<III", free, free, free) + bytes(48)
    directory += [empty] * (8 - len(directory))
    head = bytes.fromhex("D0CF11E0A1B11AE1") + bytes(16)
    head += struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + bytes(6)
    head += struct.pack("<IIIIIIIII", 0, 1, 1, 0, 4096, end, 0, end, 0)
    head += struct.pack("<109I", 0, *[free] * 108)
    body = struct.pack("<128I", *sectors) + b"".join(directory)
    return head + body + solid.ljust(count * size, b"\0")


write(OUT / "bracket.step")
glb(OUT / "bracket.glb")
if command := os.environ.get("CADMPEG"):
    flat = OUT / "flat.step"
    write(flat, flat=True)
    for kind in ("igs", "3dm", "FCStd", "sldprt", "f3d", "x_b"):
        target = OUT / f"bracket.{kind}"
        source = OUT / "bracket.step" if kind == "FCStd" else flat
        done = subprocess.run([command, "convert", "--force", source, "-o", target], check=False)
        print(kind, done.returncode)
    freecad(OUT / "bracket.FCStd")
    with zipfile.ZipFile(OUT / "bracket.FCStd") as document:
        (OUT / "plate.brep").write_bytes(document.read("Body0.brp"))
    solid = (OUT / "bracket.x_b").read_bytes()
    (OUT / "bracket.x_b").unlink()
    flat.unlink()
    # What is before this is text for people.
    solid = solid[solid.index(b"PS\0") :]
    (OUT / "bracket.prt").write_bytes(nx(solid))
    (OUT / "bracket.par").write_bytes(solid_edge(solid))
