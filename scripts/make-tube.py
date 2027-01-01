"""Makes fixtures/tube.*: one model in every format that miru3d opens, to compare them.

  blender --background --factory-startup --python-exit-code 1 --python scripts/make-tube.py

A tube of 1 x 1 x 2 meters that stands on the floor, with two bones that bend it, a morph target, an
animation of one second and an image.
"""

import math
import shutil
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).parent))
import tube_formats
from tube_shape import shares, tube, wide

OUT = Path(__file__).parent.parent / "fixtures"
# Exporters write the folder into the file. This one says nothing about the computer.
TEMP = Path("/tmp/miru3d-tube")
TEMP.mkdir()
FPS = 24

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = FPS
scene.frame_start, scene.frame_end = 1, 1 + FPS

vertices, faces, uvs = tube()
mesh = bpy.data.meshes.new("Tube")
mesh.from_pydata(vertices, [], faces)
mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", [v for uv in uvs for v in uv])
body = bpy.data.objects.new("Tube", mesh)
scene.collection.objects.link(body)

# The image: red, green, blue and yellow, from the lower left
N = 32
COLORS = [(1, 0, 0, 1), (0, 1, 0, 1), (0, 0, 1, 1), (1, 1, 0, 1)]
image = bpy.data.images.new("tube", N, N)
image.pixels = [
    c for y in range(N) for x in range(N) for c in COLORS[(x >= N // 2) + 2 * (y >= N // 2)]
]
image.filepath_raw = str(TEMP / "tube.png")
image.file_format = "PNG"
image.save()
material = bpy.data.materials.new("Paint")
material.use_nodes = True
nodes, links = material.node_tree.nodes, material.node_tree.links
texture = nodes.new("ShaderNodeTexImage")
texture.image = image
shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
shader.inputs["Roughness"].default_value = 0.6
links.new(texture.outputs["Color"], shader.inputs["Base Color"])
mesh.materials.append(material)

for name, options in {
    "obj": {"operator": bpy.ops.wm.obj_export, "path_mode": "RELATIVE"},
    "stl": {"operator": bpy.ops.wm.stl_export},
    "ply": {"operator": bpy.ops.wm.ply_export, "forward_axis": "NEGATIVE_Z", "up_axis": "Y"},
}.items():
    options.pop("operator")(filepath=str(TEMP / f"tube.{name}"), **options)

# The bones, each for one half, blended in the middle
armature = bpy.data.armatures.new("Bones")
rig = bpy.data.objects.new("Rig", armature)
scene.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
lower = armature.edit_bones.new("Lower")
lower.head, lower.tail = (0, 0, 0), (0, 0, 1)
upper = armature.edit_bones.new("Upper")
upper.head, upper.tail = (0, 0, 1), (0, 0, 2)
upper.parent = lower
bpy.ops.object.mode_set(mode="OBJECT")
groups = [body.vertex_groups.new(name=n) for n in ("Lower", "Upper")]
for i, share in enumerate(shares(vertices)):
    for group, weight in zip(groups, (1 - share, share)):
        if weight:
            group.add([i], weight, "REPLACE")
body.parent = rig
body.modifiers.new("Bones", "ARMATURE").object = rig

# The morph target makes the top wider.
body.shape_key_add(name="Basis")
wider = body.shape_key_add(name="Wide")
for i, place in enumerate(wide(vertices)):
    wider.data[i].co = place

# One second: the upper half bends by 90 degrees, and the top gets wide.
bend = rig.pose.bones["Upper"]
bend.rotation_mode = "XYZ"
for frame, angle, weight in ((1, 0, 0), (1 + FPS, 90, 1)):
    bend.rotation_euler = (math.radians(angle), 0, 0)
    bend.keyframe_insert("rotation_euler", frame=frame)
    wider.value = weight
    wider.keyframe_insert("value", frame=frame)
scene.frame_set(1)

bpy.ops.export_scene.gltf(
    filepath=str(TEMP / "tube.glb"),
    export_format="GLB",
    export_animation_mode="SCENE",
    export_anim_scene_split_object=False,
)
fbx = {"add_leaf_bones": False, "bake_anim_use_all_actions": False, "bake_anim_use_nla_strips": False}
bpy.ops.export_scene.fbx(filepath=str(TEMP / "tube.fbx"), path_mode="RELATIVE", **fbx)
bpy.ops.export_scene.fbx(
    filepath=str(TEMP / "tube-packed.fbx"), path_mode="COPY", embed_textures=True, **fbx
)
for name in ("usda", "usdc", "usdz"):
    bpy.ops.wm.usd_export(
        filepath=str(TEMP / f"tube.{name}"),
        export_animation=True,
        export_textures_mode="NEW" if name == "usdz" else "KEEP",
        convert_world_material=False,
    )

bpy.ops.wm.alembic_export(
    filepath=str(TEMP / "tube.abc"), start=1, end=1 + FPS, as_background_job=False
)

# What Blender does not write. The bone and the morph target are read at every frame.
frames = []
for frame in range(1, 2 + FPS):
    scene.frame_set(frame)
    # Joints that stand like the world, so the file is easy to read
    turn = rig.pose.bones["Upper"].matrix @ armature.bones["Upper"].matrix_local.inverted()
    turn.translation = (0, 0, 1)
    frames.append(((frame - 1) / FPS, [c for row in turn for c in row], wider.value))
scene.frame_set(1)
tube_formats.dae(TEMP / "tube.dae", vertices, wide(vertices), faces, uvs, shares(vertices), frames)
png = (TEMP / "tube.png").read_bytes()
tube_formats.three_mf(TEMP / "tube.3mf", vertices, faces, uvs, png)
tube_formats.colors_3mf(TEMP / "tube-colors.3mf")

# Without its script, which would run on opening if that were allowed, this is the same scene.
image.pack()
script = bpy.data.texts.new("starts.py")
script.use_module = True
script.write("""import bpy
bpy.ops.mesh.primitive_cube_add(size=100)
""")
# Saving as usual would add the windows, and with them the folder of the user.
bpy.data.libraries.write(str(TEMP / "tube.blend"), {scene, script}, compress=True)

# BVH has only bones, and Y up. So this rig lies on its back.
armature = bpy.data.armatures.new("Moves")
rig = bpy.data.objects.new("Moves", armature)
scene.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
lower = armature.edit_bones.new("Lower")
lower.head, lower.tail = (0, 0, 0), (0, 1, 0)
upper = armature.edit_bones.new("Upper")
upper.head, upper.tail = (0, 1, 0), (0, 2, 0)
upper.parent, upper.use_connect = lower, True
bpy.ops.object.mode_set(mode="OBJECT")
bend = rig.pose.bones["Upper"]
bend.rotation_mode = "XYZ"
for frame, angle in ((1, 0), (1 + FPS, 90)):
    bend.rotation_euler = (math.radians(angle), 0, 0)
    bend.keyframe_insert("rotation_euler", frame=frame)
bpy.ops.export_anim.bvh(filepath=str(TEMP / "tube.bvh"), frame_start=1, frame_end=1 + FPS)

for file in sorted(TEMP.glob("tube*.*")):
    shutil.copyfile(file, OUT / file.name)
    print(file.name, file.stat().st_size)
shutil.rmtree(TEMP)
