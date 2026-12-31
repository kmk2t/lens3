# Runs in Blender and makes `scene/a.blend` in the folder that is its last argument: three boxes with
# images from its own folder, from outside of it, and from the file itself, under a sky from outside.
import os
import sys

import bpy

folder = sys.argv[-1]
bpy.ops.wm.read_factory_settings(use_empty=True)


def image(path):
    return bpy.data.images.load(os.path.join(folder, path))


for path in ("scene/tex/own.png", "private.png", "packed.png"):
    bpy.ops.mesh.primitive_cube_add()
    material = bpy.data.materials.new(path)
    material.use_nodes = True
    nodes = material.node_tree.nodes
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image(path)
    if path == "packed.png":
        texture.image.pack()
    surface = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    material.node_tree.links.new(texture.outputs["Color"], surface.inputs["Base Color"])
    bpy.context.object.data.materials.append(material)
world = bpy.data.worlds.new("Sky")
bpy.context.scene.world = world
world.use_nodes = True
world.node_tree.nodes.new("ShaderNodeTexEnvironment").image = image("sky.png")
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "scene/a.blend"))
