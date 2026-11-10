#!/usr/bin/env python3
"""Real PTY checks for nucleotide modes, independent layer properties and inheritance."""
import argparse,gzip,importlib.util,json,os
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,DOWN,UP,LEFT,RIGHT,HOME='\x1b','\x1b[B','\x1b[A','\x1b[D','\x1b[C','\x1b[H'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args()
    gallery=module('gallery',ROOT/'scripts/build_showcase.py');checks=[]
    session=None
    def start(structure):return gallery.TerminalCapture(args.binary.resolve(),structure,'braille',python=os.sys.executable,columns=207,rows=54)
    def save(name):
        session.send('S\x0e'+name+'\r');session.wait('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC)
        path=Path(session.temporary.name)/'proteinview-views'/(name+'.pvstate.json.gz')
        return json.loads(gzip.decompress(path.read_bytes())),path
    try:
        session=start('1BNA.pdb');session.wait('DNA/RNA: Tube/Slab')
        before,_=save('before-nucleotides')
        styles=('Plain','Filled','Slab','Tube/Slab','Tube/Ellipsoid','Tube/Muffler','Ladder','Stubs')
        for style in styles:
            session.send('N');session.wait('Nucleotide styles');session.send(style+'\r');session.wait('DNA/RNA: '+style)
        state,path=save('nucleotides');assert state['render_options']['nucleotide_style']=='Stubs';assert state['camera']==before['camera']
        session.send('NPlain\r');session.wait('DNA/RNA: Plain')
        session.send('S\x0f'+str(path)+'\r');session.wait('View restored');session.send(ESC);session.wait('DNA/RNA: Stubs')
        session.send('N');session.wait('Nucleotide styles');session.send(ESC);session.wait('DNA/RNA: Stubs')
        checks.append('all eight DNA/RNA modes are discoverable through N; status, exact camera, saved-view restoration and Esc are correct')
        session.close();session=start('4HHB.pdb')
        session.send('G');session.wait('[x] Protein');session.send(ESC)
        for expression,name,colour in [('chainID A','Alpha','hydrophobicity'),('chainID B','Beta','electrostatic')]:
            session.send('L\x0e'+expression+DOWN+name+DOWN);session.wait('Representation: Sidechains + CA')
            session.send('\x06Surface\r');session.wait('Representation: Surface')
            session.send(DOWN+'\x06Inherit\r');session.wait('Material preset: Inherit')
            session.send(DOWN*2+'\x06'+colour+'\r');session.wait('Colour: '+colour)
            session.send(DOWN+'\r');session.wait(name+' | Surface');session.send(ESC)
        session.send('L'+HOME+' ');session.pump(.5);session.send(ESC)
        session.send('M\x06Layer: Alpha\r');session.wait('> Layer: Alpha')
        session.send(RIGHT);session.wait('Matte')
        session.send(LEFT);session.wait('Inherit')
        session.send(LEFT);session.wait('Unlit')
        session.send(RIGHT);session.wait('Inherit');session.pump(1.0);session.send(ESC)
        state,_=save('independent-properties')
        assert state['layers'][0]['colour_scheme']=='Hydrophobicity'
        assert state['layers'][1]['colour_scheme']=='Electrostatic'
        assert all(l['inherit_material'] for l in state['layers'])
        session.send('L\x06Alpha\r\x04'+DOWN*5);session.wait('Colour: hydrophobicity');session.send(ESC);session.send(ESC)
        session.send('M\x06Chain A\r'+LEFT);session.wait('Unlit')
        session.send(RIGHT);session.wait('Inherit');session.pump(1.0);session.send(ESC)
        state,_=save('returned-inherit');assert not any(l['material_only'] for l in state['layers'])
        assert state['layers'][0]['colour_scheme']=='Hydrophobicity'
        checks.append('chain-specific properties survive saved views and duplication; group and layer material cycles return to Inherit in both directions')
        # One selection with two independently styled representations.
        session.send('L\x06Alpha\r\r'+DOWN*2+'\r')
        session.wait('One group selection; each style has its own appearance.')
        session.send('\x06NewCartoon\r'+' '+'\r')
        session.wait('Appearance for: NewCartoon')
        session.send(DOWN*2+'\x06electrostatic\r');session.wait('Colour: electrostatic')
        session.send(DOWN+'\r');session.wait('Alpha | NewCartoon + Surface');session.send(ESC)
        combined,path=save('combined-styles')
        alpha=combined['layers'][0]
        assert len(combined['layers'])==2 and alpha['style']=='Cartoon'
        assert alpha['colour_scheme']=='Electrostatic'
        assert len(alpha['additional_representations'])==1
        surface=alpha['additional_representations'][0]
        assert surface['style']=='Surface' and surface['colour_scheme']=='Hydrophobicity'
        session.send('M\x06Layer: Alpha / Surface\r'+RIGHT);session.wait('Matte');session.pump(0.5);session.send(ESC)
        material_state,_=save('combined-materials')
        assert material_state['layers'][0]['inherit_material']
        assert not material_state['layers'][0]['additional_representations'][0]['inherit_material']
        session.send('S\x0f'+str(path)+'\r');session.wait('restored');session.send(ESC)
        restored,_=save('combined-restored')
        assert restored['layers']==combined['layers'] and restored['camera']==combined['camera']
        session.send('L\x06Alpha\r\r'+DOWN*2+'\r')
        session.send('\x06Surface\r'+' ');session.wait('[ ] Surface')
        session.send(ESC);session.wait('Representation: NewCartoon + Surface')
        session.send('\r\x06Surface\r'+' '+'\x06NewCartoon\r\r')
        session.wait('Material preset: Inherit')
        session.send('\r');session.wait('Alpha | NewCartoon');session.send(ESC)
        single,_=save('removed-surface')
        assert 'additional_representations' not in single['layers'][0]
        checks.append('one selection combines NewCartoon and Surface with independent properties/materials; exact state restoration, removal and nested cancellation work')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
if __name__=='__main__':main()
