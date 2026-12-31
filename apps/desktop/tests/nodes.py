# Runs in Blender, and writes a file with a mesh and a curve on which geometry nodes place boxes.
import sys

import bpy

bpy.ops.wm.read_factory_settings(use_empty=True)
tree = bpy.data.node_groups.new("Boxes", "GeometryNodeTree")
for way in ("INPUT", "OUTPUT"):
    tree.interface.new_socket("Geometry", in_out=way, socket_type="NodeSocketGeometry")
kinds = ("MeshLine", "InstanceOnPoints", "MeshCube")
line, place, box = (tree.nodes.new(f"GeometryNode{k}") for k in kinds)
last = tree.nodes.new("NodeGroupOutput")
line.inputs["Count"].default_value = 4
tree.links.new(line.outputs["Mesh"], place.inputs["Points"])
tree.links.new(box.outputs["Mesh"], place.inputs["Instance"])
tree.links.new(place.outputs["Instances"], last.inputs[0])
for data in (bpy.data.meshes.new("Mesh"), bpy.data.curves.new("Curve", "CURVE")):
    o = bpy.data.objects.new(data.name, data)
    bpy.context.scene.collection.objects.link(o)
    o.modifiers.new("Boxes", "NODES").node_group = tree
bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
