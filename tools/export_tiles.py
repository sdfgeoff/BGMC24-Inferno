"""Run with Blender 2.79b -b -noaudio -y Game/Data/Game/Game.blend -P tools/export_tiles.py."""
import bpy, struct
from mathutils import Matrix
from pathlib import Path

def prop(obj, key):
    return obj.game.properties[key].value if key in obj.game.properties else None

def export(o, out):
    dest = next(c for c in o.children if prop(c, 'interface'))
    origin = o.matrix_world.inverted()
    transform = origin * dest.matrix_world
    entry = prop(o, 'interface') or 'A'
    out.write(bytes([ord(entry), ord(prop(dest, 'interface'))]))
    out.write(struct.pack('<16f', *(v for col in transform.col for v in col)))
    verts = []
    for part in [o] + [c for c in o.children if c.type == 'MESH' and not c.hide_render]:
        local = origin * part.matrix_world
        mesh = part.to_mesh(bpy.context.scene, True, 'PREVIEW')
        mesh.calc_tessface()
        uv = mesh.tessface_uv_textures.active
        # Blender's GLSL materials receive the UV tangent and handedness per corner.
        has_uv = bool(mesh.uv_layers.active)
        if has_uv: mesh.calc_tangents()
        tangents = {(poly.index, mesh.loops[i].vertex_index): (tuple(mesh.loops[i].tangent), mesh.loops[i].bitangent_sign) for poly in mesh.polygons for i in poly.loop_indices} if has_uv else {}
        for face in mesh.tessfaces:
            mat = mesh.materials[face.material_index] if mesh.materials else None
            name = mat.name if mat else ''
            material = 2 if 'Caution' in name else 1 if 'Lights' in name else 3 if 'Fire' in name else 0
            for i in ([0,1,2] if len(face.vertices)==3 else [0,1,2,0,2,3]):
                pos = local * mesh.vertices[face.vertices[i]].co
                tex = uv.data[face.index].uv[i] if uv else (pos.x,pos.y)
                noise=mesh.tessface_uv_textures.get('Noise')
                nuv=noise.data[face.index].uv[i] if noise else tex
                tan,sign=tangents.get((face.index,face.vertices[i]),((1.,0.,0.),1.))
                from mathutils import Vector
                tangent=local.to_3x3()*Vector(tan)
                is_ground=1 if 'GROUND' in part.game.properties else 0
                verts.append(tuple(pos)+tuple((local.to_3x3() * face.normal).normalized())+tuple(tex)+(float(material+8*is_ground),)+tuple(nuv)+tuple(tangent)+(sign,))
        bpy.data.meshes.remove(mesh)
    out.write(struct.pack('<I', len(verts)))
    for v in verts: out.write(struct.pack('<15f', *v))
    print(o.name, entry, prop(dest,'interface'),len(verts))

tiles = [bpy.data.objects['STARTROOM']] + [bpy.data.objects[name] for name in ('Cube.004','Straight.002','Straight.001','BendUp','BendDown','BendRight','BendLeft','Straight','Cube.003','Cube.002','Cube.001','Cube')]
with Path('assets/track.bin').open('wb') as out:
    out.write(struct.pack('<I',len(tiles)))
    for o in tiles: export(o,out)
