'''The screen used to display the results to the user'''
import bge

import score

def init(cont):
    '''This is completely independant from the game'''
    cont.owner['ScoreScreen'] = ScoreScreen(cont.owner.scene)
    cont.script = __name__ + '.update'


def update(cont):
    '''Update the score screen'''
    cont.owner['ScoreScreen'].update()


class ScoreScreen(object):
    '''Handles displaying the score information to the user'''
    def __init__(self, scene):
        print("Here")
        self.scene = scene
        if 'SCORES' in bge.logic.globalDict:
            self.scores = bge.logic.globalDict['SCORES']
        else:
            self.scores = score.Achievements(None, None)

        self.score_text = self.scene.objects['ScoreEndText']
        self.achievement_text = self.scene.objects['AchievementsText']
        self.score_text.resolution = 3
        self.achievement_text.resolution = 3

        current_score = self.scores.score + self.scores.score_bonus
        self.score_text.text = 'Score:   {:06d}\nBest:      {:06d}'.format(
            int(current_score),
            int(score.get_best_score(current_score))
        )
        achievement_text = 'Achievements:\n\n'
        for id_num, achievement in enumerate(self.scores.completed):
            achievement_text += '{:>15}'.format(achievement['name'])
            if id_num % 2 == 1:
                achievement_text += '\n'

        self.achievement_text.text = achievement_text

    def update(self):
        '''Check to see if we need to go back to the game'''
        pass
