import player
import level
import hud
import filter2d

def init(cont):
    cont.owner['GAME'] = Game(cont.owner.scene)
    cont.script = __name__ + '.run'

def run(cont):
    cont.owner['GAME'].run(cont)


class Game(object):
    def __init__(self, scene):
        self.scene = scene
        self.run = self.load

    def load(self, cont):
        seed = 0
        self.level = level.LevelSegment(seed, self.scene)
        self.player = player.Player(self.scene.objects['STARTROOM'])
        self.player.level = self.level
        self.hud = hud.HUD(self.player)

        self.filter2d = filter2d.SuperFilter(cont, self.player)

        self.run = self.update

    def update(self, _cont):
        self.player.update()
        self.filter2d.update()
        self.hud.update()
