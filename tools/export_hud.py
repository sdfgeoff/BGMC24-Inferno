import struct
from pathlib import Path

import bpy

scene = bpy.context.scene


def write_shape(out, name, obj, local=False, advance=0.0):
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    mesh.calc_loop_triangles()
    colors = mesh.color_attributes.active_color
    uvs = mesh.uv_layers.active
    encoded = name.encode()
    out.write(struct.pack("<B", len(encoded)) + encoded)
    out.write(struct.pack("<If", len(mesh.loop_triangles) * 3, advance))
    for face in mesh.loop_triangles:
        for i in face.loops:
            vertex = mesh.vertices[mesh.loops[i].vertex_index].co
            p = vertex if local else obj.matrix_world @ vertex
            c = (
                colors.data[
                    i if colors.domain == "CORNER" else mesh.loops[i].vertex_index
                ].color_srgb[:3]
                if colors
                else obj.color[:3]
            )
            uv = uvs.uv[i].vector if uvs else (0, 0)
            out.write(struct.pack("<7f", p.x, p.y, *c, *uv))
    evaluated.to_mesh_clear()


def right_edge(glyph, text):
    glyph.data.body = text
    evaluated = glyph.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    right = max(v.co.x for v in mesh.vertices)
    evaluated.to_mesh_clear()
    return right


with Path("generated/hud.bin").open("wb") as out:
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
