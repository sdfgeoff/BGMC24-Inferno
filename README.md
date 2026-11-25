# Inferno

Fly a procedurally assembled tunnel, manage shields and boost, and survive as the speed rises. This Rust port uses miniquad for the window, input and graphics, OpenAL Soft and Web Audio for sound, and a shared fixed-step simulation on Linux and WebAssembly.

## Play

1. **Linux** — run `./inferno` from the extracted Linux package. The executable includes its assets. It uses OpenGL, X11 and libopenal.so.1 on the tested machine.
2. **Browser** — extract the web package and run `python3 -m http.server 8000` from its directory. Open `http://localhost:8000` in a browser with WebGL2 and a keyboard or mouse.
3. Click or press Enter to start. Steer with the mouse or arrow keys. Hold the left mouse button or Space to boost, and the right mouse button or left Shift for time warp. Escape pauses and opens settings. The game saves settings and the best score locally.

## Build

Install stable Rust with rustup, Python 3 and the Linux OpenAL Soft runtime. From the repository root run:

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
tools/build.sh
rustup run stable cargo test --locked
```

The packages are written to `dist/linux/` and `dist/web/`. Serve the web directory as static files. The JavaScript adapters are copied from the crate versions pinned in Cargo.lock.

## Original artwork and gameplay

The original Blender game, scripts, textures, font and sound files are in `Game/`. The port uses the original start room and twelve tile meshes, their UVs and connector transforms. Rust handles tile selection, flight, triangle collision, shields, time warp, boost, scoring and achievements. The HUD meshes, resource arcs and font glyphs come from the original HUD scene. The port runs the original fullscreen filter with WebGL-compatible bindings. The tunnel material and shadow passes follow captures of Blender Player’s runtime GLSL. Collision response uses a sphere against the authored tunnel triangles.

## Compare with Blender Player

1. Run `python3 tools/reference.py .work/reference` in the checkout. Launch the printed command with Blender Player 2.79b. The isolated game copy writes seed-42 flight telemetry and four screenshots into that directory.
2. Run `dist/linux/inferno --reference-run` and press Enter for the same steering sequence. Use `--reference-tick=30` to freeze a frame. For boost and time warp, pass `--drives` to the Python script and `--reference-drives` to the port.
3. Run `rustup run stable cargo test --locked` for the recorded position, speed, boost and time-warp checkpoints. Repeated wall contacts can accumulate differences from Bullet. The random streaks and impact sounds can also differ between runs.

The exported assets are checked in. With Blender 2.79b run `blender -b -noaudio -y Game/Data/Game/Game.blend -P tools/export_tiles.py` and `blender -b -noaudio -y Game/Data/Game/HUD.blend -P tools/export_hud.py`. Run `python3 tools/atlas.py` with Pillow installed for the textures.

See [the original credits and licensing notes](Game/README.txt), including the author's note about redistribution of the music.
