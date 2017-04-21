DEFAULT_SETTINGS = {
    'invert_mouse_x': False,
    'invert_mouse_y': False,
    'mouse_deadzone': 0.002,
    'mouse_sensitivity_x': 50,
    'mouse_sensitivity_y': 50,
    'music':True,
}

def get_setting(name):
    '''Returns the value of a setting'''
    return DEFAULT_SETTINGS[name]
