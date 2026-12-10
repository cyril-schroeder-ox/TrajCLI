"""Initial download selection from the reader's existing, topology-specific groups."""
import json
import sys


def discovery_source(selection=None):
    # This executes only inside the launcher's owned reader allocation. It loads
    # topology and returns counts/expressions, never full atom metadata/positions.
    source = '''import importlib.util,json,pathlib,sys,types
from importlib.machinery import SourceFileLoader
root=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(root/'scripts'))
loader=SourceFileLoader('trajcli_launcher',str(root/'scripts/trajcli-md'))
spec=importlib.util.spec_from_loader(loader.name,loader);launcher=importlib.util.module_from_spec(spec);loader.exec_module(launcher)
viewer,topology,trajectory=launcher.resolve_input(json.loads(sys.argv[2]))
if topology is None:raise ValueError('Supply the remote topology or simulation directory first')
import MDAnalysis as mda,numpy as np
spec=importlib.util.spec_from_file_location('trajcli_reader',root/'src/trajectory_reader.py');reader=importlib.util.module_from_spec(spec);spec.loader.exec_module(reader)
if topology.suffix.lower() in ('.cif','.mmcif'):
 from trajcli_cif import read_universe
 u=read_universe(str(topology))
else:u=mda.Universe(str(topology),to_guess=())
try:
 water=np.zeros(len(u.atoms),dtype=bool);water[u.select_atoms('water').indices]=True
 catalog=reader.Reader._catalog(types.SimpleNamespace(original_u=u))
 groups=[dict(label=label,expression=expression,count=len(indices),water_atoms=int(water[indices].sum()))for label,expression,indices in catalog]
 result=dict(viewer=viewer,atoms=len(u.atoms),groups=groups)
 if len(sys.argv)>3:
  expression=json.loads(sys.argv[3])
  try:
   indices=u.select_atoms(expression).indices
   if not len(indices):raise ValueError('Selection matches no atoms')
   result['custom']=dict(expression=expression,count=len(indices),water_atoms=int(water[indices].sum()))
  except (ValueError,mda.exceptions.SelectionError,mda.exceptions.NoDataError) as error:
   result['error']=str(error)
 print(json.dumps(result,separators=(',',':')))
finally:
 try:u.trajectory.close()
 except mda.exceptions.NoDataError:pass
'''
    if selection is not None:
        source = 'import sys\nsys.argv.append(' + repr(json.dumps(selection)) + ')\n' + source
    return source


def default_groups(groups):
    return [g['label'] for g in groups if g['label'] in ('Protein', 'Nucleic acids')]


def choose(groups, answer):
    names = [s.strip() for s in answer.replace(',', '\n').splitlines() if s.strip()]
    if len(names) == 1 and all(s.isdecimal() for s in names[0].split()):
        names = names[0].split()
    if not names:
        names = default_groups(groups)
    if not names:
        raise ValueError('Choose at least one group explicitly')
    selected = []
    for name in names:
        if name.isdecimal():
            number = int(name)
            matches = [groups[number - 1]] if 1 <= number <= len(groups) else []
        else:
            matches = [g for g in groups if g['label'] == name]
            if not matches:
                matches = [g for g in groups if g['label'].casefold() == name.casefold()]
        if len(matches) != 1:
            raise ValueError('Unknown or ambiguous group: ' + name)
        if matches[0] not in selected:
            selected.append(matches[0])
    return ' or '.join('(' + g['expression'] + ')' for g in selected), [g['label'] for g in selected]


def show(groups, output):
    print('Initial atoms to transfer and cache:', file=output)
    for number, group in enumerate(groups, 1):
        water = f"; includes {group['water_atoms']:,} water atoms" if group['water_atoms'] else ''
        print(f"{number:3d}  {group['label']:<25} {group['count']:>10,} atoms{water}", file=output)
    defaults = default_groups(groups)
    if defaults:
        print('Enter = ' + ', '.join(defaults), file=output)
    print('Choose numbers separated by spaces, or group names separated by commas.', file=output)
    print('c = create a named custom group using an MDAnalysis selection.', file=output)
    print('Overlapping groups are combined once. Water is included only when selected.', file=output)


def prompt(groups, validate, input_stream=None, output=None):
    """Build session-local groups, validating expressions beside the topology."""
    from mac_launcher import read_line
    input_stream = sys.stdin if input_stream is None else input_stream
    output = sys.stderr if output is None else output
    groups = list(groups)

    def read(message):
        try:
            value = read_line(message, input_stream, output)
        except EOFError:
            return None
        if value.strip().casefold() == 'q':
            return None
        return value.strip()

    show(groups, output)
    while True:
        answer = read('Groups [Enter for default; c creates a group; q cancels]: ')
        if answer is None:
            return None
        if answer.casefold() == 'c':
            name = read('Custom group name [q cancels]: ')
            if name is None:
                return None
            if not name or all(s.isdecimal() for s in name.split()) or ',' in name or name.casefold() == 'c':
                print('Use a nonempty name without commas; numbers and c are reserved.', file=output)
                continue
            if any(g['label'].casefold() == name.casefold() for g in groups):
                print('That group name already exists. Choose another name.', file=output)
                continue
            expression = read('MDAnalysis selection [q cancels]: ')
            if expression is None:
                return None
            if not expression:
                print('Enter a nonempty selection.', file=output)
                continue
            try:
                custom = validate(expression)
            except ValueError as error:
                print('Invalid selection: ' + str(error), file=output)
                continue
            groups.append(dict(custom, label=name))
            show(groups, output)
            print('Created ' + name + '; select it by name or number, alone or with other groups.', file=output)
            continue
        try:
            return choose(groups, answer)
        except ValueError as error:
            print(str(error), file=output)
