"""Collect paired fresh and known-regression comparisons after fixed selection."""
from pathlib import Path
import hashlib,json,subprocess,sys,tarfile,time
ROOT=Path(__file__).resolve().parent
selection=json.loads((ROOT/'selection.json').read_text());selected=selection['selected'];reports={}
labels=['test','old60','old300']
if (ROOT/'results'/f'current-large_eval.json').exists() and (ROOT/'results'/f'{selected}-large_eval.json').exists():
 labels.insert(1,'large_eval')
for label in labels:
 output=ROOT/f'paired-{label}.json'
 subprocess.run([sys.executable,str(ROOT/'source/experiments/finetune_4b/report.py'),'--baseline',str(ROOT/'results'/f'current-{label}.json'),'--tuned',str(ROOT/'results'/f'{selected}-{label}.json'),'--output',str(output)],check=True,stdout=subprocess.DEVNULL)
 reports[label]=json.loads(output.read_text())
result=dict(status='complete',completed_utc=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),selection=selection,reports=reports,default_model_changed=False)
pilot=json.loads((ROOT/'pilot-timing.json').read_text())
(ROOT/'RESULTS.md').write_text('# Tokyo evaluation\n\nDevelopment selected '+selected+'. On the 360 fresh requests, the current adapter scored '+str(reports['test']['baseline']['passed'])+'/360 and the selected candidate '+str(reports['test']['tuned']['passed'])+'/360.\n\nPaired fixes: '+str(len(reports['test']['newly_correct']))+'; regressions: '+str(len(reports['test']['regressions']))+'.\n\nInference used Q4_K_M with Ollama 0.40.19 on an H100. Every model used the same Linux viewer build from frozen source and the same prompts, inputs, guard policy and scene/undo scoring. The platform and four-worker execution differ from earlier Mac results; absolute results across those platforms are not treated as interchangeable.\n\n`large_eval`, when present, is a stratified stress panel for bucket-level regression checks; `test` remains the compact fresh comparison set. The two older test sets are known regressions. This remains a synthetic, one-seed comparison and does not establish unrestricted natural-language reliability.\n\nPilot timing: '+json.dumps(pilot)+'.\n')
print(json.dumps({'status':'complete','selected':selected,'fresh_baseline':reports['test']['baseline']['passed'],'fresh_tuned':reports['test']['tuned']['passed']}),flush=True)

archive=ROOT/'evaluation-results.tar.gz'
with tarfile.open(archive,'w:gz') as bundle:
 for name in ['results','RESULTS.md','selection.json','pilot-timing.json','setup-result.json','calibration-result.json','source-manifest.json','ollama-artifact.json']:
  bundle.add(ROOT/name,arcname=name)
 for file in ROOT.glob('paired-*.json'):bundle.add(file,arcname=file.name)
 for file in ROOT.glob('*-gpu.json'):bundle.add(file,arcname=file.name)
result['archive_sha256']=hashlib.sha256(archive.read_bytes()).hexdigest()
temporary=ROOT/'evaluation-complete.tmp'
temporary.write_text(json.dumps(result,indent=2)+'\n');temporary.replace(ROOT/'evaluation-complete.json')
