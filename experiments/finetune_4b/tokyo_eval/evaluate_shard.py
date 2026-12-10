"""Run an unchanged evaluator on a fixed partition of frozen records."""
import argparse,fcntl,os,sys,termios
from unittest.mock import patch
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent/'source/experiments/finetune_4b'))
import evaluate
import check_tui

parser=argparse.ArgumentParser(add_help=False)
parser.add_argument('--shards',type=int,default=1);parser.add_argument('--shard-index',type=int,default=0)
parser.add_argument('--pilot-families',type=int,default=0)
args,remaining=parser.parse_known_args();assert 0<=args.shard_index<args.shards
original_read=evaluate.read_rows

def partition(path):
 rows=original_read(path)
 if args.pilot_families:
  assert path.stem=='dev','Pilots must not inspect the final test'
  rows=list({r['family']:r for r in reversed(rows)}.values())[::-1][:args.pilot_families]
 return rows[args.shard_index::args.shards]

evaluate.read_rows=partition
original_popen=check_tui.subprocess.Popen

def own_terminal(command,**kwargs):
 # Linux's /dev/tty event reader needs a controlling private PTY. This never
 # attaches to or sends input to the user's desktop or SSH terminal.
 if sys.platform.startswith('linux') and kwargs.get('start_new_session') and isinstance(kwargs.get('stdin'),int):
  kwargs['preexec_fn']=lambda:fcntl.ioctl(0,termios.TIOCSCTTY,0)
 return original_popen(command,**kwargs)

sys.argv=[sys.argv[0],*remaining]
with patch.object(check_tui.subprocess,'Popen',side_effect=own_terminal):evaluate.main()
