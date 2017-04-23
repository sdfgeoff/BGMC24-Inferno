import os
import bge
import defs
import common

ACHIEVEMENTS_LIST = [
    {'type': 'distance', 'data': 200, 'name': '200 meters', 'points': 2000},
    {'type': 'distance', 'data': 500, 'name': '500 meters', 'points': 8000},
    {'type': 'distance', 'data': 1000, 'name': '1000 meters', 'points': 15000},
    {'type': 'distance', 'data': 1500, 'name': '1500 meters', 'points': 30000},
    {'type': 'distance', 'data': 2000, 'name': '1500 meters', 'points': 40000},
    {'type': 'speed', 'data': 200, 'name': 'Jnr. Booster', 'points': 2000},
    {'type': 'speed', 'data': 250, 'name': 'Snr. Booster', 'points': 4000},
    {'type': 'speed', 'data': 300, 'name': 'Speed Freak', 'points': 10000},
    {'type': 'speed', 'data': 400, 'name': 'Speed DEMON', 'points': 20000},
    {'type': 'speed', 'data': 500, 'name': 'Warp God', 'points': 30000},
    {'type': 'pheonix', 'data': (0.3, 0.9), 'name': 'Recovery', 'points': 15000},
    {'type': 'pheonix', 'data': (0.1, 0.8), 'name': 'Pheonix', 'points': 30000},
    {'type': 'pheonix', 'data': (0.01, 0.3), 'name': 'From the Ashes', 'points': 30000}
]


class Achievements(object):
    def __init__(self, player, hud):
        self.player = player
        self.hud = hud
        self.completed = list()

        bge.logic.globalDict['SCORES'] = self

        self._testers = {
            'distance': self._check_distance,
            'speed': self._check_speed,
            'pheonix': self._check_recovery,
        }

        self.score_bonus = 0.0
        self.score = 0.0
        self.tmp_speed_bonus = 0

    def update(self):
        '''Checks all the scores, fades out the bonus tracker etc.'''
        speed_bonus = max(0, (self.player.speed - 150) / 50)
        if speed_bonus > 0:
            self.tmp_speed_bonus += speed_bonus
            self.set_bonus_text(self.tmp_speed_bonus)
        else:
            self.score_bonus += self.tmp_speed_bonus
            self.tmp_speed_bonus = 0


        self.hud.score_bonus_text.color = self.hud.score_bonus_text.color * 0.99
        # Check Achievements
        for achievement in ACHIEVEMENTS_LIST:
            if achievement not in self.completed:
                if self._testers[achievement['type']](achievement):
                    self.completed.append(achievement)
                    self.reached_achievement(achievement)

        self.hud.score_text.text = "  {:05d}".format(int(self.score + self.score_bonus))
        self.score = self.player.distance


    def reached_achievement(self, achievement):
        '''Adds a bonus to the score'''
        self.hud.message_bar.add_message(achievement['name'])
        if self.tmp_speed_bonus != 0:
            # Because it is already showing
            self.tmp_speed_bonus += achievement['points']
        else:
            self.score_bonus += achievement['points']
            self.set_bonus_text(achievement['points'])

    def set_bonus_text(self, val):
        self.hud.score_bonus_text.text = "  {:+8d}".format(int(val))
        self.hud.score_bonus_text.color = [0, 1, 1, 1]

    def _check_distance(self, data):
        return self.player.distance > data['data']

    def _check_speed(self, data):
        return self.player.speed > data['data']

    def _check_recovery(self, data):
        min_shield_percent = self.player.min_shield / defs.PLAYER_SHIELD_SECONDS
        shield_percent = self.player.shield.balance / defs.PLAYER_SHIELD_SECONDS

        return min_shield_percent < data['data'][0] and shield_percent > data['data'][1]


def get_best_score(current_score):
    try:
        score = int(open(common.open_from_root(defs.SCORE_FILE)).readline())
    except:
        score = 0

    save_score(max(score, int(current_score)))
    return score

def save_score(val):
    '''Saves the specified score to a file'''
    try:
        open(common.open_from_root(defs.SCORE_FILE), 'w').write(str(val))
    except:
        pass

