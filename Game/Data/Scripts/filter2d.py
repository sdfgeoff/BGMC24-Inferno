import bge
import os

class SuperFilter(object):
    '''Note that cont MUST have a 2D filter actuator'''
    def __init__(self, cont, player):
        self.cont = cont

        filter_path = open_from_root('README.txt', 'Data/Textures/filter.frag')
        filter_text = open(filter_path).read()

        self.player = player
        self.obj = cont.owner

        self.obj['chromatic_abbr'] = 0.01
        self.obj['zoom_amt'] = 1.0
        self.obj['fisheye_amt'] = 2.0
        self.obj['streak_length'] = 3.0
        self.obj['streak_center_x'] = 0.5
        self.obj['streak_center_y'] = 0.5


        actuator = cont.actuators['Filter']
        actuator.shaderText = filter_text
        cont.activate(actuator)

    def update(self):
        center_x, center_y = self.player.obj.localLinearVelocity.xz / 10.0
        self.obj['streak_center_x'] = center_x + 0.5
        self.obj['streak_center_y'] = center_y + 0.5

        self.obj['streak_length'] = self.player.obj.localLinearVelocity.y / 4.0



def open_from_root(root_id, path):
    current_path = bge.logic.expandPath('//')
    while root_id not in os.listdir(current_path):
        current_path = os.path.join(current_path, '..')
        if len(current_path) < 5:
            current_path = bge.logic.expandPath('//')
            break
    return os.path.join(current_path, path)



