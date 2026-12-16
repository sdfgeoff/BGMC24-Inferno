"""Export authored tunnel tiles in their stable course order (Blender 5.x)."""

import re
import struct
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector


sys.path.insert(0, str(Path(__file__).resolve().parent))
from track_materials import MaterialLibrary

materials = MaterialLibrary()


def vertices(root, part):
    transform = root.matrix_world.inverted() @ part.matrix_world
    basis = transform.to_3x3()
    evaluated = part.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    try:
        if any(len(p.vertices) > 4 for p in mesh.polygons):
            # Tangents require triangles or quads. Tessellate the export copy.
            bm = bmesh.new()
            try:
                bm.from_mesh(mesh)
                bmesh.ops.triangulate(
                    bm, faces=[f for f in bm.faces if len(f.verts) > 4]
                )
                bm.to_mesh(mesh)
            finally:
                bm.free()
        slots = {}
        tangent_layer = None
        normal_matrix = basis.inverted().transposed()
        for poly in mesh.polygons:
            loops = list(poly.loop_indices)
            slot = poly.material_index
            if slot not in slots:
                mat = (
                    evaluated.material_slots[slot].material
                    if evaluated.material_slots
                    else None
                )
                slots[slot] = materials.resolve(mat, mesh)
            mat_index, layers = slots[slot]
            uv = mesh.uv_layers[layers[0]] if layers else None
            noise_uv = mesh.uv_layers[layers[1]] if len(layers) > 1 else None
            if uv and tangent_layer != uv.name:
                mesh.calc_tangents(uvmap=uv.name)
                tangent_layer = uv.name
            surface = mat_index * 16 + (8 if part.get("GROUND") else 0) + int(noise_uv is not None)
            # Retain the legacy MFace quad diagonal used by flight collisions.
            if len(loops) == 4 and 0 in poly.vertices[2:]:
                loops = loops[2:] + loops[:2]
            corners = (0, 1, 2) if len(loops) == 3 else (0, 1, 2, 0, 2, 3)
            for corner in corners:
                index = loops[corner]
                loop = mesh.loops[index]
                normal = normal_matrix @ (
                    mesh.corner_normals[index].vector
                    if poly.use_smooth
                    else poly.normal
                )
                position = transform @ mesh.vertices[loop.vertex_index].co
                tex = uv.uv[index].vector if uv else (position.x, position.y)
                noise = noise_uv.uv[index].vector if noise_uv else ()
                tangent = basis @ (loop.tangent if uv else Vector((1, 0, 0)))
                sign = loop.bitangent_sign if uv else 1.0
                yield struct.pack(
                    "<15f" if noise_uv else "<13f",
                    *position,
                    *normal.normalized(),
                    *tex,
                    surface,
                    *noise,
                    *tangent,
                    sign,
                )
    finally:
        evaluated.to_mesh_clear()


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
    identifier = tile.name.encode("utf-8")
    out.write(bytes([len(identifier)]) + identifier)
    write_name(tile.get("interface"), out)
    out.write(bytes([len(portals)]))
    for portal in portals:
        write_name(portal["interface"], out)
        transform = tile.matrix_world.inverted() @ portal.matrix_world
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

    # An area fixture is currently rendered as a point at its object origin.
    local = tile.matrix_world.inverted()
    lights = []
    for obj in sorted(tile.children_recursive, key=lambda child: child.name):
        if (
            obj.type != "LIGHT"
            or obj.hide_render
            or obj.data.type not in {"POINT", "AREA"}
        ):
            continue
        obj = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
        light = obj.data
        power = light.energy * 2**light.exposure
        tint = light.temperature_color if light.use_temperature else (1, 1, 1)
        rgb = [c * t for c, t in zip(light.color, tint)]
        if power > 0 and any(rgb):
            position = local @ obj.matrix_world.translation
            lights.append(struct.pack("<7f", *position, *rgb, power))
    out.write(struct.pack("<I", len(lights)))
    out.writelines(lights)


# The order is part of the seeded course format. New tiles can be appended
# in Blender without modifying the exporter or the runtime.
tiles = sorted(
    (
        obj
        for obj in bpy.context.scene.objects
        if obj.parent is None and "interface" in obj
    ),
    key=lambda obj: obj.name,
)
if "--original-tiles" in sys.argv:
    # The thirteen roots from the Blender Game Engine release, under their current names.
    original = {
        "STARTROOM", "BendDown", "BendLeft", "BendRight", "BendUp",
        "Straight", "Straight.001", "Straight.002", "ShortStraight", "LongStraight",
        "Divider", "Square2mToFlatHex", "FlatHexToSquare2m",
    }
    tiles = [tile for tile in tiles if tile.name in original]
    missing = original.difference(tile.name for tile in tiles)
    if missing:
        raise ValueError(f"Missing original tiles: {sorted(missing)}")
names = [obj.name for obj in tiles]
if names.count("STARTROOM") != 1 or len(names) != len(set(names)):
    raise ValueError(
        "Tile roots need distinct object names and one root named STARTROOM"
    )
entries = {obj.get("interface") for obj in tiles if obj.name != "STARTROOM"}
for obj in tiles:
    exits = [child.get("interface") for child in obj.children if child.get("interface")]
    if not exits or any(name not in entries for name in exits):
        raise ValueError(obj.name + " needs selectable tiles for every exit")
with Path("generated/track.bin").open("wb") as out:
    out.write(b"TRK2")
    out.write(struct.pack("<I", len(tiles)))
    for tile in tiles:
        write_tile(tile, out)
materials.save()
