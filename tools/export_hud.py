import struct
from pathlib import Path

import bmesh
import bpy

scene = bpy.context.scene


def write_shape(out, name, obj, local=False, advance=0.0):
    mesh = obj.to_mesh(scene, True, "PREVIEW")
    if mesh is None:
        encoded = name.encode()
        out.write(
            struct.pack("<B", len(encoded)) + encoded + struct.pack("<If", 0, advance)
        )
        return
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.triangulate(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    colors = mesh.vertex_colors.active
    uvs = mesh.uv_layers.active
    encoded = name.encode()
    out.write(struct.pack("<B", len(encoded)) + encoded)
    out.write(struct.pack("<If", len(mesh.polygons) * 3, advance))
    for face in mesh.polygons:
        for i in face.loop_indices:
            vertex = mesh.vertices[mesh.loops[i].vertex_index].co
            p = vertex if local else obj.matrix_world * vertex
            c = colors.data[i].color if colors else obj.color[:3]
            uv = uvs.data[i].uv if uvs else (0, 0)
            out.write(struct.pack("<7f", p.x, p.y, *c, *uv))
    bpy.data.meshes.remove(mesh)


def right_edge(glyph, text):
    glyph.data.body = text
    mesh = glyph.to_mesh(scene, True, "PREVIEW")
    right = max(v.co.x for v in mesh.vertices)
    bpy.data.meshes.remove(mesh)
    return right


with Path("assets/hud.bin").open("wb") as out:
    for obj in scene.objects:
        if obj.type == "MESH":
            write_shape(out, obj.name, obj)
    glyph = scene.objects["DistanceText"]
    glyph.data.size = 1.0

    bar = right_edge(glyph, "|")
    for code in range(32, 127):
        ch = chr(code)
        advance = right_edge(glyph, ch + "|") - bar
        glyph.data.body = ch
        write_shape(out, "glyph" + str(code), glyph, True, advance)
