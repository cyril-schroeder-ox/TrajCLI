"""Queue the isolated evaluator without altering either training job."""
from pathlib import Path
import json,subprocess
ROOT=Path(__file__).resolve().parent
assert not (ROOT/'jobs.json').exists(),'Already submitted; inspect recorded job IDs'
jobs={}
def submit(key,resources,dependency,script,*args):
 flags=['--parsable','--job-name=tc-eval-'+key,'--chdir='+str(ROOT),'--output='+str(ROOT/(key+'-%j.log')),*resources]
 if dependency:flags+=['--dependency=afterok:'+':'.join(map(str,dependency)),'--kill-on-invalid-dep=yes']
 value=subprocess.check_output(['sbatch',*flags,str(ROOT/script),*args],text=True).strip().split(';')[0];assert value.isdigit(),value
 jobs[key]=int(value);(ROOT/'jobs.json').write_text(json.dumps(jobs,indent=2)+'\n');return int(value)
cpu=['--partition=cpu','--cpus-per-task=4','--mem=8G','--time=00:20:00']
gpu=['--partition=gpu','--qos=gpu','--gres=gpu:1','--cpus-per-task=8','--mem=24G','--time=02:00:00']
setup=json.loads((ROOT/'setup-job.json').read_text())['job']
calibration=submit('calibration',cpu,[setup],'calibrate.slurm')
current=submit('current-dev',gpu,[calibration],'gpu.slurm','--candidate','current','--phase','dev')
continued=submit('continued-dev',gpu,[calibration,922457],'gpu.slurm','--candidate','continued','--phase','dev')
fresh=submit('fresh-dev',gpu,[calibration,922458],'gpu.slurm','--candidate','fresh','--phase','dev')
selection=submit('selection',cpu,[current,continued,fresh],'cpu.slurm','choose_candidate')
current_test=submit('current-test',gpu,[selection],'gpu.slurm','--candidate','current','--phase','test')
selected_test=submit('selected-test',gpu,[selection],'gpu.slurm','--candidate','selected','--phase','test')
submit('report',cpu,[current_test,selected_test],'cpu.slurm','report_all')
print(json.dumps(jobs),flush=True)
