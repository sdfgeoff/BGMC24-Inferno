"""Export authored tunnel tiles in their stable course order (Blender 2.79b)."""

import re
import struct
from pathlib import Path

import bpy
from mathutils import Vector


def material_id(material):
    name = material.name if material else ""
    for label, index in (
        ("Lights", 1),
        ("Caution", 2),
        ("Fire", 3),
        ("Coolant", 4),
        ("Iron", 5),
        ("Marker", 6),
        ("Ember", 7),
    ):
        if label in name:
            return index
    return 0


def vertices(root, part):
    transform = root.matrix_world.inverted() * part.matrix_world
    basis = transform.to_3x3()
    mesh = part.to_mesh(bpy.context.scene, True, "PREVIEW")
    try:
        if any(len(p.vertices) > 4 for p in mesh.polygons):
            raise ValueError("Triangulate n-gons before exporting " + part.name)
        # Blender rotates some quad corners when tessellating. Match its
        # ordering to retain the same diagonal for rendering and collisions.
        mesh.calc_tessface()
        uv = mesh.tessface_uv_textures.active
        noise_uv = mesh.tessface_uv_textures.get("Noise")
        if uv:
            mesh.calc_tangents()
        for face in mesh.tessfaces:
            material = mesh.materials[face.material_index] if mesh.materials else None
            surface = material_id(material) + (
                8 if "GROUND" in part.game.properties else 0
            )
            normal = (basis.inverted().transposed() * face.normal).normalized()
            corners = (0, 1, 2) if len(face.vertices) == 3 else (0, 1, 2, 0, 2, 3)
            for corner in corners:
                poly = mesh.polygons[face.index]
                index = poly.loop_indices[
                    list(poly.vertices).index(face.vertices[corner])
                ]
                loop = mesh.loops[index]
                position = transform * mesh.vertices[loop.vertex_index].co
                tex = uv.data[face.index].uv[corner] if uv else (position.x, position.y)
                noise = noise_uv.data[face.index].uv[corner] if noise_uv else tex
                tangent = basis * (loop.tangent if uv else Vector((1, 0, 0)))
                sign = loop.bitangent_sign if uv else 1.0
                yield struct.pack(
                    "<15f", *position, *normal, *tex, surface, *noise, *tangent, sign
                )
    finally:
        bpy.data.meshes.remove(mesh)


def write_tile(tile, out):
    exit_marker = next(child for child in tile.children if child.get("interface"))
    transform = tile.matrix_world.inverted() * exit_marker.matrix_world
    for name in (tile.get("interface"), exit_marker.get("interface")):
        if not isinstance(name, str) or not re.fullmatch("[a-z][a-z0-9_]{0,62}", name):
            raise ValueError(tile.name + " needs a descriptive interface name")
        encoded = name.encode("ascii")
        out.write(bytes([len(encoded)]) + encoded)
    out.write(bytes([bool(tile.get("guided_deck"))]))
    out.write(struct.pack("<16f", *(v for col in transform.col for v in col)))
    parts = [tile] + [
        child
        for child in tile.children
        if child.type == "MESH" and not child.hide_render
    ]
    data = [vertex for part in parts for vertex in vertices(tile, part)]
    out.write(struct.pack("<I", len(data)))
    out.writelines(data)


# The order is part of the seeded course format. New tiles can be appended
# in Blender without modifying the exporter or the runtime.
tiles = sorted(
    (obj for obj in bpy.context.scene.objects if "tile_index" in obj),
    key=lambda obj: obj["tile_index"],
)
if len(tiles) < 2 or [obj["tile_index"] for obj in tiles] != list(range(len(tiles))):
    raise ValueError("Assign unique, consecutive tile_index values starting at zero")
entries = {obj.get("interface") for obj in tiles[1:]}
for obj in tiles:
    exits = [child.get("interface") for child in obj.children if child.get("interface")]
    if len(exits) != 1 or exits[0] not in entries:
        raise ValueError(obj.name + " needs one exit connecting to a selectable tile")
with Path("assets/track.bin").open("wb") as out:
    out.write(struct.pack("<I", len(tiles)))
    for tile in tiles:
        write_tile(tile, out)
