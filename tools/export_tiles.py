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
            if material and "Industrial" in material.name:
                surface += 16
            normal_matrix = basis.inverted().transposed()
            corners = (0, 1, 2) if len(face.vertices) == 3 else (0, 1, 2, 0, 2, 3)
            for corner in corners:
                poly = mesh.polygons[face.index]
                index = poly.loop_indices[
                    list(poly.vertices).index(face.vertices[corner])
                ]
                loop = mesh.loops[index]
                normal = (
                    normal_matrix
                    * (loop.normal if face.use_smooth and uv else face.normal)
                ).normalized()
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


def write_name(name, out):
    if not isinstance(name, str) or not re.fullmatch("[a-z][a-z0-9_]{0,62}", name):
        raise ValueError("Invalid interface name: " + str(name))
    encoded = name.encode("ascii")
    out.write(bytes([len(encoded)]) + encoded)


def write_tile(tile, out):
    portals = sorted(
        (child for child in tile.children if child.get("interface")),
        key=lambda child: child["exit_slot"],
    )
    if [p["exit_slot"] for p in portals] != list(range(len(portals))):
        raise ValueError(
            tile.name + " needs consecutive exit_slot values starting at zero"
        )
    write_name(tile.get("interface"), out)
    out.write(bytes([bool(tile.get("guided_deck")), len(portals)]))
    for portal in portals:
        write_name(portal["interface"], out)
        transform = tile.matrix_world.inverted() * portal.matrix_world
        out.write(struct.pack("<16f", *(v for col in transform.col for v in col)))
        if portal.type != "MESH" or len(portal.data.polygons) != 1:
            raise ValueError(portal.name + " needs a single convex XZ face")
        points = [portal.data.vertices[i].co for i in portal.data.polygons[0].vertices]
        if any(abs(p.y) > 0.00001 for p in points):
            raise ValueError(portal.name + " must lie in the local XZ plane")
        turns = [
            (b.x - a.x) * (c.z - b.z) - (b.z - a.z) * (c.x - b.x)
            for a, b, c in zip(points, points[1:] + points[:1], points[2:] + points[:2])
        ]
        if not (all(t > 0 for t in turns) or all(t < 0 for t in turns)):
            raise ValueError(portal.name + " must be strictly convex")
        out.write(bytes([len(points)]))
        for point in points:
            out.write(struct.pack("<2f", point.x, point.z))
    parts = [tile] + [
        child
        for child in tile.children
        if child.type == "MESH" and not child.hide_render and not child.get("interface")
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
    if not exits or any(name not in entries for name in exits):
        raise ValueError(obj.name + " needs selectable tiles for every exit")
with Path("assets/track.bin").open("wb") as out:
    out.write(struct.pack("<I", len(tiles)))
    for tile in tiles:
        write_tile(tile, out)
