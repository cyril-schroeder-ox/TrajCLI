#!/usr/bin/env python3
"""Check local Markdown links in the user-facing repository documentation."""
import json
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
pages = [*ROOT.glob('*.md'), *(ROOT/'docs').glob('*.md'),
         *(ROOT/'docs/development').glob('*.md')]
missing = []
checked = 0
for page in pages:
    text = re.sub(r'```.*?```', '', page.read_text(), flags=re.S)
    for target in re.findall(r'\]\(([^)]+)\)', text):
        target = target.strip().split(' "',1)[0].strip('<>')
        if urlsplit(target).scheme or target.startswith(('#','/')):
            continue
        relative = unquote(target.split('#',1)[0])
        if not relative:
            continue
        checked += 1
        if not (page.parent/relative).exists():
            missing.append(dict(page=str(page.relative_to(ROOT)),target=target))
print(json.dumps(dict(status='failed' if missing else 'passed',pages=len(pages),local_links_checked=checked,missing=missing)))
raise SystemExit(bool(missing))
