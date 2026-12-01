#!/usr/bin/env python3
"""Rebuild the documentation gallery from real viewer output, never mock scenes.

Requires Pillow and pyte only for development. Text captures use the bundled FineDots TTF at exact cell pitch,
with a system font for UI symbols absent from that font.
No desktop automation or installed TrajCLI font is needed.
"""

import argparse
import codecs
import fcntl
import hashlib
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
from PIL import Image, ImageChops, ImageColor, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
BACKGROUND = (18, 18, 18)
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


CELL_WIDTH, CELL_HEIGHT = 12, 24


class GlyphAtlas(dict):
    """Rasterize the actual bundled font at exact cell pitch, with UI fallback."""

    def __init__(self, bundled=True):
        super().__init__()
        self.bundled = bundled
        self.font = ImageFont.truetype(str(ROOT / 'assets/fonts/TrajCLIGeometryFineDots-Regular.ttf'), 20)
        for name in ('/System/Library/Fonts/Menlo.ttc', 'DejaVuSansMono.ttf'):
            try:
                self.fallback = ImageFont.truetype(name, 20)
                break
            except OSError:
                continue
        else:
            self.fallback = ImageFont.load_default(size=20)
        self.description = ('bundled FineDots TTF' if bundled else
                            'system monospace font ' + Path(getattr(self.fallback, 'path', 'default')).name)
        self.braille = self.font
        if not bundled:
            for name, size in (('/System/Library/Fonts/Apple Braille.ttf', 20),
                               ('/System/Library/Fonts/Apple Symbols.ttf', 17),
                               ('DejaVuSansMono.ttf', 20)):
                try:
                    font = ImageFont.truetype(name, size)
                    if bytes(font.getmask('⠁')) != bytes(font.getmask('⣿')):
                        self.braille = font
                        self.description += f'; Braille fallback {Path(name).name} at {size}px'
                        break
                except OSError:
                    continue
            else:
                raise RuntimeError('A font with Braille glyphs is required for terminal captures')
        data = (ROOT / 'assets/fonts/record-glyphs.bin').read_bytes()
        assert data[:8] == b'PVGF\x01\x08\x10\x00'
        self.base = {chr(int.from_bytes(data[i:i+4], 'little')) for i in range(8, len(data), 20)}

    def __missing__(self, char):
        if len(char) == 1 and 0x2800 <= ord(char) <= 0x28FF:
            font = self.braille
        else:
            font = self.font if self.bundled and (char in self.base or (len(char) == 1 and 0xF0000 <= ord(char) < 0xF8000)) else self.fallback
        tile = Image.new('L', (CELL_WIDTH, CELL_HEIGHT))
        ImageDraw.Draw(tile).text((0, 18), char, font=font, fill=255, anchor='ls')
        self[char] = tile
        return tile


def glyphs(bundled=True):
    return GlyphAtlas(bundled)


class TerminalCapture:
    """Drive the real application in a fixed-size PTY and decode its ANSI output."""

    def __init__(
        self,
        binary,
        structure,
        render,
        mode="newcartoon",
        color="chain",
        python="python3",
        columns=160,
        rows=50,
        extra=(),
    ):
        self.temporary = tempfile.TemporaryDirectory(prefix="trajcli-gallery-")
        self.master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
        self.screen = pyte.Screen(columns, rows)
        self.stream = pyte.Stream(self.screen)
        self.decoder = codecs.getincrementaldecoder("utf8")()
        self.history = []
        self.pending = ""
        self.command = [
                str(binary),
                "--no-tutorial",
                *([str(ROOT / "examples" / structure)] if structure else []),
                "--render",
                render,
                "--mode",
                mode,
                "--color",
                color,
                "--python",
                python,
                "--truecolor",
                "--keyboard-layout",
                "english",
                "--materials",
                str(Path(self.temporary.name) / "materials.json"),
                "--export-dir",
                self.temporary.name,
                *extra,
            ]
        env = dict(os.environ, TERM="xterm-256color", PYTHONWARNINGS="ignore")
        env.pop("NO_COLOR", None)
        # Never read/write the user's keyboard, backup or material preferences.
        for name in ("CONFIG", "STATE", "CACHE"):
            env[f"XDG_{name}_HOME"] = str(Path(self.temporary.name) / name.lower())
        self.process = subprocess.Popen(
            self.command,
            stdin=slave,
            stdout=slave,
            stderr=slave,
            start_new_session=True,
            cwd=self.temporary.name,
            env=env,
        )
        os.close(slave)
        try:
            self.wait("Ctrl+O:open")
        except Exception:
            self.close()
            raise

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
                self.pending += self.decoder.decode(data)
                # Pyte does not consume Kitty APC probes. Real terminals hide
                # these protocol queries; do likewise without altering cells.
                while self.pending:
                    start = self.pending.find("\x1b_")
                    if start < 0:
                        if self.pending.endswith("\x1b"):
                            self.stream.feed(self.pending[:-1])
                            self.pending = "\x1b"
                        else:
                            self.stream.feed(self.pending)
                            self.pending = ""
                        break
                    self.stream.feed(self.pending[:start])
                    self.pending = self.pending[start:]
                    end = self.pending.find("\x1b\\", 2)
                    if end < 0:
                        break
                    self.pending = self.pending[end + 2:]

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
        self.history.append(text)
        os.write(self.master, text.encode())
        self.pump(0.4)

    def image(self, atlas):
        image = Image.new('RGB', (self.screen.columns * CELL_WIDTH, self.screen.lines * CELL_HEIGHT), BACKGROUND)
        for y in range(self.screen.lines):
            for x in range(self.screen.columns):
                cell = self.screen.buffer[y][x]
                fg, bg = rgb(cell.fg, (229, 229, 229)), rgb(cell.bg, BACKGROUND)
                if cell.reverse:
                    fg, bg = bg, fg
                tile = Image.new('RGB', (CELL_WIDTH, CELL_HEIGHT), bg)
                tile.paste(fg, (0, 0, CELL_WIDTH, CELL_HEIGHT), atlas[cell.data])
                if cell.underscore:
                    ImageDraw.Draw(tile).line((0,20,CELL_WIDTH-1,20),fill=fg)
                image.paste(tile, (x * CELL_WIDTH, y * CELL_HEIGHT))
        return image

    def resize(self, columns, rows):
        self.screen.resize(lines=rows, columns=columns)
        fcntl.ioctl(self.master, termios.TIOCSWINSZ, struct.pack('HHHH', rows, columns, 0, 0))
        self.pump(.5)

    def close(self):
        try:
            if self.process.poll() is None:
                self.send("\x18")
                self.process.wait(timeout=5)
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait()
            os.close(self.master)
            self.temporary.cleanup()


def contact_sheet(images, output, columns=3, tight=False):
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
    font = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc" if Path("/System/Library/Fonts/Menlo.ttc").exists() else "DejaVuSansMono.ttf", 21)
    for i, (name, path) in enumerate(images):
        source = Image.open(path).convert("RGBA")
        image = Image.new("RGBA", source.size, BACKGROUND + (255,))
        image.alpha_composite(source)
        image = image.convert("RGB")
        if tight:
            box = ImageChops.difference(image, Image.new("RGB", image.size, image.getpixel((0, 0)))).getbbox()
            if box:
                x0, y0, x1, y1 = box
                pad = max(12, int(max(x1 - x0, y1 - y0) * .08))
                image = image.crop((max(0, x0 - pad), max(0, y0 - pad), min(image.width, x1 + pad), min(image.height, y1 + pad)))
        image.thumbnail((width, height), Image.Resampling.LANCZOS)
        x, y = (i % columns) * width, (i // columns) * (height + caption)
        canvas.paste(
            image, (x + (width - image.width) // 2, y + (height - image.height) // 2)
        )
        draw.text((x + 20, y + height + 8), name, font=font, fill=(216, 230, 240))
    canvas.save(output, optimize=True)


HOME = '\x1b[H'
UP, DOWN, LEFT, RIGHT, ESC, END = '\x1b[A', '\x1b[B', '\x1b[D', '\x1b[C', '\x1b', '\x1b[F'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/trajcli')
    parser.add_argument('--python', default='python3', help='Python with MDAnalysis')
    parser.add_argument('--output', type=Path, default=ROOT / 'assets/showcase')
    parser.add_argument('--section', choices=('all', 'scenes', 'menus', 'exports', 'terminal'), default='all')
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    atlas = glyphs()
    manifest_path = args.output / 'manifest.json'
    version = subprocess.check_output([str(args.binary), '--version'], text=True).strip()
    binary_sha256 = hashlib.sha256(args.binary.read_bytes()).hexdigest()
    previous = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    captures = {c['file']: dict(c, version=c.get('version', previous['version']),
                              binary_sha256=c.get('binary_sha256', previous['binary_sha256']))
                for c in previous.get('captures', [])}

    captures.pop('axis-triad.png', None)
    (args.output / 'axis-triad.png').unlink(missing_ok=True)

    def capture(name, session, viewport=False, **metadata):
        session.pump(.3)
        frame = session.image(atlas)
        if viewport:
            frame = frame.crop((CELL_WIDTH, CELL_HEIGHT, frame.width - CELL_WIDTH, frame.height - 4 * CELL_HEIGHT))
        crop = None
        if name in ('colour-picker', 'named-colours', 'colour-maps'):
            height = 29 if name == 'colour-picker' else 26
            crop = (frame.width - 76 * CELL_WIDTH, 0, frame.width, height * CELL_HEIGHT)
        elif name == 'materials':
            # Control menus are right aligned and may grow with terminal height.
            crop = (max(0, frame.width - 86 * CELL_WIDTH), 0, frame.width, (session.screen.lines - 2) * CELL_HEIGHT)
        elif name == 'layer-editor':
            crop = (frame.width - 108 * CELL_WIDTH, CELL_HEIGHT, frame.width, 40 * CELL_HEIGHT)
        if crop:
            frame = frame.crop(crop)
        frame.save(args.output / (name + '.png'), optimize=True)
        captures[name + '.png'] = dict(
            file=name + '.png', capture=f'real PTY; {atlas.description} at exact 12x24 cell pitch',
            **({'structure': Path(session.command[1]).name} if not session.command[1].startswith('-') else {}),
            options=[value.replace(str(ROOT), '<repository>').replace(session.temporary.name, '<temporary>').replace(args.python, 'python-with-MDAnalysis') for value in session.command[2:]],
            keys=[key.replace(str(ROOT), '<repository>').replace(session.temporary.name, '<temporary>') for key in session.history], cells=[session.screen.columns, session.screen.lines],
            viewport_crop=viewport, panel_crop=crop, **metadata,
        )
        print('Captured ' + name, flush=True)

    def start(structure='1UBQ.pdb', render='fine-dots', quality='high', extra=(), **kwargs):
        return TerminalCapture(args.binary, structure, render, python=args.python,
                               extra=('--quality', quality, '--no-box', *extra), **kwargs)

    def render(name, structure, *options):
        target = args.output / (name + '.png')
        target.unlink(missing_ok=True)
        with tempfile.TemporaryDirectory(prefix='trajcli-snapshot-') as temporary:
            command = [str(args.binary), str(ROOT / 'examples' / structure),
                       '--snapshot', str(target), '--snapshot-width', '1280',
                       '--snapshot-height', '900', '--quality', 'high', '--no-box',
                       '--materials', str(Path(temporary) / 'materials.json'), *options]
            env = dict(os.environ)
            for setting in ('CONFIG', 'STATE', 'CACHE'):
                env[f'XDG_{setting}_HOME'] = str(Path(temporary) / setting.lower())
            subprocess.run(command, check=True, capture_output=True, env=env)
        captures[target.name] = dict(file=target.name, structure=structure,
            options=command[4:command.index('--materials')] + list(options), capture='headless molecular pixel renderer')
        print('Rendered ' + name, flush=True)

    def layered(name, structure, specs, camera_keys=''):
        session = start(structure, columns=180, rows=54)
        try:
            session.send('G'); session.wait('[x] Protein'); session.send(ESC)
            for expression, label, style, colour in specs:
                session.send('L\x0e'+expression+DOWN+label+DOWN+'\x06'+style+'\r')
                session.wait('Representation: '+style)
                session.send(DOWN+'\x06Matte\r'); session.wait('Material preset: Matte')
                session.send(DOWN*2+'\x06'+colour+'\r'); session.wait('Colour: '+colour)
                session.send(DOWN+'\r'); session.wait(label+' | '+style); session.send(ESC)
            session.send('L'+HOME+' '); session.pump(.5); session.send(ESC)
            session.send(camera_keys+'O')
            target = args.output / (name+'.png'); target.unlink(missing_ok=True)
            session.send('H'); session.wait('High-resolution screenshot')
            session.send(str(target)+'\r'); session.wait('Saved ',timeout=120)
            captures[target.name] = dict(file=target.name, structure=structure, capture='H smooth render from actual layered PTY scene', layers=[dict(expression=e,name=l,style=t,colour=c) for e,l,t,c in specs], keys=[key.replace(str(ROOT),'<repository>').replace(session.temporary.name,'<temporary>') for key in session.history])
            print('Captured '+name,flush=True)
        finally:
            session.close()

    if args.section in ('all', 'scenes'):
        render_images = []
        for renderer in ('fine-dots', 'braille', 'octant', 'quadrant', 'ascii'):
            session = start('4HHB.pdb', renderer)
            try:
                session.send(LEFT * 4 + UP * 2)
                capture(renderer, session, viewport=True)
                if renderer == 'fine-dots':
                    capture('terminal', session)
                render_images.append(({'fine-dots': 'FineDots · 3 × 5', 'ascii': 'ASCII'}.get(renderer, renderer.title()), args.output / (renderer + '.png')))
            finally:
                session.close()
        render('pixels', '4HHB.pdb', '--color', 'chain', '--silhouette')
        render_images.append(('Smooth render · High quality', args.output / 'pixels.png'))
        contact_sheet(render_images, args.output / 'renderers.png', tight=True)
        styles = ('newcartoon', 'cartoon', 'tube', 'backbone', 'wireframe', 'surface')
        for mode in styles:
            render(mode, '1UBQ.pdb', '--mode', mode, '--color', 'structure', '--silhouette')
        # Keep a separate text surface illustration for the materials page.
        session = start(mode='surface', color='structure')
        try:
            capture('surface-text', session, viewport=True)
        finally:
            session.close()
        contact_sheet([('NewCartoon' if m == 'newcartoon' else m.title(), args.output / (m + '.png')) for m in styles], args.output / 'representations.png', tight=True)
        for name, structure, options in (
            ('plddt', 'AF3_TNFa.pdb', ('--color', 'plddt', '--silhouette')),
            ('transparent', '1UBQ.pdb', ('--snapshot-transparent', '--silhouette')),
            ('surface-pixels', '1UBQ.pdb', ('--mode', 'surface', '--surface-spacing', '1.25', '--surface-opacity', '.25', '--snapshot-transparent')),
        ):
            render(name, structure, *options)
        layered('nucleosome', '1AOI.pdb', [('protein', 'Histones', 'NewCartoon', 'chain'), ('nucleic', 'DNA', 'Nucleotides: Stubs', 'nucleotide')], LEFT*4+UP*2)
        nucleotide_images = []
        nucleotide_terminal_images = []
        for style, label in (('plain','Plain'),('filled','Filled'),('slab','Slab'),('tube-slab','Tube/Slab'),('tube-ellipsoid','Tube/Ellipsoid'),('tube-muffler','Tube/Muffler'),('ladder','Ladder'),('stubs','Stubs')):
            name = 'dna-' + style
            render(name, '1BNA.pdb', '--nucleotide-style', style, '--color', 'nucleotide', '--silhouette')
            nucleotide_images.append((label, args.output / (name + '.png')))
            session = TerminalCapture(args.binary,'1BNA.pdb','fine-dots',color='nucleotide',python=args.python,columns=140,rows=54,extra=('--quality','high','--no-box','--nucleotide-style',style))
            try:
                session.send(LEFT*4+UP*2)
                capture(name+'-terminal',session,viewport=True)
                nucleotide_terminal_images.append((label,args.output/(name+'-terminal.png')))
            finally:
                session.close()
        contact_sheet(nucleotide_images, args.output / 'nucleotides.png', columns=4, tight=True)
        contact_sheet(nucleotide_terminal_images, args.output / 'nucleotides-terminal.png', columns=4, tight=True)
        for scheme in ('hydrophobicity','charge','electrostatic'):
            render('property-'+scheme,'1UBQ.pdb','--mode','surface','--surface-opacity','1','--color',scheme,'--silhouette')
        contact_sheet([('Hydrophobicity',args.output/'property-hydrophobicity.png'),('Residue charge',args.output/'property-charge.png'),('Potential · formal approximation',args.output/'property-electrostatic.png')],args.output/'properties.png',tight=True)
        session = TerminalCapture(args.binary, '1UBQ.pdb', 'fine-dots', python=args.python,
                                  extra=('--quality', 'high'))
        try:
            session.wait('box:on')
            capture('periodic-box', session)
        finally:
            session.close()
        subprocess.run([args.python, str(ROOT / 'scripts/build_glow_showcase.py'), '--binary', str(args.binary), '--output', str(args.output / 'glow.png')], check=True)
        captures['glow.png'] = dict(file='glow.png', structure='1UBQ.pdb', capture='two actual transparent molecular renders, composited and labelled', settings='glow.json')

    if args.section in ('all', 'menus'):
        session = TerminalCapture(args.binary, '4HHB.pdb', 'braille', mode='wireframe', color='element', python=args.python,
            extra=('--quality','high','--no-box','--select','resname HEM and chainID A','--ions-cutoff','0.01','--pbc','none'))
        try:
            session.send(LEFT*14+UP*5)
            target=args.output/'atomic-ligand.png';target.unlink(missing_ok=True)
            session.send('H');session.wait('High-resolution screenshot');session.send(str(target)+'\r');session.wait('Saved ',timeout=90)
            captures[target.name]=dict(file=target.name,structure='4HHB.pdb',capture='H smooth atomic render from real PTY; camera rotated to expose the heme plane',selection='resname HEM and chainID A',keys=[key.replace(str(ROOT),'<repository>').replace(session.temporary.name,'<temporary>') for key in session.history])
        finally:
            session.close()
        session = start('1UBQ.pdb', columns=160, rows=46)
        try:
            session.send('j'*4+'i'*3+'\x01')
            capture('axes-terminal',session)
            session.send('D\x06Axes position\r');session.wait('Axes position: Bottom right')
            capture('axes-settings',session)
            session.send(ESC);session.send('\x03');session.wait('Quit TrajCLI?')
            capture('quit-options',session)
        finally:
            session.close()
        session = start(None, columns=160, rows=46)
        try:
            capture('empty-startup', session)
        finally:
            session.close()
        session = start('1BNA.pdb', color='nucleotide', columns=180, rows=54)
        try:
            session.send('N'); session.wait('Nucleotide styles')
            capture('nucleotide-menu', session)
        finally:
            session.close()
        layered('independent-properties', '4HHB.pdb', [('chainID A', 'A hydrophobicity', 'Surface', 'hydrophobicity'), ('chainID B', 'Electrostatic cartoon', 'NewCartoon', 'electrostatic')], LEFT*6+UP*2)
        session = start('4HHB.pdb', columns=180, rows=54)
        try:
            session.send('E'); session.wait('Colours - live preview')
            capture('colours', session)
            # Select chain A, leaving the background dark in picker previews.
            session.send(DOWN + '\r'); session.wait('Colour picker')
            session.send(DOWN + '03EDF9'); session.wait('#03EDF9')
            capture('colour-picker', session)
            session.send(UP + '\r'); session.wait('Named colours')
            capture('named-colours', session)
            session.send(ESC); session.send(ESC)
            session.send(END + '\r'); session.wait('Matplotlib colour maps')
            capture('colour-maps', session)
            session.send('viridis\r'); session.wait('Colour map: viridis')
            session.send(ESC)
            session.send('G'); session.wait('Species and atom selection')
            session.wait('[x] Protein')
            session.send('\x0eprotein' + DOWN + 'Protein copy\r')
            session.wait('Custom: Protein copy')
            capture('selections', session)
            session.send('\x0eprotein and name CA' + DOWN + 'Alpha carbons')
            session.wait('Name (optional): Alpha carbons')
            capture('selection-editor', session)
            session.send(ESC); session.send(ESC)
            session.send('M'); session.wait('Materials by group')
            capture('group-materials', session)
            session.send('\x06Protein defaults\r\r'); session.wait('Rendering: materials and geometry')
            session.send('\x06Neon\r')
            session.wait('Preset: Neon')
            capture('materials', session)
            session.send(ESC)
            session.resize(112, 28)
            session.send('\x07'); session.wait('TrajCLI guide - topics')
            capture('help', session)
            session.send('\r'); session.wait('Topics > Camera framing')
            capture('guide-camera', session)
            session.send('\x06alphafold'); session.wait('AlphaFold')
            capture('guide-search', session)
        finally:
            session.close()

        session = start(columns=180, rows=54)
        try:
            session.send('G'); session.wait('[x] Protein'); session.send(ESC)
            session.send('L'); session.wait('Representation layers')
            # The editor starts on Expression, then Name, Representation, Material.
            session.send(HOME + ' ')
            session.send('\x0eprotein' + DOWN + 'Protein styles' + DOWN + LEFT * 3 + DOWN * 2 + '\x15' + '0.35' + UP * 2 + '\r')
            session.wait('One group selection; each style has its own appearance.')
            session.send('\x06NewCartoon\r' + ' ' + '\r\r')
            session.wait('Protein styles | NewCartoon + Surface')
            session.send('\x0eresid 40:45' + DOWN + 'Residues 40-45' + DOWN * 4 + RIGHT * 2 + 'FF6B35' + DOWN + '\r')
            session.wait('Residues 40-45 | Sidechains + CA')
            capture('layers', session)
            session.send(HOME + DOWN + '\r'); session.wait('Appearance for: NewCartoon')
            capture('layer-editor', session)
            session.send(ESC); session.send(ESC)
            target = args.output / 'layered.png'; target.unlink(missing_ok=True)
            session.send('H'); session.wait('High-resolution screenshot')
            session.send(str(target) + '\r'); session.wait('Saved ', timeout=90)
            captures[target.name] = dict(file=target.name, structure='1UBQ.pdb', capture='H smooth render from layered PTY scene', keys=[key.replace(str(ROOT), '<repository>').replace(session.temporary.name, '<temporary>') for key in session.history],
                layers=[dict(expression='protein', styles=['NewCartoon', 'Surface'], opacities=[1,.35]), dict(expression='resid 40:45', style='Sidechains + CA', colour='FF6B35')])
        finally:
            session.close()

        session = start(columns=160, rows=46)
        try:
            session.send('\x0f' + DOWN + '\x15' + 'P69905')
            session.wait('Topology / RCSB / AlphaFold / UniProt ID: P69905')
            capture('open-inputs', session, note='AlphaFold identifier entered, before review/download; no private input data')
        finally:
            session.close()

    if args.section in ('all', 'exports'):
        session = start(columns=100, rows=36, color='structure')
        try:
            for style in ('viewport', 'pixels'):
                target = args.output / ('export-' + style + '.png'); target.unlink(missing_ok=True)
                session.send('H'); session.wait('High-resolution screenshot')
                session.send(str(target) + DOWN * 3)
                session.send(RIGHT)
                session.wait('Appearance: ' + ('Terminal view' if style == 'viewport' else 'Smooth render'))
                capture('png-options', session) if style == 'pixels' else None
                session.send('\r'); session.wait('Saved ', timeout=90); session.send(ESC)
                captures[target.name] = dict(file=target.name, structure='1UBQ.pdb', capture='H screenshot export', appearance=style, keys=[key.replace(str(ROOT), '<repository>').replace(session.temporary.name, '<temporary>') for key in session.history])
            for style, name in (('viewport', 'rotation'), ('pixels', 'pixel-recording')):
                target = args.output / (name + '.gif'); target.unlink(missing_ok=True)
                session.send('V'); session.wait('Recording options')
                if style == 'pixels': session.send(RIGHT)
                session.send(DOWN * 2)
                # Full-turn choice persists between clips; only enable once.
                if style == 'viewport': session.send(RIGHT)
                session.send(DOWN * 2)
                if style == 'viewport': session.send(LEFT * 2)
                session.wait('Frames per turn: 36')
                session.wait('Capture: One full turn')
                if style == 'pixels': capture('recording-options', session)
                session.send('\r'); session.wait('Save recording', timeout=120)
                session.send(str(target) + '\r'); session.wait('Saved ', timeout=90)
                captures[target.name] = dict(file=target.name, structure='1UBQ.pdb', capture='viewer full-turn recorder', appearance=style, frames=36, fps=20, axis='Y', keys=[key.replace(str(ROOT), '<repository>').replace(session.temporary.name, '<temporary>') for key in session.history])
                print('Recorded ' + name, flush=True)
        finally:
            session.close()
        contact_sheet([('FineDots · terminal view', args.output / 'export-viewport.png'), ('Smooth render · High quality', args.output / 'export-pixels.png')], args.output / 'export-styles.png', columns=2)

    if args.section in ('all', 'terminal'):
        # Braille is the first-run renderer; these captures need no custom font.
        atlas = glyphs(bundled=False)
        styles = ('newcartoon', 'cartoon', 'tube', 'backbone', 'wireframe', 'surface')
        representation_images = []
        for mode in styles:
            session = start(render='braille', mode=mode, color='structure', quality='low',
                            columns=100, rows=36)
            try:
                name = 'representation-' + mode + '-terminal'
                capture(name, session, viewport=True, structure='1UBQ.pdb',
                        representation=mode, renderer='braille', quality='low')
                representation_images.append(('NewCartoon' if mode == 'newcartoon' else mode.title(),
                                              args.output / (name + '.png')))
            finally:
                session.close()
        contact_sheet(representation_images, args.output / 'representations-terminal.png', columns=2, tight=True)

        material_images = []
        cyan = [part for residue in range(1, 77)
                for part in ('--residue-color', f'A:{residue}=03EDF9')]
        for preset in ('Matte', 'Translucent matte', 'Satin', 'Glossy', 'Neon', 'Unlit'):
            session = start(render='braille', quality='low', extra=cyan, columns=100, rows=36)
            try:
                session.send('M\x06Protein defaults\r\r')
                session.wait('Rendering: materials and geometry')
                session.send('\x06' + preset + '\r')
                session.wait('Preset: ' + preset)
                session.send('\x13')
                material = json.loads((Path(session.temporary.name) / 'materials.json').read_text())['active']['protein']
                session.send(ESC)
                session.wait('Materials by group')
                session.send(ESC)
                name = 'material-' + preset.lower().replace(' ', '-') + '-terminal'
                capture(name, session, viewport=True, structure='1UBQ.pdb',
                        renderer='braille', quality='low', preset=preset, material=material,
                        colour='#03EDF9')
                material_images.append((preset, args.output / (name + '.png')))
            finally:
                session.close()
        contact_sheet(material_images, args.output / 'materials-terminal.png', columns=2, tight=True)

        for molecule, structure in (('dna', '1BNA.pdb'), ('rna', '1RNA.pdb')):
            nucleotide_images = []
            for style, label in (('plain', 'Plain'), ('filled', 'Filled'), ('slab', 'Slab'),
                                 ('tube-slab', 'Tube/Slab'), ('tube-ellipsoid', 'Tube/Ellipsoid'),
                                 ('tube-muffler', 'Tube/Muffler'), ('ladder', 'Ladder'), ('stubs', 'Stubs')):
                session = start(structure, render='braille', color='nucleotide', quality='low',
                                columns=100, rows=36,
                                extra=('--nucleotide-style', style))
                try:
                    session.send(LEFT * 4 + UP * 2)
                    name = f'{molecule}-{style}-braille'
                    capture(name, session, viewport=True, structure=structure,
                            renderer='braille', quality='low', nucleotide_style=style)
                    nucleotide_images.append((label, args.output / (name + '.png')))
                finally:
                    session.close()
            contact_sheet(nucleotide_images, args.output / f'{molecule}-braille.png', columns=2, tight=True)

    for entry in captures.values():
        entry.setdefault('version', version)
        entry.setdefault('binary_sha256', binary_sha256)
    sources = {c['structure'] for c in captures.values() if 'structure' in c}
    inventory = {}
    for path in sorted(args.output.iterdir()):
        if path.suffix in ('.png', '.gif'):
            with Image.open(path) as image:
                inventory[path.name] = dict(sha256=hashlib.sha256(path.read_bytes()).hexdigest(), bytes=path.stat().st_size, size=list(image.size), frames=getattr(image, 'n_frames', 1))
    manifest_path.write_text(json.dumps(dict(version=version,
        binary_sha256=binary_sha256,
        capture_versions=sorted({c['version'] for c in captures.values()}),
        inputs={n: hashlib.sha256((ROOT / 'examples' / n).read_bytes()).hexdigest() for n in sorted(sources)},
        captures=list(captures.values()), images=inventory), indent=2) + '\n')
    if args.output.resolve() == (ROOT / 'assets/showcase').resolve():
        from build_gallery_page import build
        build()
    print(f'Generated {args.section} gallery in {args.output}', flush=True)


if __name__ == '__main__':
    main()
