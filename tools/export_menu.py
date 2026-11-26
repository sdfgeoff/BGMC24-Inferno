"""Export the menu camera, point light and material-grouped triangles."""

import struct
from pathlib import Path

import bpy

# These correspond to the three surface models in menu_surface.frag.
MATERIALS = {"Noise2": 0, "CautionStripes": 1, "ObColShadeless": 2}
scene = bpy.context.scene
deps = bpy.context.evaluated_depsgraph_get()
camera = scene.camera.evaluated_get(deps)
light = scene.objects["Point"].evaluated_get(deps)
projection = (
    camera.calc_matrix_camera(deps, x=960, y=540) @ camera.matrix_world.inverted()
)
batches = []
for source in scene.objects:
    if source.type != "MESH" or source.hide_render:
        continue
    obj = source.evaluated_get(deps)
    mesh = obj.to_mesh()
    try:
        mesh.calc_loop_triangles()
        basis = obj.matrix_world.to_3x3()
        normals = basis.inverted().transposed()
        for slot, mat in enumerate(mesh.materials):
            mode = MATERIALS[mat.name]
            uv = mesh.uv_layers.get("Noise") if mode == 0 else mesh.uv_layers.active
            if uv:
                mesh.calc_tangents(uvmap=uv.name)
            vertices = []
            for tri in mesh.loop_triangles:
                if tri.material_index != slot:
                    continue
                for i in tri.loops:
                    loop = mesh.loops[i]
                    pos = obj.matrix_world @ mesh.vertices[loop.vertex_index].co
                    normal = (normals @ mesh.corner_normals[i].vector).normalized()
                    coords = uv.uv[i].vector if uv else (0, 0)
                    tangent = (basis @ loop.tangent).normalized() if uv else (1, 0, 0)
                    vertices.append(
                        struct.pack(
                            "<12f",
                            *pos,
                            *normal,
                            *coords,
                            *tangent,
                            loop.bitangent_sign if uv else 1,
                        )
                    )
            if vertices:
                batches.append((mode, obj.color, vertices))
    finally:
        obj.to_mesh_clear()
with Path("generated/menu.bin").open("wb") as out:
    out.write(struct.pack("<16f", *(v for col in projection.col for v in col)))
    out.write(
        struct.pack(
            "<8f",
            *light.matrix_world.translation,
            light.data.energy,
            *light.data.color,
            0,
        )
    )
    out.write(struct.pack("<I", len(batches)))
    for mode, color, vertices in batches:
        out.write(struct.pack("<3ffI", *color[:3], mode, len(vertices)))
        out.writelines(vertices)
