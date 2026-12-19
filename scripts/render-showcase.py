"""Render the RustBuddy settings tour and encode the looping README GIF."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

try:
    from PIL import Image, ImageDraw
except ImportError:
    raise SystemExit("Install Pillow with: python -m pip install Pillow==12.2.0")


ROOT = Path(__file__).resolve().parents[1]
TRANSPARENT = 255


def record(directory, language):
    subprocess.run(
        [
            "cargo", "test", "--locked", "--bin", "rustbuddy", "--",
            "--ignored", "--exact", "app::showcase::record",
        ],
        cwd=ROOT,
        env=dict(os.environ, RUSTBUDDY_SHOWCASE_DIR=str(directory),
                 RUSTBUDDY_PREVIEW_LANGUAGE=language),
        check=True,
    )
    durations = json.loads((directory / "durations.json").read_text(encoding="utf-8"))
    paths = [directory / f"frame-{index}.png" for index in range(len(durations))]
    if len(paths) < 2 or set(paths) != set(directory.glob("frame-*.png")):
        raise ValueError("Missing or unexpected showcase frames")
    return paths, durations


def encode(paths, durations, output):
    # Sample actual UI colours across the tour so static areas never flicker.
    with Image.open(paths[0]) as first:
        width, height = first.size
    sw, sh = width // 4, height // 4
    samples = Image.new("RGB", (sw, sh * len(paths)))
    for index, path in enumerate(paths):
        with Image.open(path) as image:
            if image.size != (width, height):
                raise ValueError(f"Inconsistent frame size in {path.name}")
            samples.paste(image.resize((sw, sh), Image.Resampling.NEAREST), (0, index * sh))
    palette = samples.quantize(colors=TRANSPARENT)
    corners = Image.new("L", (width, height), 255)
    ImageDraw.Draw(corners).rounded_rectangle((0, 0, width - 1, height - 1), radius=9, fill=0)

    frames = []
    for path in paths:
        with Image.open(path) as image:
            frame = image.convert("RGB").quantize(palette=palette, dither=Image.Dither.NONE)
        frame.paste(TRANSPARENT, mask=corners)
        frames.append(frame)
    frames[0].save(
        output, save_all=True, append_images=frames[1:], loop=0, duration=durations,
        transparency=TRANSPARENT, background=TRANSPARENT, disposal=1, optimize=True,
    )
    with Image.open(output) as gif:
        if gif.n_frames != len(paths) or gif.info.get("loop") != 0:
            raise ValueError("Incomplete GIF or missing loop")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "doc/resource/showcase.gif")
    parser.add_argument(
        "--language", default="en-GB",
        choices=sorted(p.stem for p in (ROOT / "resources/locales").glob("*.toml")),
        help="RustBuddy interface language (default: English, %(default)s)",
    )
    args = parser.parse_args()
    output = args.output.resolve()
    if output.suffix.lower() != ".gif":
        parser.error("--output must end in .gif")
    try:
        output.parent.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=output.parent, prefix="showcase-") as directory:
            work = Path(directory)
            paths, durations = record(work, args.language)
            temporary = work / "showcase.gif"
            encode(paths, durations, temporary)
            temporary.replace(output)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Showcase rendering failed: {error}\n")
    print(f"Wrote {output} ({len(paths)} frames, {sum(durations) / 1000:g} s)")


if __name__ == "__main__":
    main()
