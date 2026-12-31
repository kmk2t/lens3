# Runs in Blender, in the background, and writes the scene of a file as a GLB. Its last two arguments
# are the paths of both. Scripts in the file are not run.
import os
import sys
import threading
import time

import bpy

app = os.getppid()


def watch():
    """Ends Blender when the app is gone without having stopped it."""
    while os.getppid() == app:
        time.sleep(1)
    os._exit(1)


threading.Thread(target=watch, daemon=True).start()
source, target = sys.argv[-2:]
bpy.ops.wm.open_mainfile(filepath=source, load_ui=False, use_scripts=False)
scene = bpy.context.scene
shown = [o for o in bpy.context.view_layer.objects if o.visible_get()]


# How many faces geometry nodes may place in all. Each of them becomes a face of its own.
FACES = 10_000_000


def realize():
    """Makes what geometry nodes place a part of the objects. The exporter leaves it out."""
    placed = {}
    for i in bpy.context.evaluated_depsgraph_get().object_instances:
        if i.is_instance and i.parent and i.object.type == "MESH":
            o = i.parent.original
            placed[o] = placed.get(o, 0) + len(i.object.data.polygons)
    placed = {o: n for o, n in placed.items() if any(m.type == "NODES" for m in o.modifiers)}
    if not placed or sum(placed.values()) > FACES:
        return
    tree = bpy.data.node_groups.new("Realize", "GeometryNodeTree")
    for way in ("INPUT", "OUTPUT"):
        tree.interface.new_socket("Geometry", in_out=way, socket_type="NodeSocketGeometry")
    kinds = ("NodeGroupInput", "GeometryNodeRealizeInstances", "NodeGroupOutput")
    first, middle, last = map(tree.nodes.new, kinds)
    tree.links.new(first.outputs[0], middle.inputs[0])
    tree.links.new(middle.outputs[0], last.inputs[0])
    for o in placed:
        o.modifiers.new("Realize", "NODES").node_group = tree
    # Where that is on a curve, it is still a thing of its own, which the exporter does not see.
    graph = bpy.context.evaluated_depsgraph_get()
    on_curves = [
        (i.parent.original, bpy.data.meshes.new_from_object(i.object, depsgraph=graph))
        for i in graph.object_instances
        if i.is_instance and i.object.type == "MESH" and i.parent.original in placed
    ]
    for o, mesh in on_curves:
        own = bpy.data.objects.new(o.name, mesh)
        own.parent = o
        bpy.context.scene.collection.objects.link(own)


try:
    realize()
except (AttributeError, RuntimeError, TypeError) as e:
    print(f"what geometry nodes place is left out: {e}")


def finish(o):
    """Puts what the modifiers make of a mesh in its place. The exporter could do this too, but then
    leaves out morph targets, which only meshes with them have to do without."""
    others = [m for m in o.modifiers if m.type != "ARMATURE"]
    if o.type != "MESH" or not others or o.data.shape_keys:
        return
    bones = [(m, m.show_viewport) for m in o.modifiers if m.type == "ARMATURE"]
    for m, _ in bones:
        m.show_viewport = False
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(
        o.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph
    )
    o.data = mesh
    for m in others:
        o.modifiers.remove(m)
    for m, on in bones:
        m.show_viewport = on


for o in shown:
    try:
        finish(o)
    except (AttributeError, RuntimeError) as e:
        # Parts of another file cannot be changed.
        print(f"{o.name} keeps its modifiers: {e}")


def moves(owner):
    data = getattr(owner, "animation_data", None)
    return bool(data and (data.action or data.nla_tracks or data.drivers))


owners = [scene, *shown]
owners += [o.data.shape_keys for o in shown if o.type == "MESH" and o.data.shape_keys]


def for_objects(action):
    slots = getattr(action, "slots", None)
    if slots is None:
        return action.id_root == "OBJECT"
    return any(s.target_id_type in ("OBJECT", "UNSPECIFIED") for s in slots)


# A character has an action for everything it can do. Everything else is a scene that plays at once.
rigs = [o for o in shown if o.type == "ARMATURE" and o.animation_data]
others = [o.animation_data.action for o in bpy.data.objects if o.animation_data and o not in rigs]
does = [a for a in bpy.data.actions if for_objects(a) and a not in others]
character = len(rigs) == 1 and len(does) > 1
options = {
    "export_format": "GLB",
    "use_visible": True,
    "use_active_scene": True,
    "export_yup": True,
    "export_animations": any(map(moves, owners)),
    "export_animation_mode": "ACTIONS" if character else "SCENE",
    "export_anim_scene_split_object": False,
}
# Older versions of Blender do not know all of them.
known = bpy.ops.export_scene.gltf.get_rna_type().properties.keys()
options = {name: value for name, value in options.items() if name in known}
bpy.ops.export_scene.gltf(filepath=target, **options)


def is_elsewhere(path):
    here = os.path.join(os.path.realpath(os.path.dirname(source)), "")
    # An image can stand for many files, as in `skin.<UDIM>.png`.
    there = os.path.exists(path) or "<" in os.path.basename(path)
    return there and not os.path.realpath(path).startswith(here)


def elsewhere():
    """The files from outside of the folder that the scene is in. What they hold is in the GLB."""
    for library in bpy.data.libraries:
        yield bpy.path.abspath(library.filepath)
    images = [i for i in bpy.data.images if i.source not in ("GENERATED", "VIEWER")]
    for image, users in bpy.data.user_map(subset=images).items():
        # Not the ones that light the scene or lie behind it
        seen = any(isinstance(u, (bpy.types.Material, bpy.types.NodeTree)) for u in users)
        if seen and not image.packed_file:
            yield bpy.path.abspath(image.filepath, library=image.library)


names = sorted({os.path.basename(path) for path in elsewhere() if is_elsewhere(path)})
if len(names) > 1000:
    names[1000:] = ["…"]
with open(target + ".elsewhere", "w", encoding="utf-8", errors="replace") as out:
    out.writelines(name.replace("\n", " ") + "\n" for name in names)
