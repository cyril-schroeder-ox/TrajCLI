"""Select by complete development scenes before permitting any test prediction."""
from pathlib import Path
import json
ROOT=Path(__file__).resolve().parent
runs={name:json.loads((ROOT/'results'/f'{name}-dev.json').read_text()) for name in ['current','continued','fresh']}
expected={r['id'] for r in map(json.loads,(ROOT/'data/new/dev.jsonl').read_text().splitlines())}
for run in runs.values():
 assert run['summary']['total']==360 and {r['id'] for r in run['rows']}==expected
 assert all(r.get('model_calls',0)>0 for r in run['rows'])
 assert run['data_sha256']==runs['current']['data_sha256'] and run['binary_sha256']==runs['current']['binary_sha256']
selected=max(['continued','fresh'],key=lambda name:runs[name]['summary']['passed'])
result=dict(selected=selected,development={name:r['summary'] for name,r in runs.items()},criterion='complete scene accuracy; continued wins a tie; never use test accuracy',candidate_beats_current=runs[selected]['summary']['passed']>runs['current']['summary']['passed'],platform='Tokyo Linux/CUDA; same frozen source, cases, prompts and scene/undo scoring')
file=ROOT/'selection.json'
if file.exists():assert json.loads(file.read_text())==result
else:
 assert not list((ROOT/'results').glob('*-test*')),'Unexpected test results before selection'
 file.write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result),flush=True)
