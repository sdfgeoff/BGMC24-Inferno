import bge
import mathutils
import settings
import time
import inputs

MENU_TEXT = '''   MUSIC  [{}]  [{}]  POSTFX
SOUNDS  [{}]  [{}]  SHADOWS

Mouse Sensitivity:
X:  <  {}  >        Y:  <  {}  >

Mouse Invert  [{}]

[ RESUME ]           [ QUIT ]'''

def init(cont):
    cont.owner['MENU'] = Menu(cont.owner.scene)
    cont.script = __name__ + '.update'

def update(cont):
    cont.owner['MENU'].update()


class Menu(object):
    def __init__(self, scene):
        self.scene = scene
        self.text_obj = scene.objects['MainText']
        self.text_obj.resolution += 2
        bge.render.showMouse(True)
        self.redraw_text()

        self.last_click_time = 0

        self.action_dict = {
            'QuitButton': self._quit,
            'ResumeButton': self._resume,
            'shadows': self._bool_button,
            'postfx': self._bool_button,
            'sounds': self._bool_button,
            'music': self._bool_button,
            '-mouse_sensitivity_x': self._int_button,
            '+mouse_sensitivity_x': self._int_button,
            '-mouse_sensitivity_y': self._int_button,
            '+mouse_sensitivity_y': self._int_button,
            'invert_mouse_y': self._bool_button,
        }

        [s.suspend() for s in bge.logic.getSceneList() if s is not scene]


    def redraw_text(self):
        self.text_obj.text = MENU_TEXT.format(
            disp_bool(settings.get_setting('music')),
            disp_bool(settings.get_setting('postfx')),
            disp_bool(settings.get_setting('sounds')),
            disp_bool(settings.get_setting('shadows')),
            settings.get_setting('mouse_sensitivity_x'),
            settings.get_setting('mouse_sensitivity_y'),
            disp_bool(settings.get_setting('invert_mouse_y')),
        )


    def update(self):
        if bge.logic.mouse.events[bge.events.LEFTMOUSE] == bge.logic.KX_INPUT_ACTIVE:
            if time.time() - self.last_click_time < 0.1:
                return
            self.last_click_time = time.time()
            pos = mathutils.Vector(bge.logic.mouse.position)

            # Coordinate mashing:
            pos -= mathutils.Vector([0.5, 0.5])
            pos.x *= self.scene.active_camera.ortho_scale
            height = bge.render.getWindowHeight()
            width = bge.render.getWindowWidth()
            pos.y *= -self.scene.active_camera.ortho_scale * height / width

            # Turn it into a vector
            start_pos = pos.to_3d() + mathutils.Vector([0,0,3.0])
            end_pos = start_pos - mathutils.Vector([0,0,1.0])
            hit, _, __ = self.scene.active_camera.rayCast(end_pos, start_pos, 40)

            if hit is not None and hit.name in self.action_dict:
                self.action_dict[hit.name](hit.name)

    def _quit(self, name):
        bge.logic.endGame()

    def _resume(self, name):
        [s.resume() for s in bge.logic.getSceneList()]
        bge.render.showMouse(False)
        inputs.center_mouse()
        self.scene.end()

    def _bool_button(self, name):
        settings.set_setting(name, not settings.get_setting(name))
        self.redraw_text()

    def _int_button(self, name):
        direction = int(((name[0] == '+')-0.5) * 2)
        name = name[1:]
        settings.set_setting(name, direction + settings.get_setting(name))
        self.redraw_text()



def disp_bool(val):
    '''Converts a boolean into something to display'''
    if val:
        return '~'
    return '  '

