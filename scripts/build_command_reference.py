#!/usr/bin/env python3
"""Keep the scripting reference aligned with the executable's help catalogue."""
import argparse
import json
from pathlib import Path
import re
ROOT=Path(__file__).resolve().parents[1]
START='<!-- command-reference:start -->'
END='<!-- command-reference:end -->'
def catalogue():
    source=(ROOT/'src/commands.rs').read_text().split('pub const HELP:',1)[1].split('\n];',1)[0]
    return [(name,json.loads('"'+syntax+'"')) for name,syntax in re.findall(r'\(\s*"([^"\\]+)",\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)',source)]
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--check',action='store_true');args=p.parse_args()
    path=ROOT/'docs/SCRIPTING.md';text=path.read_text();rows=['| Command | Syntax |','| --- | --- |']
    for name,syntax in catalogue():rows.append('| `'+name+'` | '+syntax.replace('|','\\|').replace('\n','<br>')+' |')
    table='\n'+'\n'.join(rows)+'\n';before,rest=text.split(START,1);_,after=rest.split(END,1);new=before+START+table+END+after
    if args.check:
        if new!=text:raise SystemExit('Regenerate command reference: python3 scripts/build_command_reference.py')
    else:path.write_text(new)
    print(json.dumps(dict(status='passed',commands=len(catalogue()))))
if __name__=='__main__':main()
