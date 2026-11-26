#!/usr/bin/env python3
"""Build embedded assets from editable Blender scenes and source textures."""

import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
TEXTURES = ROOT / "artwork/textures"
SCENES = ROOT / "artwork/blender"
TARGETS = ("track", "hud", "menu", "textures")


def export_textures(output):
    for target, source in (
        ("surface", "noise"),
        ("bump", "noisenormal"),
        ("lamps", "lights"),
        ("caution", "caution"),
        ("graph", "graph"),
        ("noise", "noise"),
    ):
        with Image.open(TEXTURES / (source + ".jpg")) as image:
            pixels = image.convert("RGBA")
            if target in ("graph", "noise"):
                pixels = pixels.resize((256, 256))
            pixels.save(output / (target + ".png"))


def export_scene(target, blender, stage):
    script = {
        "track": "export_tiles.py",
        "hud": "export_hud.py",
        "menu": "export_menu.py",
    }[target]
    env = dict(os.environ, TMPDIR=str(stage))
    subprocess.run(
        [
            blender,
            "-b",
            "-noaudio",
            str(SCENES / (target + ".blend")),
            "--python-exit-code",
            "1",
            "-P",
            str(ROOT / "tools" / script),
        ],
        cwd=stage,
        env=env,
        check=True,
    )

    if target == "menu":
        # Store pixels only. Blender embeds the render time and machine paths.
        path = stage / "assets/options.png"
        with Image.open(path) as rendered:
            overlay = rendered.convert("RGBA")
        overlay.info.clear()
        overlay.save(path)


def executable(name):
    found = shutil.which(name)
    if not found:
        raise SystemExit("Could not find executable: " + name)
    return str(Path(found).resolve())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("targets", nargs="*", metavar="TARGET", help=", ".join(TARGETS))
    parser.add_argument("--blender", default=os.getenv("BLENDER", "blender"))
    parser.add_argument(
        "--check",
        action="store_true",
        help="compare with committed exports without updating",
    )
    args = parser.parse_args()
    targets = args.targets or TARGETS
    if set(targets) - set(TARGETS):
        parser.error("valid targets are " + ", ".join(TARGETS))
    if set(targets) - {"textures"}:
        blender = executable(args.blender)
        version = subprocess.check_output(
            [blender, "--version"], text=True
        ).splitlines()[0]
        if not version.startswith("Blender 5."):
            parser.error("scene export requires Blender 5.x; found " + version)
    work = ROOT / ".work"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="export-", dir=work) as staging:
        stage = Path(staging)
        output = stage / "assets"
        output.mkdir()
        for target in targets:
            if target == "textures":
                export_textures(output)
            else:
                export_scene(target, blender, stage)
        changed = []
        for path in sorted(output.iterdir()):
            dest = ROOT / "assets" / path.name
            if dest.exists() and path.read_bytes() == dest.read_bytes():
                continue
            changed.append(path.name)
            if not args.check:
                path.replace(dest)
        if changed and args.check:
            raise SystemExit("Regenerate these assets: " + ", ".join(changed))
        print("Updated " + ", ".join(changed) if changed else "Assets are up to date.")


if __name__ == "__main__":
    main()
