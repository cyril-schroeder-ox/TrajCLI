"""Pinned GPU inference with parallel private-viewer checks on frozen data."""
import argparse,hashlib,json,os,socket,subprocess,sys,time,urllib.request
from pathlib import Path
from merge import merge
ROOT=Path(__file__).resolve().parent
TRAIN=Path('/mnt/lustre/users/cyril-schroeder/trajcli-finetune-4b-overnight-20261203')
CURRENT=Path('/mnt/lustre/users/cyril-schroeder/trajcli-finetune-4b-compound-20261203')
PYTHON=Path('/mnt/gbi-shared/home/cyril-schroeder/software/ProteinView-trajectory-20261106/.venv/bin/python')


def digest(path):
 h=hashlib.sha256()
 with path.open('rb') as stream:
  while block:=stream.read(8*1024*1024):h.update(block)
 return h.hexdigest()


def post(base,path,value=None):
 data=None if value is None else json.dumps(value).encode()
 request=urllib.request.Request(base+path,data,{'Content-Type':'application/json'})
 with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request,timeout=180) as response:return json.load(response)


def group(name,model,base,data,label,workers=4,pilot=0):
 directory=ROOT/'results'/f'{name}-{label}-parts';directory.mkdir(parents=True,exist_ok=True)
 env=dict(os.environ,TRAJCLI_OLLAMA_URL=base,TRAJCLI_OLLAMA_MODEL=model)
 processes=[];handles=[];started=time.monotonic()
 try:
  for index in range(workers):
   output=directory/f'{index}.json';log=(directory/f'{index}.log').open('a');handles.append(log)
   args=[str(PYTHON),str(ROOT/'evaluate_shard.py'),'--shards',str(workers),'--shard-index',str(index),'--resume','--binary',str(ROOT/'trajcli'),'--data',str(data),'--model',model,'--endpoint',base,'--output',str(output)]
   if pilot:args+=['--pilot-families',str(pilot)]
   processes.append(subprocess.Popen(args,env=env,stdout=log,stderr=subprocess.STDOUT))
  for process in processes:assert process.wait(timeout=5400)==0,'Evaluator process failed; inspect shard logs'
 finally:
  for process in processes:
   if process.poll() is None:process.terminate()
  for log in handles:log.close()
 rows=[json.loads(line) for line in data.read_text().splitlines()]
 if pilot:rows=list({r['family']:r for r in reversed(rows)}.values())[::-1][:pilot]
 result=merge([json.loads((directory/f'{index}.json').read_text()) for index in range(workers)],{r['id']:r for r in rows})
 result['execution']=dict(workers=workers,wall_seconds=time.monotonic()-started,host=socket.gethostname(),gpu_backend='CUDA',ollama_version='0.40.19')
 path=ROOT/'results'/f'{name}-{label}.json';path.write_text(json.dumps(result,indent=2)+'\n')
 print(json.dumps(dict(event='EVALUATION_COMPLETE',name=name,label=label,summary=result['summary'],execution=result['execution'])),flush=True)
 return result


def main():
 p=argparse.ArgumentParser();p.add_argument('--candidate',choices=['current','continued','fresh','selected'],required=True);p.add_argument('--phase',choices=['dev','test'],required=True);args=p.parse_args()
 assert os.environ.get('SLURM_JOB_ID'),'Evaluation belongs in a GPU allocation'
 transport=json.loads((ROOT/'transport-protocol.json').read_text())
 for filename,wanted in transport['source_sha256'].items():assert digest(ROOT/filename)==wanted,('Changed evaluation transport',filename)
 assert json.loads((ROOT/'calibration-result.json').read_text())['status']=='passed'
 protocol=json.loads((ROOT/'frozen-protocol.json').read_text())
 for name,wanted in protocol['source_sha256'].items():assert digest(ROOT/'source/experiments/finetune_4b'/name)==wanted,name
 for name,wanted in json.loads((ROOT/'data-hashes.json').read_text()).items():assert digest(ROOT/'data'/name)==wanted,name
 name=args.candidate
 if name=='selected':name=json.loads((ROOT/'selection.json').read_text())['selected']
 if args.phase=='test':
  selection=json.loads((ROOT/'selection.json').read_text());assert selection['selected'] in ['continued','fresh']
 source=CURRENT if name=='current' else TRAIN/name
 export=json.loads((source/'export-result.json').read_text());gguf=source/'trajcli-qwen3-4b-q4_k_m.gguf'
 assert export['status']=='passed' and digest(gguf)==export['sha256']
 model='trajcli-eval-'+name+':20261204'
 with socket.socket() as candidate:candidate.bind(('127.0.0.1',0));port=candidate.getsockname()[1]
 base=f'http://127.0.0.1:{port}'
 store=ROOT/'model-stores'/name;store.mkdir(parents=True,exist_ok=True)
 env=dict(os.environ,OLLAMA_HOST=f'127.0.0.1:{port}',OLLAMA_MODELS=str(store),OLLAMA_NUM_PARALLEL='4',OLLAMA_MAX_LOADED_MODELS='1',OLLAMA_NO_CLOUD='1',OLLAMA_DEBUG='1')
 runtime=ROOT/'runtime/bin/ollama';server_log=(ROOT/f'{name}-{args.phase}-server.log').open('a')
 server=subprocess.Popen([str(runtime),'serve'],env=env,stdout=server_log,stderr=subprocess.STDOUT)
 try:
  for _ in range(180):
   assert server.poll() is None,'Ollama failed to start'
   try:
    version=post(base,'/api/version');break
   except Exception:time.sleep(1)
  else:raise RuntimeError('Ollama startup timed out')
  assert version['version']=='0.40.19',version
  modelfile=ROOT/f'{name}.Modelfile';modelfile.write_text((ROOT/'Modelfile.template').read_text().replace('MODEL_GGUF_PATH',str(gguf)))
  subprocess.run([str(runtime),'create',model,'-f',str(modelfile)],env=env,check=True,stdout=server_log,stderr=subprocess.STDOUT)
  shown=post(base,'/api/show',{'model':model});reference=json.loads((ROOT/'reference-model.json').read_text())
  assert shown['template']==reference['template']
  assert sorted(shown['parameters'].splitlines())==sorted(reference['parameters'].splitlines())
  assert shown['details']['quantization_level']=='Q4_K_M'
  (ROOT/f'{name}-model.json').write_text(json.dumps(shown,indent=2)+'\n')
  post(base,'/api/chat',{'model':model,'stream':False,'think':False,'messages':[{'role':'user','content':'Reply OK'}],'options':{'temperature':0,'seed':42,'num_ctx':8192,'num_predict':8},'keep_alive':'5m'})
  gpu_before=post(base,'/api/ps');assert gpu_before['models'] and gpu_before['models'][0]['size_vram']>0,'No GPU offload; stop before benchmarking'
  (ROOT/f'{name}-{args.phase}-gpu-start.json').write_text(json.dumps({'allocation':os.environ.get('SLURM_JOB_GPUS'),'visible':os.environ.get('CUDA_VISIBLE_DEVICES'),'models':gpu_before},indent=2)+'\n')
  if args.phase=='dev':
   if name=='current':
    serial=group(name,model,base,ROOT/'data/new/dev.jsonl','pilot-serial',workers=1,pilot=16)
    parallel=group(name,model,base,ROOT/'data/new/dev.jsonl','pilot-parallel',workers=4,pilot=16)
    # Hardware/batching can affect model outputs. Record differences; they do
    # not guide training or scoring. All primary models use the same setting.
    comparison=dict(serial_seconds=serial['execution']['wall_seconds'],parallel_seconds=parallel['execution']['wall_seconds'],serial_passed=serial['summary']['passed'],parallel_passed=parallel['summary']['passed'])
    (ROOT/'pilot-timing.json').write_text(json.dumps(comparison,indent=2)+'\n')
   group(name,model,base,ROOT/'data/new/dev.jsonl','dev')
  else:
   group(name,model,base,ROOT/'data/new/test.jsonl','test')
   if (ROOT/'data/new/large_eval.jsonl').exists():
    group(name,model,base,ROOT/'data/new/large_eval.jsonl','large_eval')
   for label in ['old60','old300']:group(name,model,base,ROOT/'data'/label/'test.jsonl',label)
  gpu=post(base,'/api/ps');assert gpu['models'] and gpu['models'][0]['size_vram']>0,'Inference did not use the allocated GPU'
  (ROOT/f'{name}-{args.phase}-gpu.json').write_text(json.dumps(gpu,indent=2)+'\n')
 finally:
  server.terminate()
  try:server.wait(timeout=20)
  except subprocess.TimeoutExpired:server.kill();server.wait()
  server_log.close()

if __name__=='__main__':main()
