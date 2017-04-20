import player
import level
import hud

def init(cont):
    cont.owner['GAME'] = Game(cont.owner.scene)
    cont.script = __name__ + '.run'

def run(cont):
    cont.owner['GAME'].run()


class Game(object):
    def __init__(self, scene):
        self.scene = scene
        self.run = self.load

    def load(self):
        seed = 0
        self.level = level.LevelSegment(seed, self.scene)
        self.player = player.Player(self.scene.objects['STARTROOM'])
        self.player.level = self.level
        self.hud = hud.HUD(self.player)
        self.run = self.update

    def update(self):
        self.player.update()
        self.hud.update()
