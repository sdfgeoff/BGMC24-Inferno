import bge
import settings


class Music(object):
    def __init__(self, cont):
        self.cont = cont
        self.act = cont.actuators['Music']
        if settings.get_setting('music'):
            cont.activate(cont.actuators['Music'])

    def end_game(self):
        self.act.pitch *= 0.9


