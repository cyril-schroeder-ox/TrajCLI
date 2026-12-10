import importlib.util,json,os,sys,tempfile
from pathlib import Path
from unittest.mock import patch
spec=importlib.util.spec_from_file_location('runner',Path(__file__).with_name('run_gpu.py'));m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
class Socket:
 def __enter__(self):return self
 def __exit__(self,*args):pass
 def bind(self,*args):pass
 def getsockname(self):return ('127.0.0.1',23456)
class Server:
 def __init__(self,*args,**kwargs):pass
 def poll(self):return None
 def terminate(self):pass
 def wait(self,**kwargs):return 0
 def kill(self):pass
with tempfile.TemporaryDirectory() as folder:
 root=Path(folder);m.ROOT=root;m.CURRENT=root/'current';m.CURRENT.mkdir();m.TRAIN=root/'train'
 (root/'calibration-result.json').write_text(json.dumps({'status':'passed'}));(root/'frozen-protocol.json').write_text(json.dumps({'source_sha256':{}}));(root/'data-hashes.json').write_text('{}');(root/'transport-protocol.json').write_text(json.dumps({'source_sha256':{}}))
 (m.CURRENT/'trajcli-qwen3-4b-q4_k_m.gguf').write_bytes(b'weights')
 (m.CURRENT/'export-result.json').write_text(json.dumps({'status':'passed','sha256':m.digest(m.CURRENT/'trajcli-qwen3-4b-q4_k_m.gguf')}))
 (root/'Modelfile.template').write_text('FROM MODEL_GGUF_PATH');(root/'reference-model.json').write_text(json.dumps({'template':'T','parameters':'p'}))
 seen=[]
 def group(name,model,base,data,label,workers=4,pilot=0):
  seen.append((label,workers,pilot));return {'execution':{'wall_seconds':2},'summary':{'passed':1}}
 def post(base,path,value=None):
  return {'/api/chat':{},'/api/version':{'version':'0.40.19'},'/api/show':{'template':'T','parameters':'p','details':{'quantization_level':'Q4_K_M'}},'/api/ps':{'models':[{'size_vram':1}]}}[path]
 with patch.dict(os.environ,SLURM_JOB_ID='test'),patch.object(m.socket,'socket',return_value=Socket()),patch.object(m.subprocess,'Popen',Server),patch.object(m.subprocess,'run'),patch.object(m,'post',side_effect=post),patch.object(m,'group',side_effect=group):
  with patch.object(sys,'argv',['runner','--candidate','current','--phase','dev']):m.main()
  assert seen==[('pilot-serial',1,16),('pilot-parallel',4,16),('dev',4,0)],seen
  try:
   with patch.object(sys,'argv',['runner','--candidate','current','--phase','test']):m.main()
  except FileNotFoundError:pass
  else:raise AssertionError('Test started before model selection')
print('GPU runner dry-run passed; sealed tests require prior selection.')
