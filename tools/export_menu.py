"""Render the editable menu scene into the game's transparent overlay."""

from pathlib import Path

import bpy

scene = bpy.context.scene
scene.render.filepath = str(Path("assets/options.png").resolve())
bpy.ops.render.render(write_still=True)
