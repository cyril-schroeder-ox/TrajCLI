#!/usr/bin/env python3
"""Actual PTY cursor, deletion, quality feedback and live text-glow checks."""
import argparse,importlib.util,json,os
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC='\x1b';UP,DOWN,LEFT,RIGHT=ESC+'[A',ESC+'[B',ESC+'[D',ESC+'[C';HOME,END,DELETE=ESC+'[H',ESC+'[F',ESC+'[3~'
SHIFT_BACKSPACE=ESC+'[127;2u';CTRL_BACKSPACE=ESC+'[127;5u'
def module(name,path):
 spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
 p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);binary=p.parse_args().binary.resolve()
 f=module('fixture',ROOT/'tests/trajectory/test_reader.py');t=module('tui',ROOT/'scripts/check_tui.py');f.ReaderTests.setUpClass();no_colour=os.environ.pop('NO_COLOR',None);old=Path.cwd();os.chdir(f.ReaderTests.root);s=None;checks=[]
 try:
  s=t.Session(binary,f.ReaderTests.top,f.ReaderTests.xtc);s.resize(207,54);s.pump(.3)
  def see(text):s.wait(text)
  def screen():return '\n'.join(s.screen.display)
  def underlined(letter):
   for _ in range(12):
    if any(c.data==letter and c.underscore for row in s.screen.buffer.values() for c in row.values()):return True
    s.pump(.1)
   return False
  s.send('\x11');see('Mesh: Medium');s.send('\x11');see('Mesh: High');s.send('\x11');see('Mesh: Low')
  checks.append('Ctrl+Q always displays the current mesh quality in the live status bar')
  s.send('G\x0esegid A'+LEFT);assert underlined('A')
  s.send('B'+DELETE);see('Expression: segid B');s.send(END+CTRL_BACKSPACE);see('Expression: segid _');s.send('A'+DOWN+'alpha betta'+LEFT*2+DELETE);see('Name (optional): alpha beta')
  s.send(HOME);assert underlined('a'), ([(c.data,c.underscore) for row in s.screen.buffer.values() for c in row.values() if c.underscore],screen());s.send(SHIFT_BACKSPACE);assert 'alpha beta' not in screen();s.send('Group A\r');see('Custom: Group A');s.send(ESC)
  s.send('L\x0eprotein'+HOME+DELETE+'p'+DOWN+'Trace typo\x17copy\r');see('Trace copy | Sidechains');s.send(ESC)
  s.send('M\x06Protein defaults\r\r\x04\x15glow tempp'+END+'\x7f'+HOME+'X\r');see('Saved material: Xglow temp');s.send(ESC);see('Materials by group');s.send(ESC)
  s.send('S\x0estate typo\x17one\r');see('Saved trajcli-views/state one.pvstate.json.gz');s.send(ESC)
  s.send('Hbad.png'+HOME+DELETE+'g');see('PNG path: gad.png');assert underlined('a');s.send(SHIFT_BACKSPACE+'ok.png');see('PNG path: ok.png_');s.send(ESC)
  checks.append('middle insertion, Home/End, forward Delete, Ctrl+Backspace/word deletion, Shift+Backspace/whole-field deletion and underlined caret across group/layer/material/view/export fields')
  s.send('E\r'+DOWN+'112233'+HOME+DELETE+'A');see('Hex: #A12233');assert underlined('1');s.send(END+'\r');see('#A12233');s.send(ESC)
  s.send('G\x06proteinn'+END+'\x7f'+HOME+DELETE+'p');see('Find: protein');s.send('\r');s.send(ESC)
  s.send('\x07\x06alphafoldd\x7f'+HOME+RIGHT);assert underlined('l');s.send(SHIFT_BACKSPACE+'quality');see('Find: quality_');s.send(ESC);s.send(ESC)
  s.send('\x0f'+DOWN+'\x15P78369-9'+END+'\x7f2');see('UniProt ID: P78369-2');s.send(LEFT);assert underlined('2');s.send(ESC)
  # Reliable legacy SSH controls plus actual Meta/Kitty modified key encodings.
  s.send('\x0f\x15/mnt/foo_bar.ext');see('/mnt/foo_bar.ext')
  s.send('\x17');see('/mnt/foo_bar.');s.send('\x1b\x7f');see('/mnt/foo_')
  s.send('\x1b[127;9u');see('UniProt ID: _');s.send('entire line\x15');see('UniProt ID: _');s.send(ESC)
  checks.append('first-open editing without an extra focus key; Ctrl+W/Option+Backspace remove to punctuation; Super+Backspace and Ctrl+U clear the field')
  s.send('t12'+HOME+DELETE+'1\r');see('12/16')
  checks.append('shared text editing in hex colours, fuzzy finders, help search, UniProt/path inputs and frame seek; option arrows remain available outside text editing')
  s.send('V\r');s.pump(.4);s.send('V');see('Save recording');s.send('bad.gif'+HOME+DELETE+'g');see('gad.gif');assert underlined('a');s.send(SHIFT_BACKSPACE+'edited.gif\r');see('Saved ');assert Path('edited.gif').read_bytes().startswith(b'GIF89a');s.send(ESC)
  checks.append('recording filenames support the same middle edits and whole-field deletion')
  # Glow is tested in actual terminal cells rather than inferred from a saved material.
  s.send('B');s.pump(.2)
  def occupied():return sum(bool(c.strip()) for line in s.screen.display[1:-4] for c in line)
  before=occupied();s.send('M');see('Materials by group');s.send('\x06Protein defaults\r\r');see('Target: Protein representations');s.send(DOWN);see('> Preset:');
  s.send('\x06Neon\r')
  see('Preset: Neon');s.send(ESC);see('Materials by group');s.send(ESC);s.pump(.3)
  assert occupied()>before,(before,occupied())
  checks.append('Neon on the Protein target creates additional visible halo cells in the actual Braille viewport')
  print(json.dumps(dict(status='passed',checks=checks)))
 finally:
  if s is not None:s.close()
  os.chdir(old);f.ReaderTests.tearDownClass()
  if no_colour is not None:os.environ['NO_COLOR']=no_colour
if __name__=='__main__':main()
