#!/usr/bin/env python3
"""Real PTY element-palette transactions, saved views and cross-session defaults."""
import argparse,gzip,importlib.util,json,os
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def module(name,path):
 spec=importlib.util.spec_from_file_location(name,path);value=importlib.util.module_from_spec(spec);spec.loader.exec_module(value);return value
ESC='\x1b';DOWN=ESC+'[B';END=ESC+'[F';UP=ESC+'[A'
def main():
 parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);binary=parser.parse_args().binary.resolve()
 fixture=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py');fixture.ReaderTests.setUpClass();previous=Path.cwd();os.chdir(fixture.ReaderTests.root);session=None;checks=[]
 try:
  def start():
   return tui.Session(binary,fixture.ReaderTests.top,fixture.ReaderTests.xtc,('--color','element','--mode','wireframe'))
  def element_menu():
   session.send('E\x06Element colours\r\r');session.wait('Element colours')
  def choose(symbol):
   session.send('\x06'+symbol+'\r');session.wait(symbol)
  def save(name):
   session.send('S\x0e'+name+'\r');session.wait('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC);return json.loads(gzip.decompress(Path('proteinview-views',name+'.pvstate.json.gz').read_bytes()))
  session=start();session.resize(207,54);session.pump(.4)
  element_menu();choose('Carbon');session.send('\r'+DOWN+'123456\r');session.wait('Element colours');session.wait('#123456');session.wait('saved for future sessions')
  path=Path('config/proteinview/elements.json');assert json.loads(path.read_text())=={'C':[18,52,86]}
  # A second picker preview is reversible; the stored default is never changed by Escape.
  session.send('\r'+DOWN+'ABCDEF'+ESC);session.wait('#123456');assert json.loads(path.read_text())['C']==[18,52,86]
  session.send(ESC);session.send(ESC);state=save('element-custom');assert state['appearance']['entities']['elements']['C']==[18,52,86];assert state['colors']['entity_colors']['elements']['C']==[18,52,86]
  checks.append('E finds all elements; shared picker previews, applies and persists custom colours; Esc cancels without changing the default')
  session.close();session=start();session.pump(.3);state=save('element-reopened');assert state['colors']['entity_colors']['elements']['C']==[18,52,86]
  element_menu();choose('Carbon');session.send('\x12');session.wait('#909090');assert json.loads(path.read_text())=={}
  session.send(ESC);session.send(ESC);session.send('S\x0f'+str(Path('proteinview-views/element-custom.pvstate.json.gz').resolve())+'\r');session.wait('Exact view restored');session.send(ESC)
  state=save('element-restored');assert state['colors']['entity_colors']['elements']['C']==[18,52,86];assert json.loads(path.read_text())=={}
  checks.append('fresh sessions inherit saved element defaults; reset restores the factory colour; exact-view restore keeps its palette without overwriting preferences')
  element_menu();session.send(END);session.wait('Oganesson');session.send(DOWN);session.wait('Hydrogen');session.resize(90,16);session.pump(.3);session.send('\r');session.send(ESC);session.send(ESC);session.send(ESC);session.chrome()
  checks.append('118-element list wraps, fuzzy-finds names and remains escapable in narrow terminals')
  print(json.dumps({'status':'passed','checks':checks}))
 finally:
  if session:session.close()
  os.chdir(previous);fixture.ReaderTests.tearDownClass()
if __name__=='__main__':main()
