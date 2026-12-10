"""Execute every training/dev label in one isolated, serial viewer batch."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shlex
import tempfile
import time
from evaluate import Harness,read_rows


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--binary',type=Path,required=True);p.add_argument('--data',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True)
    p.add_argument('--shards',type=int,default=1);p.add_argument('--shard-index',type=int,default=0)
    args=p.parse_args()
    assert 0<=args.shard_index<args.shards
    records=read_rows(args.data);total_records=len(records)
    records=records[args.shard_index::args.shards]
    with tempfile.TemporaryDirectory(prefix='trajcli-label-batch-') as temporary:
        root=Path(temporary);root.chmod(0o700);h=Harness(args.binary,root)
        try:
            batches=[];commands=[];mapping=[]
            for row in records:
                additions=['pause','load '+shlex.quote(str(h.baseline)),'text on']
                left,right=row.get('fixture_chains',row['scene']['chains'])
                # Full starting states are checked by the oracle calibration.
                # Command validity only needs an existing layer for layer edits.
                prerequisites=[c for c in row.get('initial_commands',[]) if c.startswith('layer add marker ')]
                for command in prerequisites+row['gold']['commands']:
                    command=re.sub(r'\b'+re.escape(left)+r'\b','A',command)
                    command=re.sub(r'\b'+re.escape(right)+r'\b','B',command)
                    additions.append(command)
                if len(commands)+len(additions)>3500:
                    batches.append((commands,mapping));commands=[];mapping=[]
                commands.extend(additions);mapping.extend([row['id']]*len(additions))
            if commands:batches.append((commands,mapping))
            total=0
            for index,(commands,mapping) in enumerate(batches):
                assert len(commands)<4096
                h.view.timeout=600
                future=h.pool.submit(lambda:h.view.run(commands));deadline=time.monotonic()+610
                while not future.done() and time.monotonic()<deadline:
                    h.session.pump(.05)
                    assert h.session.child.poll() is None,'Private viewer exited'
                assert future.done(),'Label batch timed out'
                try:future.result()
                except Exception as error:
                    match=re.search(r'Line (\d+)',str(error))
                    if match:raise RuntimeError(mapping[int(match[1])-1]+': '+str(error)) from error
                    raise
                total+=len(commands)
                print(json.dumps(dict(batch=index+1,batches=len(batches),commands_checked=total)),flush=True)
            result=dict(status='passed',records=len(records),commands=total,total_records=total_records,
                        shards=args.shards,shard_index=args.shard_index,
                        validated_ids_sha256=hashlib.sha256('\n'.join(r['id'] for r in records).encode()).hexdigest(),
                        data_sha256=hashlib.sha256(args.data.read_bytes()).hexdigest(),
                        method='All reference commands executed serially with baseline restoration and existing-layer prerequisites; full scene contexts checked separately by oracle calibration; chain identifiers mapped to equivalent synthetic chains')
            args.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result),flush=True)
        finally:h.close()


if __name__=='__main__':main()
