"""Run with blender -b --factory-startup --python-exit-code 1 -P tests/track_materials.py."""

import sys
import tempfile
from pathlib import Path

import bpy

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / "tools"))
from track_materials import MaterialLibrary

mesh = bpy.data.meshes.new("Sample")
mesh.uv_layers.new(name="SurfaceUV")
mesh.uv_layers.new(name="DecalUV")
material = bpy.data.materials.new("Arbitrary new finish")
material.use_nodes = True
tree = material.node_tree
shader = tree.nodes.get("Principled BSDF")
normal = tree.nodes.new("ShaderNodeNormalMap")
normal.inputs["Strength"].default_value = 0.25
tree.links.new(normal.outputs[0], shader.inputs["Normal"])
shader.inputs["Emission Strength"].default_value = 3
shader.inputs["Metallic"].default_value = 0.75
uv = tree.nodes.new("ShaderNodeUVMap")
uv.uv_map = "DecalUV"
library = MaterialLibrary()
with tempfile.TemporaryDirectory(dir=root / ".work") as directory:
    for i, socket in enumerate(
        (
            shader.inputs["Base Color"],
            shader.inputs["Emission Color"],
            normal.inputs["Color"],
        )
    ):
        path = Path(directory) / f"new-texture-{i}.png"
        image = bpy.data.images.new(path.stem, 4, 4)
        image.filepath_raw = str(path)
        image.save()
        image = bpy.data.images.load(str(path))
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        if i == 1:
            tree.links.new(uv.outputs[0], node.inputs["Vector"])
        if i == 2:
            image.colorspace_settings.name = "Non-Color"
        tree.links.new(node.outputs["Color"], socket)
    index, layers = library.resolve(material, mesh)
    images, params = library.records[index]
    assert len(set(images)) == len(library.paths) == 3
    assert layers == ["SurfaceUV", "DecalUV"]
    assert params[7:15] == [3, 0.75, 0.25, 1, 1, 0, 1, 0]
    tree.links.new(node.outputs["Color"], shader.inputs["Roughness"])
    try:
        MaterialLibrary().resolve(material, mesh)
    except ValueError as error:
        assert "Arbitrary new finish" in str(error) and "Roughness" in str(error)
    else:
        raise AssertionError("unsupported linked roughness accepted")
print("Three-image material export passed")
