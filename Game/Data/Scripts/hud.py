import bge
import defs
import time
import math
import mathutils
import score

bge.logic.addScene('HUD')

class HUD(object):
    def __init__(self, player):
        self.player = player
        self.scene = [s for s in bge.logic.getSceneList() if s.name == 'HUD'][0]

        # Get all the various objects:
        self.direction_indicator = self.scene.objects['DirectionIndicator']
        self.left_indicator_a = self.scene.objects['LeftIndicatorA']
        self.left_indicator_b = self.scene.objects['LeftIndicatorB']
        self.right_indicator = self.scene.objects['RightIndicator']
        self.velocity_indicator = self.scene.objects['VelocityText']
        self.distance_indicator = self.scene.objects['DistanceText']
        self.score_text = self.scene.objects['ScoreText']
        self.score_bonus_text = self.scene.objects['ScoreBonusText']
        self.score_end_text = self.scene.objects['EndScoreText']
        self.low_shield = self.scene.objects['LowShieldWarning']

        #Fix text resolutions
        self.velocity_indicator.resolution = 3
        self.distance_indicator.resolution = 3
        self.score_text.resolution = 3
        self.score_end_text.resolution = 3

        # Set default values:
        self.score_end_text.text = ''
        self.low_shield.visible = False
        self.left_indicator_a.color = [0.0] * 4
        self.left_indicator_b.color = [0.0] * 4
        self.right_indicator.color = [0.0] * 4

        # The spawn/death effect:
        self.mask = self.scene.objects['Death']
        self.mask.color = [0.0] * 4
        self.end_game = False

        # The bar at the top used to display achievements:
        self.message_bar = MessageBar(self.scene.objects['MessageBar'])

        # Configure callbacks:
        self.player.boost.onchange.append(self.boost)
        self.player.boost.onempty.append(self.boost_empty)
        self.player.slow.onchange.append(self.slow)
        self.player.slow.onempty.append(self.slow_empty)
        self.player.shield.onchange.append(self.shield)
        self.player.shield.onempty.append(self.on_death)
        self.player.obj.collisionCallbacks.append(self.indicate_hit)

        # Collision direction indicators
        self.time_of_last_indicator = 0
        self.indicators = list()

    def update(self):
        self.direction_indicator.worldPosition.xy = self.player.obj.localLinearVelocity.xz / 3.0
        self.message_bar.update()

        for indicator in self.indicators[:]:
            if indicator.update():
                self.indicators.remove(indicator)

        if self.end_game:
            if self.mask.color.x > 0:
                self.mask.color -= mathutils.Vector([0.01] * 3 + [1])
        else:
            if self.mask.color.x < 1.0:
                self.mask.color += mathutils.Vector([0.03] * 3 + [1])

            self.velocity_indicator.text = "{:>7.1f}".format(self.player.speed)
            self.distance_indicator.text = "{:06.1f}".format(self.player.distance)

    def on_death(self, *args):
        current_score = self.score_text.text
        best_score = score.get_best_score(self.score_text.text)
        self.score_end_text.text = "Score: {}\nBest:     {:05d}".format(current_score, best_score)
        self.velocity_indicator.text = ''
        self.distance_indicator.text = ''
        self.score_bonus_text.text = ''
        self.score_text.color = [1,1,1,1]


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
        if 'INTERFACE' not in hit_obj and not self.end_game:
            if time.time() - self.time_of_last_indicator > 0.3:
                self.time_of_last_indicator = time.time()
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
        self.obj.resolution = 3

    def add_message(self, message):
        for existing in self.messages:
            if existing[0] == message:
                return  # Don't add existing messages, or even update the time
        self.messages.append((message, time.time()))

    def update(self):
        if self.messages:
            out_str = ''
            num_chars = len(self.messages[-1][0])

            out_str += ' ' * math.ceil((22 - num_chars) * 1 + 0.5) + self.messages[-1][0]

            if self.messages[0][1] < time.time() - defs.HUD_MESSAGE_TIME:
                self.messages = self.messages[1:]

            self.obj.text = out_str
        else:
            self.obj.text = ''


