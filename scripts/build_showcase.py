#!/usr/bin/env python3
"""Rebuild the documentation gallery from real viewer output, never mock scenes.

Requires Pillow and pyte only for development. Text captures use the recorder's
geometric glyphs, with a system font for UI symbols absent from that font.
No desktop automation or installed ProteinView font is needed.
"""

import argparse
import codecs
import fcntl
import json
import os
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time
from pathlib import Path

import pyte
from PIL import Image, ImageColor, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
BACKGROUND = (16, 24, 32)
ANSI = dict(
    zip(
        (
            "black",
            "red",
            "green",
            "brown",
            "blue",
            "magenta",
            "cyan",
            "white",
            "brightblack",
            "brightred",
            "brightgreen",
            "brightbrown",
            "brightblue",
            "brightmagenta",
            "brightcyan",
            "brightwhite",
        ),
        (
            "#000000",
            "#cd0000",
            "#00cd00",
            "#cdcd00",
            "#0000ee",
            "#cd00cd",
            "#00cdcd",
            "#e5e5e5",
            "#7f7f7f",
            "#ff0000",
            "#00ff00",
            "#ffff00",
            "#5c5cff",
            "#ff00ff",
            "#00ffff",
            "#ffffff",
        ),
    )
)


def rgb(value, default):
    if value == "default":
        return default
    return ImageColor.getrgb(ANSI.get(value, "#" + value))


def glyphs():
    data = (ROOT / "assets/fonts/record-glyphs.bin").read_bytes()
    assert data[:8] == b"PVGF\x01\x08\x10\x00"
    atlas = {
        chr(int.from_bytes(data[i : i + 4], "little")): data[i + 4 : i + 20]
        for i in range(8, len(data), 20)
    }
    # Desktop terminals use font fallback for box drawing and non-ASCII labels.
    # Reproduce that fallback for the UI; molecular subcells stay pixel-exact.
    for name in (
        "/System/Library/Fonts/SFNSMono.ttf",
        "DejaVuSansMono.ttf",
    ):
        try:
            fallback = ImageFont.truetype(name, 13)
            break
        except OSError:
            continue
    else:
        fallback = ImageFont.load_default(size=13)
    for char in [*(chr(i) for i in range(0x2500, 0x2580)), "Å", "α", "β", "→"]:
        if not any(atlas.get(char, b"")):
            tile = Image.new("1", (8, 16))
            draw = ImageDraw.Draw(tile)
            draw.text((0, 0), char, font=fallback, fill=1, stroke_width=0)
            atlas[char] = bytes(
                sum(1 << x for x in range(8) if tile.getpixel((x, y)))
                for y in range(16)
            )
    return atlas


class TerminalCapture:
    """Drive the real application in a fixed-size PTY and decode its ANSI output."""

    def __init__(
        self,
        binary,
        structure,
        render,
        mode="cartoon",
        color="chain",
        python="python3",
        columns=160,
        rows=50,
        extra=(),
    ):
        self.temporary = tempfile.TemporaryDirectory(prefix="proteinview-gallery-")
        self.master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
        self.screen = pyte.Screen(columns, rows)
        self.stream = pyte.Stream(self.screen)
        self.decoder = codecs.getincrementaldecoder("utf8")()
        self.process = subprocess.Popen(
            [
                str(binary),
                str(ROOT / "examples" / structure),
                "--render",
                render,
                "--mode",
                mode,
                "--color",
                color,
                "--python",
                python,
                "--truecolor",
                "--materials",
                str(Path(self.temporary.name) / "materials.json"),
                "--export-dir",
                self.temporary.name,
                *extra,
            ],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            start_new_session=True,
            env=dict(
                os.environ, TERM="xterm-256color", NO_COLOR="", PYTHONWARNINGS="ignore"
            ),
        )
        os.close(slave)
        self.wait("│ Chain")

    def pump(self, duration=0.2):
        deadline = time.monotonic() + duration
        while time.monotonic() < deadline:
            if select.select(
                [self.master], [], [], min(0.03, max(0, deadline - time.monotonic()))
            )[0]:
                try:
                    data = os.read(self.master, 1 << 20)
                except OSError:
                    return
                self.stream.feed(self.decoder.decode(data))

    def wait(self, text, timeout=30):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            self.pump()
            if text in "\n".join(self.screen.display):
                return
            if self.process.poll() is not None:
                break
        raise RuntimeError(
            f"Viewer did not display {text!r}:\n" + "\n".join(self.screen.display)
        )

    def send(self, text):
        os.write(self.master, text.encode())
        self.pump(0.4)

    def image(self, atlas):
        image = Image.new(
            "RGB", (self.screen.columns * 8, self.screen.lines * 16), BACKGROUND
        )
        pixels = image.load()
        for y in range(self.screen.lines):
            for x in range(self.screen.columns):
                cell = self.screen.buffer[y][x]
                fg, bg = rgb(cell.fg, (229, 229, 229)), rgb(cell.bg, BACKGROUND)
                if cell.reverse:
                    fg, bg = bg, fg
                mask = atlas.get(cell.data, atlas["?"])
                for dy, bits in enumerate(mask):
                    for dx in range(8):
                        pixels[x * 8 + dx, y * 16 + dy] = fg if bits & (1 << dx) else bg
        return image

    def close(self):
        try:
            if self.process.poll() is None:
                self.send("\x1b")
                self.send("q")
                self.process.wait(timeout=5)
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait()
            os.close(self.master)
            self.temporary.cleanup()


def snapshot(binary, output, structure, *options):
    subprocess.run(
        [
            str(binary),
            str(ROOT / "examples" / structure),
            "--snapshot",
            str(output),
            "--snapshot-width",
            "1280",
            "--snapshot-height",
            "900",
            *options,
        ],
        check=True,
        capture_output=True,
    )


def contact_sheet(images, output, columns=3):
    width, height, caption = 640, 400, 40
    canvas = Image.new(
        "RGB",
        (
            columns * width,
            ((len(images) + columns - 1) // columns) * (height + caption),
        ),
        BACKGROUND,
    )
    draw = ImageDraw.Draw(canvas)
    font = ImageFont.truetype(
        str(ROOT / "assets/fonts/ProteinViewGeometry-Regular.ttf"), 21
    )
    for i, (name, path) in enumerate(images):
        image = Image.open(path).convert("RGB")
        image.thumbnail((width, height), Image.Resampling.LANCZOS)
        x, y = (i % columns) * width, (i // columns) * (height + caption)
        canvas.paste(
            image, (x + (width - image.width) // 2, y + (height - image.height) // 2)
        )
        draw.text((x + 20, y + height + 8), name, font=font, fill=(216, 230, 240))
    canvas.save(output, optimize=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release/proteinview"
    )
    parser.add_argument(
        "--python",
        default="python3",
        help="Python with MDAnalysis for selection-menu capture",
    )
    parser.add_argument("--output", type=Path, default=ROOT / "assets/showcase")
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    atlas = glyphs()
    manifest = []
    render_images = []
    for render in ("braille", "octant", "blocks", "ascii", "halfblock"):
        session = TerminalCapture(args.binary, "4HHB.pdb", render, python=args.python)
        try:
            session.send("lllljj")
            full = session.image(atlas)
            path = args.output / (render + ".png")
            # Crop the viewport only; the hero below preserves the complete UI.
            full.crop((0, 16, full.width, full.height - 64)).save(path, optimize=True)
            render_images.append(
                (
                    "HD (Braille alias)"
                    if render == "halfblock"
                    else render.upper()
                    if render == "ascii"
                    else render.title(),
                    path,
                )
            )
            if render == "braille":
                full.save(args.output / "terminal.png", optimize=True)
            manifest.append(
                {
                    "file": path.name,
                    "structure": "4HHB.pdb",
                    "render": render,
                    "representation": "cartoon",
                    "color": "chain",
                    "camera_keys": "lllljj",
                    "capture": "real PTY; bundled molecular glyphs and system UI fallback",
                }
            )
        finally:
            session.close()
    pixel = args.output / "pixels.png"
    snapshot(args.binary, pixel, "4HHB.pdb", "--color", "chain")
    # Composite only for the gallery. Keep source PNG alpha in separate exports.
    rgba = Image.open(pixel)
    background = Image.new("RGBA", rgba.size, BACKGROUND + (255,))
    background.alpha_composite(rgba)
    background.convert("RGB").save(pixel, optimize=True)
    render_images.append(("Pixels / PNG export", pixel))
    contact_sheet(render_images, args.output / "renderers.png")

    for mode in ("cartoon", "backbone", "wireframe", "surface"):
        session = TerminalCapture(
            args.binary,
            "1UBQ.pdb",
            "braille",
            mode=mode,
            color="structure",
            python=args.python,
        )
        try:
            session.send("lllljj")
            frame = session.image(atlas)
            frame.crop((0, 16, frame.width, frame.height - 64)).save(
                args.output / (mode + ".png"), optimize=True
            )
        finally:
            session.close()
    contact_sheet(
        [
            (name.title(), args.output / (name + ".png"))
            for name in ("cartoon", "backbone", "wireframe", "surface")
        ],
        args.output / "representations.png",
    )

    for name, structure, keys, text in (
        ("colours", "4HHB.pdb", "E", "Colours - live preview"),
        ("selections", "4HHB.pdb", "G", "Species and atom selection"),
        ("help", "1UBQ.pdb", "?", "grouped by task"),
        ("periodic-box", "1UBQ.pdb", "BO", "box:on"),
        ("interactions", "1ZVH.cif", "fI", "Interface"),
    ):
        session = TerminalCapture(
            args.binary,
            structure,
            "braille",
            mode="wireframe" if name == "interactions" else "cartoon",
            python=args.python,
        )
        try:
            session.send(keys)
            session.wait(text)
            session.pump(1)
            session.image(atlas).save(args.output / (name + ".png"), optimize=True)
            manifest.append(
                {
                    "file": name + ".png",
                    "structure": structure,
                    "keys": keys,
                    "capture": "real PTY; bundled molecular glyphs and system UI fallback",
                }
            )
        finally:
            session.close()
    for name, structure, options in (
        ("nucleosome", "1AOI.pdb", ["--color", "chain"]),
        ("plddt", "AF3_TNFa.pdb", ["--color", "plddt"]),
        ("transparent", "1UBQ.pdb", ["--snapshot-transparent"]),
        (
            "surface-pixels",
            "1UBQ.pdb",
            [
                "--mode",
                "surface",
                "--surface-spacing",
                "1.25",
                "--surface-opacity",
                "0.25",
                "--snapshot-transparent",
            ],
        ),
    ):
        snapshot(args.binary, args.output / (name + ".png"), structure, *options)
        manifest.append(
            {
                "file": name + ".png",
                "structure": structure,
                "options": options,
                "capture": "headless FullHD PNG",
            }
        )
    session = TerminalCapture(args.binary, "1UBQ.pdb", "braille", python=args.python)
    try:
        session.send("T")
        session.wait("Representation layers")
        session.pump(1.5)
        session.send("nprotein")
        session.send("\x1b[B\x1b[D\x1b[D\x1b[D\x1b[A\x1b[A")
        session.send("Envelope\r")
        session.wait("Envelope | Surface")
        session.send("nresid 40:45\x1b[A")
        session.send("Binding site")
        session.send("\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x15FF6B35\r")
        session.wait("Binding site | Sidechains + CA")
        session.image(atlas).save(args.output / "layers.png", optimize=True)
        session.send("\x1b")
        target = args.output / "layered.png"
        target.unlink(missing_ok=True)
        session.send("H")
        session.wait("High-resolution screenshot")
        session.send(str(target.resolve()) + "\r")
        session.wait("Saved ")
        manifest.extend(
            [
                {
                    "file": "layers.png",
                    "structure": "1UBQ.pdb",
                    "capture": "real PTY; bundled molecular glyphs and system UI fallback",
                },
                {
                    "file": "layered.png",
                    "structure": "1UBQ.pdb",
                    "capture": "H smooth-render screenshot",
                    "layers": [
                        {"selection": "protein", "style": "Surface", "opacity": 0.35},
                        {
                            "selection": "resid 40:45",
                            "style": "Sidechains + CA",
                            "colour": "FF6B35",
                        },
                    ],
                },
            ]
        )
    finally:
        session.close()
    session = TerminalCapture(
        args.binary, "1UBQ.pdb", "braille", python=args.python, columns=120, rows=40
    )
    try:
        (args.output / "rotation.gif").unlink(missing_ok=True)
        session.send("YV")
        session.wait("Recording options")
        session.send("\r")
        session.wait("REC")
        session.pump(2)
        session.send("V")
        session.wait("Save recording")
        session.send(str((args.output / "rotation.gif").resolve()) + "\r")
        session.wait("Saved ")
    finally:
        session.close()
    # Show both screenshot appearances from one frozen camera, then a smooth
    # recording while the on-screen view remains Braille.
    session = TerminalCapture(args.binary, "1UBQ.pdb", "braille", python=args.python)
    try:
        for style in ("viewport", "pixels"):
            target = args.output / ("export-" + style + ".png")
            target.unlink(missing_ok=True)
            session.send("H")
            session.send("\x12")
            session.wait(
                "Appearance: "
                + {"viewport": "terminal view", "pixels": "smooth render"}[style]
            )
            session.send(str(target.resolve()) + "\r")
            session.wait("Saved ")
            session.send("\x1b")
        target = args.output / "pixel-recording.gif"
        target.unlink(missing_ok=True)
        session.send("WYV")
        session.wait("Recording options")
        session.send("\r")
        session.wait("REC")
        session.pump(2)
        session.send("V")
        session.wait("Save recording")
        session.send(str(target.resolve()) + "\r")
        session.wait("Saved ")
    finally:
        session.close()
    contact_sheet(
        [
            ("Viewport / text cells", args.output / "export-viewport.png"),
            ("Pixel renderer", args.output / "export-pixels.png"),
        ],
        args.output / "export-styles.png",
        columns=2,
    )
    manifest.extend(
        [
            {
                "file": "surface.png",
                "structure": "1UBQ.pdb",
                "render": "braille",
                "representation": "surface",
                "color": "structure",
                "camera_keys": "lllljj",
                "surface_spacing": 2,
                "surface_opacity": 0.35,
                "capture": "real PTY; bundled molecular glyphs and system UI fallback",
            },
            {
                "file": "rotation.gif",
                "structure": "1UBQ.pdb",
                "appearance": "terminal view",
                "render": "braille",
                "capture": "viewer recorder",
            },
            {
                "file": "pixel-recording.gif",
                "structure": "1UBQ.pdb",
                "appearance": "smooth render",
                "capture": "viewer recorder; filename retained for existing links",
            },
            {
                "file": "export-viewport.png",
                "structure": "1UBQ.pdb",
                "appearance": "terminal view",
                "capture": "H screenshot menu",
            },
            {
                "file": "export-pixels.png",
                "structure": "1UBQ.pdb",
                "appearance": "smooth render",
                "capture": "H screenshot menu",
            },
        ]
    )
    (args.output / "manifest.json").write_text(
        json.dumps(
            {
                "version": subprocess.check_output(
                    [str(args.binary), "--version"], text=True
                ).strip(),
                "captures": manifest,
            },
            indent=2,
        )
        + "\n"
    )
    print(f"Generated gallery in {args.output}")


if __name__ == "__main__":
    main()
