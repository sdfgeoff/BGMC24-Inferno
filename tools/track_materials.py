"""Translate the supported Blender track surface graph into shader parameters."""

import json
from pathlib import Path
from typing import NamedTuple

import bpy


class Texture(NamedTuple):
    index: int = -1
    uv: str | None = None
    srgb: bool = False


def source(socket, kind, output):
    link = socket.links[0]
    if link.from_node.type != kind or link.from_socket.name != output:
        raise ValueError(
            f"{socket.name} requires {kind}.{output}, got {link.from_node.name}.{link.from_socket.name}"
        )
    return link.from_node


class MaterialLibrary:
    def __init__(self):
        self.images = {}
        self.paths = []
        self.records = []
        self.cache = {}

    def texture(self, socket, mesh):
        if not socket.is_linked:
            return Texture()
        node = source(socket, "TEX_IMAGE", "Color")
        image = node.image
        if (
            not image
            or image.source != "FILE"
            or node.projection != "FLAT"
            or node.extension != "REPEAT"
            or node.interpolation != "Linear"
        ):
            raise ValueError(
                f"{node.name} needs a flat, repeating, linearly filtered file image"
            )
        color = image.colorspace_settings.name
        if color not in ("sRGB", "Non-Color", "Linear Rec.709"):
            raise ValueError(f"unsupported image color space {color}")
        vector = node.inputs["Vector"]
        layer = source(vector, "UVMAP", "UV").uv_map if vector.is_linked else ""
        if not layer:
            layer = next((uv.name for uv in mesh.uv_layers if uv.active_render), None)
        if layer not in (uv.name for uv in mesh.uv_layers) and len(mesh.uv_layers) == 1:
            print(
                f"WARNING: {mesh.name}: using sole UV set {mesh.uv_layers[0].name!r} for {layer!r}"
            )
            layer = mesh.uv_layers[0].name
        if not layer or layer not in mesh.uv_layers:
            raise ValueError(f"{node.name} needs UV layer {layer!r} on {mesh.name}")
        if image not in self.images:
            index = len(self.paths)
            if image.packed_file:
                path = Path.cwd() / f"packed-image-{index}"
                path.write_bytes(image.packed_file.data)
            else:
                path = Path(
                    bpy.path.abspath(image.filepath, library=image.library)
                ).resolve()
            if not path.is_file():
                raise ValueError(f"missing image {path}")
            self.images[image] = index
            self.paths.append(str(path))
        return Texture(self.images[image], layer, color == "sRGB")

    def resolve(self, material, mesh):
        key = (material, tuple((uv.name, uv.active_render) for uv in mesh.uv_layers))
        if key not in self.cache:
            try:
                record, layers = self.describe(material, mesh)
            except ValueError as error:
                raise ValueError(
                    f"{material.name if material else '<empty>'} on {mesh.name}: {error}"
                ) from error
            if record not in self.records:
                self.records.append(record)
            self.cache[key] = self.records.index(record), layers
        return self.cache[key]

    def describe(self, material, mesh):
        if not material or not material.node_tree:
            rgb = list(material.diffuse_color[:3]) if material else [0.8] * 3
            return ([-1] * 3, rgb + [0.5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), []
        output = material.node_tree.get_output_node("ALL")
        if not output or not output.inputs["Surface"].is_linked:
            raise ValueError("missing connected Material Output surface")
        for socket in output.inputs:
            if socket.is_linked and socket.name != "Surface":
                raise ValueError(f"unsupported Material Output input {socket.name}")
        shader = source(output.inputs["Surface"], "BSDF_PRINCIPLED", "BSDF")
        for socket in shader.inputs:
            if socket.is_linked and socket.name not in (
                "Base Color",
                "Emission Color",
                "Normal",
            ):
                raise ValueError(f"unsupported linked Principled input {socket.name}")
        inputs = shader.inputs
        base, emission = inputs["Base Color"], inputs["Emission Color"]
        diffuse = self.texture(base, mesh)
        glow = self.texture(emission, mesh)
        relief = Texture()
        strength = 0
        if inputs["Normal"].is_linked:
            normal = source(inputs["Normal"], "NORMAL_MAP", "Normal")
            if (
                normal.space != "TANGENT"
                or normal.inputs["Strength"].is_linked
                or not normal.inputs["Color"].is_linked
            ):
                raise ValueError(
                    "expected tangent-space Normal Map with an image and constant strength"
                )
            relief = self.texture(normal.inputs["Color"], mesh)
            if normal.uv_map and normal.uv_map != relief.uv:
                raise ValueError("normal image UV and tangent UV must agree")
            strength = normal.inputs["Strength"].default_value
        layers = list(dict.fromkeys(u for u in (relief.uv, diffuse.uv, glow.uv) if u))
        if len(layers) > 2:
            raise ValueError("surface uses more than two UV sets")
        params = [
            *([1] * 3 if diffuse.index >= 0 else base.default_value[:3]),
            inputs["Roughness"].default_value,
            *([1] * 3 if glow.index >= 0 else emission.default_value[:3]),
            inputs["Emission Strength"].default_value,
            inputs["Metallic"].default_value,
            strength,
            float(diffuse.srgb),
            float(glow.srgb),
            layers.index(diffuse.uv) if diffuse.uv else 0,
            layers.index(glow.uv) if glow.uv else 0,
            float(relief.srgb),
            0,
        ]
        return ([diffuse.index, glow.index, relief.index], params), layers

    def save(self):
        Path("track-materials.json").write_text(json.dumps([self.paths, self.records]))
