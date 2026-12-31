"""Writes the tube of make-tube.py as DAE and 3MF, which Blender does not write any more."""

import zipfile


def numbers(values):
    return " ".join(f"{v:.6g}" for v in values)


def source(id, values, stride, params="X Y Z", kind="float"):
    """A list of numbers or names, as COLLADA wants it"""
    count = len(values) // stride
    array = "Name_array" if kind == "Name" else "float_array"
    body = " ".join(values) if kind == "Name" else numbers(values)
    names = "".join(f'<param name="{p}" type="{kind}"/>' for p in params.split())
    return (
        f'<source id="{id}"><{array} id="{id}-array" count="{len(values)}">{body}</{array}>'
        f'<technique_common><accessor source="#{id}-array" count="{count}" stride="{stride}">'
        f"{names}</accessor></technique_common></source>\n"
    )


def dae(path, vertices, wide, faces, uvs, shares, frames):
    """`shares` is how much of every vertex follows the upper bone. `frames` has the time, the
    matrix of the upper bone in the lower one, and the weight of the morph target."""

    def geometry(name, places):
        corners = [i for f in faces for i in f]
        pairs = [n for k, i in enumerate(corners) for n in (i, k)]
        return (
            f'<geometry id="{name}" name="{name}"><mesh>\n'
            + source(f"{name}-positions", [c for v in places for c in v], 3)
            + source(f"{name}-uvs", [c for uv in uvs for c in uv], 2, "S T")
            + f'<vertices id="{name}-vertices">'
            f'<input semantic="POSITION" source="#{name}-positions"/></vertices>\n'
            f'<polylist material="Paint" count="{len(faces)}">'
            f'<input semantic="VERTEX" source="#{name}-vertices" offset="0"/>'
            f'<input semantic="TEXCOORD" source="#{name}-uvs" offset="1" set="0"/>'
            f"<vcount>{numbers(len(f) for f in faces)}</vcount><p>{numbers(pairs)}</p>"
            "</polylist></mesh></geometry>\n"
        )

    def animation(id, target, values, stride, param, kind):
        times = [f[0] for f in frames]
        accessor = source(f"{id}-output", values, stride, param).replace(
            'type="float"', f'type="{kind}"'
        )
        return (
            f'<animation id="{id}">\n'
            + source(f"{id}-input", times, 1, "TIME")
            + accessor
            + source(f"{id}-interpolation", ["LINEAR"] * len(times), 1, "INTERPOLATION", "Name")
            + f'<sampler id="{id}-sampler">'
            + "".join(
                f'<input semantic="{s.upper()}" source="#{id}-{s}"/>'
                for s in ("input", "output", "interpolation")
            )
            + f'</sampler><channel source="#{id}-sampler" target="{target}"/></animation>\n'
        )

    identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    down = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -1, 0, 0, 0, 1]
    pairs = [n for i in range(len(vertices)) for n in (0, 2 * i, 1, 2 * i + 1)]
    path.write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1">\n'
        '<asset><unit name="meter" meter="1"/><up_axis>Z_UP</up_axis></asset>\n'
        '<library_images><image id="tube-png"><init_from>tube.png</init_from></image>'
        "</library_images>\n"
        '<library_effects><effect id="Paint-effect"><profile_COMMON>\n'
        '<newparam sid="surface"><surface type="2D"><init_from>tube-png</init_from></surface>'
        "</newparam>\n"
        '<newparam sid="sampler"><sampler2D><source>surface</source></sampler2D></newparam>\n'
        '<technique sid="common"><lambert><diffuse><texture texture="sampler" texcoord="UVMap"/>'
        "</diffuse></lambert></technique></profile_COMMON></effect></library_effects>\n"
        '<library_materials><material id="Paint" name="Paint">'
        '<instance_effect url="#Paint-effect"/></material></library_materials>\n'
        "<library_geometries>\n"
        + geometry("Tube", vertices)
        + geometry("Wide", wide)
        + "</library_geometries>\n<library_controllers>\n"
        '<controller id="Tube-morph"><morph source="#Tube" method="NORMALIZED">\n'
        + source("Tube-targets", ["Wide"], 1, "IDREF", "Name")
        .replace("Name_array", "IDREF_array")
        .replace('type="Name"', 'type="IDREF"')
        + source("Tube-weights", [0], 1, "MORPH_WEIGHT")
        + '<targets><input semantic="MORPH_TARGET" source="#Tube-targets"/>'
        '<input semantic="MORPH_WEIGHT" source="#Tube-weights"/></targets></morph></controller>\n'
        '<controller id="Tube-skin"><skin source="#Tube-morph">\n'
        f"<bind_shape_matrix>{numbers(identity)}</bind_shape_matrix>\n"
        + source("Tube-joints", ["Lower", "Upper"], 1, "JOINT", "Name")
        + source("Tube-binds", identity + down, 16, "TRANSFORM").replace(
            'type="float"', 'type="float4x4"'
        )
        + source("Tube-shares", [w for s in shares for w in (1 - s, s)], 1, "WEIGHT")
        + '<joints><input semantic="JOINT" source="#Tube-joints"/>'
        '<input semantic="INV_BIND_MATRIX" source="#Tube-binds"/></joints>\n'
        f'<vertex_weights count="{len(vertices)}">'
        '<input semantic="JOINT" source="#Tube-joints" offset="0"/>'
        '<input semantic="WEIGHT" source="#Tube-shares" offset="1"/>'
        f"<vcount>{numbers([2] * len(vertices))}</vcount><v>{numbers(pairs)}</v>"
        "</vertex_weights></skin></controller>\n</library_controllers>\n"
        "<library_animations>\n"
        + animation(
            "bend", "Upper/transform", [n for f in frames for n in f[1]], 16, "TRANSFORM", "float4x4"
        )
        + animation(
            "widen", "Tube-morph/Tube-weights(0)", [f[2] for f in frames], 1, "WEIGHT", "float"
        )
        + "</library_animations>\n"
        '<library_visual_scenes><visual_scene id="Scene">\n'
        '<node id="Lower" name="Lower" sid="Lower" type="JOINT">'
        f'<matrix sid="transform">{numbers(identity)}</matrix>\n'
        '<node id="Upper" name="Upper" sid="Upper" type="JOINT">'
        f'<matrix sid="transform">{numbers(frames[0][1])}</matrix></node></node>\n'
        '<node id="Body" name="Tube"><instance_controller url="#Tube-skin">'
        "<skeleton>#Lower</skeleton><bind_material><technique_common>"
        '<instance_material symbol="Paint" target="#Paint">'
        '<bind_vertex_input semantic="UVMap" input_semantic="TEXCOORD" input_set="0"/>'
        "</instance_material></technique_common></bind_material></instance_controller></node>\n"
        "</visual_scene></library_visual_scenes>\n"
        '<scene><instance_visual_scene url="#Scene"/></scene>\n</COLLADA>\n'
    )


def pack(path, parts):
    """A zip that is the same every time"""
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts.items():
            z.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED)


TYPES = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    '<Default Extension="rels" '
    'ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
    '<Default Extension="model" '
    'ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>'
    '<Default Extension="png" ContentType="image/png"/></Types>\n'
)


def relations(kind, target):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/{kind}" '
        f'Target="{target}"/></Relationships>\n'
    )


def model(resources, build):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<model unit="millimeter" xml:lang="en-US" '
        'xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
        'xmlns:m="http://schemas.microsoft.com/3dmanufacturing/material/2015/02">\n'
        f"<resources>\n{resources}</resources>\n<build>{build}</build>\n</model>\n"
    )


def shape(vertices, triangles):
    return (
        "<mesh><vertices>"
        + "".join('<vertex x="{:.6g}" y="{:.6g}" z="{:.6g}"/>'.format(*v) for v in vertices)
        + "</vertices>\n<triangles>"
        + "".join(
            '<triangle v1="{}" v2="{}" v3="{}"{}/>'.format(*corners, more)
            for corners, more in triangles
        )
        + "</triangles></mesh>"
    )


def three_mf(path, vertices, faces, uvs, image):
    """The tube lies half as large in the file. The assembly and the build put it right."""
    triangles, at = [], 0
    for face in faces:
        for k in range(1, len(face) - 1):
            coords = 'pid="2" p1="{}" p2="{}" p3="{}"'.format(at, at + k, at + k + 1)
            triangles.append(((face[0], face[k], face[k + 1]), " " + coords))
        at += len(face)
    small = [[c * 500 for c in v] for v in vertices]
    resources = (
        '<m:texture2d id="1" path="/3D/Textures/tube.png" contenttype="image/png"/>\n'
        '<m:texture2dgroup id="2" texid="1">'
        + "".join('<m:tex2coord u="{:.6g}" v="{:.6g}"/>'.format(*uv) for uv in uvs)
        + '</m:texture2dgroup>\n<object id="3" name="Tube" type="model">'
        + shape(small, triangles)
        + '</object>\n<object id="4" type="model"><components>'
        '<component objectid="3" transform="2 0 0 0 2 0 0 0 2 -30 0 0"/></components></object>\n'
    )
    main = model(resources, '<item objectid="4" transform="1 0 0 0 1 0 0 0 1 30 0 0"/>')
    pack(
        path,
        {
            "[Content_Types].xml": TYPES,
            "_rels/.rels": relations("2013/01/3dmodel", "/3D/3dmodel.model"),
            "3D/3dmodel.model": main,
            "3D/_rels/3dmodel.model.rels": relations("2013/01/3dtexture", "/3D/Textures/tube.png"),
            "3D/Textures/tube.png": image,
        },
    )


def colors_3mf(path):
    """Two cubes of 10 mm: one shared shape in red and see-through blue, and one with a color at
    every corner"""
    corners = [(x, y, z) for z in (0, 10) for y in (0, 10) for x in (0, 10)]
    sides = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    split = [t for a, b, c, d in sides for t in ((a, b, c), (a, c, d))]
    plain = shape(corners, [(t, ' pid="1" p1="1"' if i < 4 else "") for i, t in enumerate(split)])
    bright = shape(corners, [(t, ' pid="2" p1="{}" p2="{}" p3="{}"'.format(*t)) for t in split])
    colors = ["#000000", "#FF0000", "#00FF00", "#FFFF00", "#0000FF", "#FF00FF", "#00FFFF", "#FFFFFF"]
    resources = (
        '<basematerials id="1"><base name="Red" displaycolor="#FF0000"/>'
        '<base name="Glass" displaycolor="#0000FF80"/></basematerials>\n'
        '<m:colorgroup id="2">'
        + "".join(f'<m:color color="{c}"/>' for c in colors)
        + f'</m:colorgroup>\n<object id="3" pid="1" pindex="0" type="model">{plain}</object>\n'
        f'<object id="4" type="model">{bright}</object>\n'
        '<object id="5" type="model"><components><component objectid="3"/>'
        '<component objectid="4" transform="1 0 0 0 1 0 0 0 1 15 0 0"/></components></object>\n'
    )
    build = '<item objectid="5"/><item objectid="3" transform="0 1 0 -1 0 0 0 0 1 10 15 0"/>'
    pack(
        path,
        {
            "[Content_Types].xml": TYPES,
            "_rels/.rels": relations("2013/01/3dmodel", "/3D/3dmodel.model"),
            "3D/3dmodel.model": model(resources, build),
        },
    )
