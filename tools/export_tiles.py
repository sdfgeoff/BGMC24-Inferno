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
        for face in mesh.tessfaces:
            mat = mesh.materials[face.material_index] if mesh.materials else None
            name = mat.name if mat else ''
            material = 2 if 'Caution' in name else 1 if 'Lights' in name else 3 if 'Fire' in name else 0
            for i in ([0,1,2] if len(face.vertices)==3 else [0,1,2,0,2,3]):
                pos = local * mesh.vertices[face.vertices[i]].co
                tex = uv.data[face.index].uv[i] if uv else (pos.x,pos.y)
                verts.append(tuple(pos)+tuple((local.to_3x3() * face.normal).normalized())+tuple(tex)+(float(material),))
        bpy.data.meshes.remove(mesh)
    out.write(struct.pack('<I', len(verts)))
    for v in verts: out.write(struct.pack('<9f', *v))
    print(o.name, entry, prop(dest,'interface'),len(verts))

tiles = [bpy.data.objects['STARTROOM']] + sorted([o for o in bpy.data.objects if o.type=='MESH' and not o.parent and prop(o,'interface')],key=lambda o:o.name)
with Path('assets/track.bin').open('wb') as out:
    out.write(struct.pack('<I',len(tiles)))
    for o in tiles: export(o,out)
