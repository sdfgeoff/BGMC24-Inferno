import json
import bge
import os

SETTINGS = {
    'invert_mouse_x': False,
    'invert_mouse_y': False,
    'mouse_deadzone': 0.002,
    'mouse_sensitivity_x': 50,
    'mouse_sensitivity_y': 50,
    'music':True,
    'sounds':True,
    'postfx':True,
    'shadows':True
}

CALLBACKS = dict()

def get_setting(name):
    '''Returns the value of a setting'''
    return SETTINGS[name]


def set_callback(name, function):
    '''Registers a function to be run when a value changes'''
    CALLBACKS[name] = function
    function(name, get_setting(name))

def set_setting(name, val):
    SETTINGS[name] = val
    if name in CALLBACKS:
        CALLBACKS[name](name, get_setting(name))
    save_settings()


def save_settings():
    json.dump(SETTINGS, open(open_from_root('README.txt', 'settings.conf'), 'w'), indent=2)


def load_settings():
    try:
        new = json.load(open(open_from_root('README.txt', 'settings.conf'), 'r'))
        SETTINGS.update(new)
    except:
        save_settings()



def open_from_root(root_id, path):
    current_path = bge.logic.expandPath('//')
    while root_id not in os.listdir(current_path):
        current_path = os.path.split(current_path)[0]
        if len(current_path) < 5:
            current_path = bge.logic.expandPath('//')
            break
    return os.path.join(current_path, path)

load_settings()
