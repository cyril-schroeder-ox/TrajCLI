"""Summarise paired held-out outcomes, resampling complete task families."""
import argparse
import collections
import json
from pathlib import Path
import random
import statistics


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--baseline',type=Path,required=True);p.add_argument('--tuned',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True);args=p.parse_args()
    base=json.loads(args.baseline.read_text());tuned=json.loads(args.tuned.read_text())
    assert base['data_sha256']==tuned['data_sha256'] and base['binary_sha256']==tuned['binary_sha256']
    b={r['id']:r for r in base['rows']};t={r['id']:r for r in tuned['rows']}
    assert b.keys()==t.keys() and len(b)>0
    grouped=collections.defaultdict(list)
    for key in b:
        assert b[key]['request']==t[key]['request'] and b[key]['family']==t[key]['family']
        grouped[b[key]['family']].append(key)
    families={name:dict(total=len(keys),baseline=sum(b[k]['passed'] for k in keys),tuned=sum(t[k]['passed'] for k in keys)) for name,keys in grouped.items()}
    assert len({row['total'] for row in families.values()})==1, 'Family means require balanced family sizes'
    delta=[(row['tuned']-row['baseline'])/row['total'] for row in families.values()]
    rng=random.Random(1776)
    samples=sorted(statistics.mean(rng.choices(delta,k=len(delta))) for _ in range(10000))
    def metrics(run):
        rows=run['rows'];times=[r['inference_seconds'] for r in rows if r.get('model_calls',0)>0]
        return dict(model=run['model'],passed=sum(r['passed'] for r in rows),total=len(rows),
                    accuracy=sum(r['passed'] for r in rows)/len(rows),
                    median_model_seconds=statistics.median(times),
                    median_end_to_end_seconds=statistics.median(r['elapsed_seconds'] for r in rows),
                    repairs=sum(r.get('repair_calls',0) for r in rows),
                    model_calls=sum(r.get('model_calls',0) for r in rows),
                    no_model_response=[r['id'] for r in rows if not r.get('model_calls')])
    result=dict(baseline=metrics(base),tuned=metrics(tuned),families=families,
                improvement_percentage_points=100*statistics.mean(delta),
                family_bootstrap_95_percentile_interval_percentage_points=[100*samples[249],100*samples[9749]],
                newly_correct=[k for k in b if not b[k]['passed'] and t[k]['passed']],
                regressions=[k for k in b if b[k]['passed'] and not t[k]['passed']],
                both_wrong=[k for k in b if not b[k]['passed'] and not t[k]['passed']],
                protocol=f'{len(b)} frozen requests, {len(families)} composition families; paired family bootstrap with 10000 resamples, seed 1776; one training seed',
                data_sha256=base['data_sha256'],binary_sha256=base['binary_sha256'])
    args.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))


if __name__=='__main__':main()
