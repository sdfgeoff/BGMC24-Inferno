import bge
import os
import settings
import random

class SuperFilter(object):
    '''Note that cont MUST have a 2D filter actuator'''
    def __init__(self, cont, player):
        self.cont = cont

        filter_path = open_from_root('README.txt', 'Data/Textures/filter.frag')
        self.filter_text = open(filter_path).read()

        self.player = player
        self.obj = cont.owner

        self.obj['chromatic_abbr'] = 0.01
        self.obj['zoom_amt'] = 1.0
        self.obj['fisheye_amt'] = 2.0
        self.obj['streak_length'] = 3.0
        self.obj['streak_center_x'] = 0.5
        self.obj['streak_center_y'] = 0.5

        self.actuator = cont.actuators['Filter']
        self.actuator.shaderText = self.filter_text

        if settings.get_setting('postfx'):
            cont.activate(self.actuator)

        self._enable_changed = False
        settings.set_callback('postfx', self._enable_filter)

    def _enable_filter(self, _prop, value):
        self._enable_changed = True

    def update(self, cont):
        center_x, center_y = self.player.obj.localLinearVelocity.xz / 10.0
        self.obj['streak_center_x'] = center_x + 0.5
        self.obj['streak_center_y'] = center_y + 0.5

        self.obj['streak_length'] = self.player.obj.localLinearVelocity.y / 5.0
        self.obj['streak_offset'] = random.random()

        if self._enable_changed:
            self._enable_changed = False
            new_val = settings.get_setting('postfx')
            self.set_enabled(cont, new_val)

    def set_enabled(self, cont, mode):
        if mode:
            self.actuator.mode = bge.logic.RAS_2DFILTER_CUSTOMFILTER
            self.actuator.shaderText = self.filter_text
            cont.activate(self.actuator)
        else:
            self.actuator.mode = bge.logic.RAS_2DFILTER_DISABLED
            cont.activate(self.actuator)




def open_from_root(root_id, path):
    current_path = bge.logic.expandPath('//')
    while root_id not in os.listdir(current_path):
        current_path = os.path.join(current_path, '..')
        if len(current_path) < 5:
            current_path = bge.logic.expandPath('//')
            break
    return os.path.join(current_path, path)



