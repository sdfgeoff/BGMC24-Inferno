#!/usr/bin/env python3
"""Build embedded assets from editable Blender scenes and source textures."""

import argparse
import io
import json
import struct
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


def export_scene(target, blender, stage, original=False):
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
            *(["--", "--original-tiles"] if original else []),
        ],
        cwd=stage,
        env=env,
        check=True,
    )

    if target == "track":
        images, materials = json.loads((stage / "track-materials.json").read_text())
        with (stage / "generated/track_materials.bin").open("wb") as out:
            out.write(struct.pack("<I", len(images)))
            for path in images:
                with Image.open(path) as image:
                    png = io.BytesIO()
                    image.convert("RGBA").save(png, format="PNG")
                out.write(struct.pack("<I", png.tell()))
                out.write(png.getbuffer())
            out.write(struct.pack("<I", len(materials)))
            for textures, params in materials:
                out.write(struct.pack("<3i16f", *textures, *params))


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
        output = stage / "generated"
        output.mkdir()
        for target in targets:
            if target == "textures":
                export_textures(output)
            else:
                export_scene(target, blender, stage)
        if "track" in targets:
            classic = stage / "original-export"
            (classic / "generated").mkdir(parents=True)
            export_scene("track", blender, classic, original=True)
            (classic / "generated").rename(output / "original")
        changed = []
        for path in sorted(output.rglob("*")):
            if path.is_dir():
                continue
            relative = path.relative_to(output)
            dest = ROOT / "generated" / relative
            if dest.exists() and path.read_bytes() == dest.read_bytes():
                continue
            changed.append(str(relative))
            if not args.check:
                dest.parent.mkdir(parents=True, exist_ok=True)
                path.replace(dest)
        if changed and args.check:
            raise SystemExit("Regenerate these assets: " + ", ".join(changed))
        print("Updated " + ", ".join(changed) if changed else "Assets are up to date.")


if __name__ == "__main__":
    main()
