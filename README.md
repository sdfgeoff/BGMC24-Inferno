# Inferno

Fly a procedurally assembled tunnel, manage shields and boost, and survive as the speed rises. Linux and WebGL2 share a Rust simulation, renderer and GLSL shaders. Blender supplies the artwork.

## Run and build

Install stable Rust through rustup, Python 3, and the Linux OpenAL Soft runtime (`libopenal.so.1`). The native window uses X11 and OpenGL. Exported assets are checked into Git, so a normal game build can start immediately.

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
rustup component add --toolchain stable clippy rustfmt
rustup run stable cargo run --locked
tools/check.sh
tools/build.sh
python3 -m http.server 8000 --directory dist/web
```

Run `dist/linux/inferno` or open `http://localhost:8000` in a WebGL2 browser. Click or press Enter to start. Steer with the mouse or arrow keys. Hold left mouse or Space for boost, right mouse or left Shift for time warp. Escape opens Options.

For a quick flight through the new industrial sections, run `INFERNO_SEED=193 dist/linux/inferno` for the coolant fork, or use seed `22` for the turbine bridge. The browser equivalents are `?seed=193` and `?seed=22`.

On the real-time fixture experiment, press **G** to cycle fixtures, fixtures with local haze, and headlamp only. Coolant-gallery diffusers supply up to 12 nearby, area-weighted point lights. Their diffuse and specular response is evaluated per pixel; haze is an optional camera-ray approximation. Only the headlamp currently casts shadows. Seed 193 leads to a fork with the coolant route on the left.

The score screen displays the level seed. With the same build and seed, the tile at each step depends only on the step number and the exit slots chosen at forks. Audio and visual effects have their own state. Changing the tile catalog or its ordering can change an existing seed’s course.

## Edit and export artwork

Edit **track.blend in Blender 5.3**. Its materials use shader nodes. The separate HUD and menu scenes use Blender 2.79b, including the menu’s legacy GLSL material system. Keep the scene files together with the adjacent `artwork/textures/` directory so Blender can resolve the relative image and font paths.

1. **Track.** In `track.blend`, duplicate an existing tile root **and its children**. Give the root the next consecutive integer custom property `tile_index`. Zero is the start room. The root origin is the entry frame. Each exit is a child mesh with one convex face in its local XZ plane. Local +Y points forward. Give each exit a stable integer `exit_slot` starting at zero and turn off rendering for the marker. A fork can have multiple exits. Set the Blender custom property `interface` on both objects to the matching profile name: `square_2m`, `flathex`, `coolant_gallery`, `turbine_deck`, `machine_bay`, or `machine_return`. Additional lowercase names with digits and underscores can be authored in Blender. Each exit needs at least one selectable tile with a matching entry. Tunnel geometry uses triangles or quads. The turbine hall has entry and exit pieces with seeded pump and impeller bays in between. To reuse the striped portal, append the collection asset `Caution arch 4m` from `track.blend`, make any instance real and parent the mesh under the tile. The active UV layer supplies the material UVs and the optional `Noise` layer supplies the secondary coordinates. Material names containing `Lights`, `Caution`, `Fire`, `Coolant`, `Iron`, `Marker` or `Ember` select those surfaces. A mesh child with the boolean custom object property `GROUND` enabled participates in flight auto-leveling. Ordering affects seeded course selection.
2. **Cockpit.** Edit the named HUD meshes, vertex colors, UVs and the font on `DistanceText` in `hud.blend`. The exporter writes the visible shapes and printable ASCII glyphs with their advances. Runtime placement and animation live in `src/cockpit.rs`.
3. **Menu.** Edit the panel, logo, light and camera in `menu.blend`. Dynamic labels live in `src/menu.rs`. The exporter renders the scene against white and black to recover opacity, including the black stripes. Menu export needs the matching `blenderplayer` executable and an X display supporting a 960×540 OpenGL window. An Xvfb display with Mesa works for headless builds.
4. **Textures and audio.** Edit the JPEGs in `artwork/textures/`. The RGBA8 panel and enamel PNGs in that directory are shared directly by Blender and Rust. Texture export produces the PNGs embedded by Rust. Audio is embedded directly from `assets/audio/`.

Install Pillow for the system Python. Track export uses `blender` on PATH, or the executable specified by `BLENDER`. For HUD and menu export, set `BLENDER279` to the 2.79b executable. The exporter finds `blenderplayer` beside that binary, or accepts `BLENDERPLAYER` as an override.

```sh
python3 tools/export_assets.py track           # Blender 5.x
export BLENDER279=/path/to/blender-2.79b/blender
python3 tools/export_assets.py hud textures    # several targets
python3 tools/export_assets.py                 # everything, including the menu
python3 tools/export_assets.py --check         # rebuild and compare without replacing files
```

Commit the edited sources and updated exports together. Export builds run in isolated directories under `.work/`. Rebuild the executable or WASM after changing an embedded asset.

## Code and verification

1. `src/game.rs` advances flight, collisions, boost, time warp and scoring at 60 Hz. `src/track.rs` loads and assembles tunnel pieces and queries their geometry.
2. `src/render.rs` manages GPU resources and render passes. `src/shaders/` contains the shared vertex and fragment shaders. `src/cockpit.rs` and `src/menu.rs` construct the interface geometry.
3. `src/main.rs` handles window events and input. `src/settings.rs` persists preferences. `src/audio.rs` drives OpenAL on Linux and Web Audio through `web/sound.js`.
4. `tools/check.sh` checks Rust formatting, runs tests, and runs Clippy on Linux and WASM with warnings treated as errors. Physics tests compare against recorded Blender Player checkpoints. For visual comparisons, launch the native executable with `--reference-run`, `--reference-drives`, or `--reference-tick=30`.
5. For historical comparisons, `git worktree add --detach ../inferno-reference 1620941` creates a separate checkout with the playable Blender original and its seeded reference script.

Original artwork, font and soundtrack credits are in [CREDITS.txt](CREDITS.txt).
