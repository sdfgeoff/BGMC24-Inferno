'''Commonly used fuctions'''
import os
import bge
import mathutils


def open_from_root(path, root_id='README.txt'):
    '''Looks for a path relative to some ID file'''
    current_path = bge.logic.expandPath('//')
    while root_id not in os.listdir(current_path):
        current_path = os.path.join(current_path, '..')
        if len(current_path) < 5:
            current_path = bge.logic.expandPath('//')
            break
    return os.path.join(current_path, path)


def get_mouse_over(scene):
    '''Returns the object the mouse is over assuming an orthographic scene
    with the camera at x=0, y=0'''
    pos = mathutils.Vector(bge.logic.mouse.position)

    # Coordinate mashing:
    pos -= mathutils.Vector([0.5, 0.5])
    pos.x *= scene.active_camera.ortho_scale
    height = bge.render.getWindowHeight()
    width = bge.render.getWindowWidth()
    pos.y *= -scene.active_camera.ortho_scale * height / width

    # Turn it into a vector
    start_pos = pos.to_3d() + mathutils.Vector([0, 0, 3.0])
    end_pos = start_pos - mathutils.Vector([0, 0, 1.0])
    hit, _, __ = scene.active_camera.rayCast(end_pos, start_pos, 40)
    return hit
