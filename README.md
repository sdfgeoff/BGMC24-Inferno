# Inferno

Fly a procedurally assembled tunnel, manage shields and boost, and survive as the speed rises. This Rust port uses miniquad for the window, input and graphics, quad-snd for audio, and a shared fixed-step simulation on Linux and WebAssembly.

## Play

1. **Linux** — run `./inferno` from the extracted Linux package. The executable includes its assets. It uses OpenGL, X11 and ALSA on the tested machine.
2. **Browser** — extract the web package and run `python3 -m http.server 8000` from its directory. Open `http://localhost:8000` in a browser with WebGL2 and a keyboard or mouse.
3. Click or press Enter to start. Steer with the mouse or arrow keys. Hold the left mouse button or Space to boost, and the right mouse button or left Shift for time warp. Escape pauses and opens settings. The game saves settings and the best score locally.

## Build

Install stable Rust with rustup, Python 3 and the Linux ALSA development files. From the repository root run:

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
tools/build.sh
rustup run stable cargo test --locked
```

The packages are written to `dist/linux/` and `dist/web/`. Serve the web directory as static files. The JavaScript adapters are copied from the crate versions pinned in Cargo.lock.

## Original artwork and gameplay

The original Blender game, scripts, textures, font and sound files are in `Game/`. The port uses the original start room and twelve tile meshes, their UVs and connector transforms. Rust handles tile selection, flight, triangle collision, shields, time warp, boost, scoring and achievements. The materials, fullscreen effects, menus and HUD were recreated. Collision response and lighting differ from the Blender implementation.

The exported assets are checked in. To regenerate them from the repository root, run Blender **2.79b** with `-b -noaudio -y Game/Data/Game/Game.blend -P tools/export_tiles.py`, then run `python3 tools/atlas.py` with Pillow installed.

See [the original credits and licensing notes](Game/README.txt), including the author's note about redistribution of the music.
