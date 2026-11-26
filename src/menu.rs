//! Menu layout in the original ten-unit-wide orthographic coordinate system.
use crate::{
    cockpit::Cockpit,
    game::{Game, Screen},
    settings::Settings,
    track::Vertex,
};

pub(crate) fn labels(
    font: &Cockpit,
    screen: Screen,
    game: &Game,
    settings: &Settings,
) -> Vec<Vertex> {
    let score = screen == Screen::Score;
    let mut text = Vec::new();
    let mut label = |x, y, size: f32, words: &str| {
        font.text(
            &mut text,
            x,
            y,
            // BLF menu text occupies 8/7 of the exported mesh-font size.
            size * (8. / 7.),
            words,
            if score { [0.; 3] } else { [1.; 3] },
        );
    };
    match screen {
        Screen::Score => {
            label(-4.1, 1.9, 0.8, &format!("Score:   {:06}", game.score()));
            label(-4.1, 1.1, 0.8, &format!("Best:      {:06}", game.best));
            label(
                -4.1,
                -1.98,
                0.24,
                &format!("Level seed: {}", game.track.level_seed()),
            );
            label(-4.1, 0.4, 0.4, "Achievements:");
            for (i, pair) in game.achievements.chunks(2).enumerate() {
                label(
                    -4.1,
                    -0.4 - i as f32 * 0.4,
                    0.4,
                    &pair
                        .iter()
                        .map(|name| format!("{name:>15}"))
                        .collect::<String>(),
                );
            }
            label(-4.9, -2.6, 0.4, "[ New Game ]");
            label(-1.2, -2.6, 0.4, "[ OPTIONS ]");
            label(3.1, -2.6, 0.4, "[ QUIT ]");
        }
        Screen::Pause => {
            let flag = |v| if v { "~" } else { "  " };
            let body = format!(
                concat!(
                    "   MUSIC  [{}]  [{}]  POSTFX\n",
                    "SOUNDS  [{}]  [{}]  SHADOWS\n\n",
                    "Mouse Sensitivity:\n",
                    "X:  <  {}  >        Y:  <  {}  >\n\n",
                    "Mouse Invert  [{}]\n\n",
                    "[ RESUME ]           [ QUIT ]"
                ),
                flag(settings.music),
                flag(settings.fx),
                flag(settings.sounds),
                flag(settings.shading),
                settings.sx,
                settings.sy,
                flag(settings.invert)
            );
            for (i, line) in body.lines().enumerate() {
                label(-2.673, 0.662 - i as f32 * 0.35, 0.35, line);
            }
        }
        _ => {
            label(-2.5, 0.45, 0.3, "Mouse or arrows to steer");
            label(-2.5, -0.1, 0.25, "Left click: boost");
            label(-2.5, -0.5, 0.25, "Right click: time warp");
            label(-2.5, -1.4, 0.38, "Click / Enter to fly");
        }
    }
    for v in &mut text {
        v.material = 1.;
    }
    text
}
