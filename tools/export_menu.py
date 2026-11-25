"""Prepare a temporary Blender Player scene that captures the panel against two mattes."""

import os

import bpy

scene = bpy.context.scene
camera = scene.camera
scene.objects.active = camera
camera.select = True
scene.game_settings.show_physics_visualization = False
scene.game_settings.show_framerate_profile = False
bpy.ops.logic.sensor_add(type="ALWAYS", object=camera.name)
pulse = camera.game.sensors[-1]
pulse.use_pulse_true_level = True
bpy.ops.logic.controller_add(type="PYTHON", object=camera.name)
controller = camera.game.controllers[-1]
script = bpy.data.texts.new("capture_menu.py")
script.from_string("""
import bge
import os
owner = bge.logic.getCurrentController().owner
frame = owner.get('capture_frame', 0)
owner['capture_frame'] = frame + 1
shade = float(frame >= 5)
bge.render.setBackgroundColor([shade, shade, shade, 1.0])
if frame in (3, 8):
    name = 'black.png' if frame == 3 else 'white.png'
    bge.render.makeScreenshot(os.path.join(os.environ['INFERNO_EXPORT_DIR'], name))
if frame == 12:
    bge.logic.endGame()
""")
controller.text = script
pulse.link(controller)
bpy.ops.wm.save_as_mainfile(
    filepath=os.path.join(os.environ["INFERNO_EXPORT_DIR"], "capture.blend")
)
