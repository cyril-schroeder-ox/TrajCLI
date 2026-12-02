#!/usr/bin/env python3
"""Verify the versioned command audit and detect changes to its inventories."""
import ast
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
audit = json.loads((ROOT / 'docs/command-coverage.json').read_text())
for name, digest in audit['source_sha256'].items():
    content = subprocess.check_output(['git', 'show', f"{audit['revision']}:{name}"], cwd=ROOT)
    assert hashlib.sha256(content).hexdigest() == digest, name
    assert hashlib.sha256((ROOT/name).read_bytes()).hexdigest() == digest, 'Re-audit changed source: '+name
source = (ROOT / 'src/main.rs').read_text().split('struct Cli {', 1)[1].split('\n}\n\nfn ', 1)[0]
fields = re.findall(r'^    (\w+): ', source, re.M)
assert set(fields) | {'help', 'version'} == {row['id'] for row in audit['launch']}, 'Re-audit changed launch options'
catalogue = json.loads((ROOT / 'assets/guide-reference.json').read_text())
assert [(s['title'], e.get('action'), e['key'], e['description']) for s in catalogue['shortcuts'] for e in s['entries']] == [(r['section'], r['action'], r['key'], r['description']) for r in audit['shortcuts']], 'Re-audit changed shortcuts'
assert [(s['title'], e['name'], e['description']) for s in catalogue['features'] for e in s['entries']] == [(r['section'], r['name'], r['description']) for r in audit['features']], 'Re-audit changed features'
text = (ROOT / 'src/commands.rs').read_text().split('pub const HELP:', 1)[1].split('\n];', 1)[0]
assert re.findall(r'\(\s*"([^"]+)",', text) == [r['name'] for r in audit['commands']], 'Re-audit changed commands'
methods = [n.name for n in ast.walk(ast.parse((ROOT / 'python/trajcli/__init__.py').read_text())) if isinstance(n, ast.FunctionDef) and not n.name.startswith('_')]
assert methods == audit['python_methods'], 'Re-audit changed Python methods'
for section in ['launch', 'features', 'shortcuts', 'menu_fields']:
    assert all(r['status'] in {'Full', 'Partial', 'Missing', 'Process/UI'} and r['equivalent'] for r in audit[section])
runtime=json.loads((ROOT/'docs/command-audit-runtime.json').read_text())
assert runtime['status']=='passed' and runtime['audit_revision']==audit['revision'], 'Refresh runtime evidence'
assert runtime['commands']==len(audit['commands']), 'Refresh command runtime evidence'
print(json.dumps(dict(status='passed', baseline=audit['baseline'], inventories={key: len(audit[key]) for key in ['launch', 'shortcuts', 'features', 'menu_fields', 'commands', 'python_methods']})))
