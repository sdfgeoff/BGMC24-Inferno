import bge
import defs
import time
import math

bge.logic.addScene('HUD')

class HUD(object):
    def __init__(self, player):
        self.player = player
        self.scene = [s for s in bge.logic.getSceneList() if s.name == 'HUD'][0]

        self.direction_indicator = self.scene.objects['DirectionIndicator']
        self.left_indicator_a = self.scene.objects['LeftIndicatorA']
        self.left_indicator_b = self.scene.objects['LeftIndicatorB']
        self.right_indicator = self.scene.objects['RightIndicator']
        self.low_shield = self.scene.objects['LowShieldWarning']
        self.low_shield.visible = False
        self.left_indicator_a.color = [0.0] * 4
        self.left_indicator_b.color = [0.0] * 4
        self.right_indicator.color = [0.0] * 4

        self.message_bar = MessageBar(self.scene.objects['MessageBar'])

        self.player.boost.onchange.append(self.boost)
        self.player.boost.onempty.append(self.boost_empty)
        self.player.slow.onchange.append(self.slow)
        self.player.slow.onempty.append(self.slow_empty)
        self.player.shield.onchange.append(self.shield)
        self.player.obj.collisionCallbacks.append(self.indicate_hit)

        self.message_bar.add_message("Run from the fire....")
        self.indicators = list()

    def update(self):
        self.direction_indicator.worldPosition.xy = self.player.obj.localLinearVelocity.xz / 3.0
        self.message_bar.update()

        for indicator in self.indicators[:]:
            if indicator.update():
                self.indicators.remove(indicator)

    def boost(self, _bank, amt):
        percent = _bank.balance / defs.PLAYER_BOOST_SECONDS
        color_value = min(0.95, 1.0 - percent)
        self.left_indicator_a.color = [color_value] * 3 + [1.0]

    def boost_empty(self, _bank):
        self.message_bar.add_message("Boost Drive Empty")

    def slow(self, _bank, amt):
        percent = _bank.balance / defs.PLAYER_SLOW_SECONDS
        color_value = min(0.95, 1.0 - percent)
        self.left_indicator_b.color = [color_value] * 3 + [1.0]

    def slow_empty(self, _empty):
        self.message_bar.add_message("Time Warp Empty")

    def shield(self, _bank, amt):
        percent = _bank.balance / defs.PLAYER_SHIELD_SECONDS
        self.low_shield.visible = percent < 0.3
        color_value = min(0.95, 1.0 - percent)
        self.right_indicator.color = [color_value] * 3 + [1.0]

    def indicate_hit(self, hit_obj, hit_pos, hit_normal):
        if 'INTERFACE' not in hit_obj:
            _dist, _glob, local_direction = self.player.obj.getVectTo(hit_pos)
            angle = math.atan2(-local_direction.z, -local_direction.x)
            self.indicators.append(Indicator(self.scene, angle))

class Indicator(object):
    def __init__(self, scene, angle):
        self.indicator = scene.addObject('HitIndicators')
        self.indicator.worldOrientation = [0, 0, angle]
        self.time = time.time()

    def update(self):
        self.indicator.color *= 0.9
        if self.indicator.color.length < 0.01:
            self.indicator.endObject()
            return True

class MessageBar(object):
    def __init__(self, text_obj):
        self.obj = text_obj
        self.messages = list()
        self.obj.text = ''

    def add_message(self, message):
        self.messages.append((message, time.time()))

    def update(self):
        if self.messages:
            out_str1 = ''
            out_str1 += "{:^30}\n".format(self.messages[-1][0])

            out_str2 = ''
            for char in out_str1:
                if char == ' ':
                    char = '  '
                out_str2 += char

            if self.messages[0][1] < time.time() - 5.0:
                self.messages = self.messages[1:]

            self.obj.text = out_str2
        else:
            self.obj.text = ''


