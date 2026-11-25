"""Prepare an isolated copy of the Blender game with a seeded, scripted flight.
Run from the project root, then launch the printed command in Blender Player 2.79b.
"""
import json
import pathlib
import shutil
import sys

out = pathlib.Path(sys.argv[1]).resolve()
game = out / "Game"
shutil.copytree("Game", game, dirs_exist_ok=True)
drives = "--drives" in sys.argv
(game/"settings.conf").write_text(json.dumps(dict(music=not drives, sounds=True,postfx=True,shadows=True)))
if drives:
    player_path=game/"Data/Scripts/player.py"
    player=player_path.read_text().replace("bge.events.LEFTMOUSE in bge.logic.mouse.active_events","12 <= self.reference_tick < 48").replace("bge.events.RIGHTMOUSE in bge.logic.mouse.active_events","60 <= self.reference_tick < 96")
    player_path.write_text(player)
script = game / "Data/Scripts/game.py"
script.write_text(script.read_text() + r'''
_original_load = Game.load
def reference_load(self, cont):
    bge.logic.globalDict['SEED'] = 42
    _original_load(self, cont)
    import os,json
    self.ref_dir=os.path.abspath(os.path.join(os.path.dirname(__file__),'../../..'))
    self.ref_stream=open(os.path.join(self.ref_dir,'physics.jsonl'),'w',1)
    self.ref_tick=0
    self.reference_course=[self.level.tiles[i].name for i in range(36)]
    print('TILES',self.reference_course,flush=True)
Game.load=reference_load

_original_update=Game.update
def reference_update(self,cont):
    import json,mathutils
    t=self.ref_tick
    p=self.player
    p.reference_tick=t
    if t in (0,30,60,90):
        bge.render.makeScreenshot(os.path.join(self.ref_dir,'tick-%03d.png'%t))
    self.ref_stream.write(json.dumps([t,list(p.obj.worldPosition),list(p.obj.localLinearVelocity),p.distance,p.speed,p.shield.balance,list(p.obj.localAngularVelocity),p.boost.balance,p.slow.balance])+'\n')
    if t==0: print('CAMERA',self.scene.active_camera.projection_matrix, flush=True)
    # First second straight, then a repeatable small steering impulse.
    inputs.get_mouse_delta=lambda: mathutils.Vector((0.12 if 60<=t<68 else 0.,0.))
    self.ref_tick+=1
    _original_update(self,cont)
Game.update=reference_update
''')
print("blenderplayer -w 960 540 0 0", game/"Data/Game/Game.blend")
