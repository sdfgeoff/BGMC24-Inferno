# Inferno

Fly a procedurally assembled tunnel, manage shields and boost, and survive as the speed rises. Linux and WebGL2 share a Rust simulation, renderer and GLSL shaders. Blender supplies the artwork.

## Run and build

Install stable Rust through rustup, Python 3, and the Linux OpenAL Soft runtime (`libopenal.so.1`). The native window uses X11 and OpenGL. Edit source art and audio in `artwork/`. The exporter writes runtime files to `generated/`; these are committed so Cargo builds work without Blender or Pillow. Cargo puts its own build products in `target/`.

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
rustup component add --toolchain stable clippy rustfmt
rustup run stable cargo run --locked
tools/check.sh
tools/build.sh
python3 -m http.server 8000 --directory dist/web
```

Run `dist/linux/inferno` or open `http://localhost:8000` in a WebGL2 browser. Click or press Enter to start. Steer with the mouse or arrow keys. Hold left mouse or Space for boost, right mouse or left Shift for time warp. Escape opens Options.

In the options menu, click **Haze** to toggle atmospheric scattering (on by default). Haze uses a fixed density and the same fixture attenuation as surfaces. Turning it off skips the scattering calculation. Parent Blender Area or Point light objects to a tile root or one of its descendants. The exporter reads their positions, RGB colours, power and exposure, including colour temperature when enabled. The runtime uses the nearest 32 fixtures within 100 units of the camera as point lights. Surface lighting uses softened inverse-square attenuation with a smooth cutoff whose radius scales with the square root of peak RGB power. A 30 W white fixture reaches about 16 units. Marker materials control the visible glow of a surface independently. Their diffuse and specular response is evaluated per pixel; haze is an optional camera-ray approximation. Only the headlamp currently casts shadows.

The score screen displays the level seed. With the same build and seed, the tile at each step depends only on the step number and the exit slots chosen at forks. Audio and visual effects have their own state. Changing the tile catalog or its ordering can change an existing seed’s course.

## Original tileset on GitHub Pages

Pushes to `experiment/realtime-fixtures` build and deploy the browser game with
the 13 original Blender tiles. To reproduce the Pages artifact locally, run
`tools/build.sh --web-original` and serve `dist/web-original/`. The normal build
includes the complete catalog. Exporting the Blender track regenerates both
catalogs and their matching material libraries.

## Edit and export artwork

Edit all three scenes in **Blender 5.3**. The materials use shader nodes. Keep the scene files together with the adjacent `artwork/textures/` directory so Blender can resolve the relative image and font paths.

1. **Track.** In `track.blend`, duplicate an existing tile root **and its children**. Use the Blender object name as the tile identifier. The unparented root named `STARTROOM` begins each run. Other unparented objects with an `interface` property are selectable tiles. The exporter ignores old `tile_index` properties. The root origin is the entry frame. Each exit is a child mesh with one convex face in its local XZ plane. Local +Y points forward. Give each exit a stable integer `exit_slot` starting at zero and turn off rendering for the marker. A fork can have multiple exits. Set the Blender custom property `interface` on both objects to the matching profile name: `square_2m`, `flathex`, `coolant_gallery`, `turbine_deck`, `machine_bay`, or `machine_return`. Additional lowercase names with digits and underscores can be authored in Blender. Each exit needs at least one selectable tile with a matching entry. The exporter triangulates n-gons on a temporary mesh copy. The turbine hall has entry and exit pieces with seeded pump and impeller bays in between. To reuse the striped portal, append the collection asset `Caution arch 4m` from `track.blend`, make any instance real and parent the mesh under the tile. Track materials follow their Blender shader connections (see below). A mesh child with the boolean custom object property `GROUND` enabled participates in flight auto-leveling. Matching choices are ordered by object name, so rearranging objects in Blender keeps seeded choices stable. Renaming, adding, or removing candidates can change a course.
2. **Cockpit.** Edit the named HUD meshes, vertex colors, UVs and the font on `DistanceText` in `hud.blend`. The exporter writes the visible shapes and printable ASCII glyphs with their advances. Runtime placement and animation live in `src/cockpit.rs`.
3. **Menu.** Edit the panel, logo, light and camera in `menu.blend`. Dynamic labels live in `src/menu.rs`. The exporter writes the camera, point light, and material-grouped panel and lettering triangles to `generated/menu.bin`. The renderer draws the opaque mesh surfaces at display resolution with the noise, normal and caution textures. The surrounding scene shows through wherever there is no menu geometry.

**Track materials.** Assign a material to the faces and connect a Principled BSDF to Material Output. Base Color and Emission Color each accept a constant or an Image Texture. Connect a normal texture through a tangent-space Normal Map node and set the image to Non-Color. Emission Strength, normal Strength, Roughness and Metallic accept numeric values. The game uses its own real-time lighting and approximates the glossy response.

Use flat, repeating, linearly filtered images, packed or linked. Each texture can use the render UV or an explicit UV Map node, with up to two UV sets per surface. If a named UV is missing on a mesh with just one layer, the exporter warns and uses that layer. Unsupported connections stop the export with the material name. After saving the scene, run `python3 tools/export_assets.py track` and rebuild. New image names and material names need no code edits.

4. **Textures and audio.** Edit the JPEGs in `artwork/textures/`. The RGBA8 panel and enamel PNGs in that directory are shared directly by Blender and Rust. Texture export produces the PNGs embedded by Rust. Audio is embedded directly from `artwork/audio/`.

Install Pillow for the system Python. All scene exports use the same Blender executable, selected from PATH or specified by `BLENDER`. To reproduce the committed exports, use Blender 5.3.0. The exporter runs headlessly.

```sh
python3 tools/export_assets.py track           # Blender 5.x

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
