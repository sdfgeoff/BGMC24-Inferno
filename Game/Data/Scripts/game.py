import player
import level

def init(cont):
    cont.owner['GAME'] = Game(cont.owner.scene)
    cont.script = __name__ + '.run'

def run(cont):
    cont.owner['GAME'].update()


class Game(object):
    def __init__(self, scene):
        self.scene = scene
        seed = 0
        self.level = level.LevelSegment(seed, self.scene)
        self.player = player.Player(self.scene.objects['STARTROOM'])
        self.player.level = self.level


    def update(self):
        self.player.update()
