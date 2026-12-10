"""Merge complete disjoint evaluator partitions without rescoring outcomes."""
import argparse,json
from pathlib import Path


def merge(reports,expected):
 assert reports
 first=reports[0];rows=[];seen=set()
 for report in reports:
  assert all(report[k]==first[k] for k in ['model','data_sha256','binary_sha256','mode'])
  assert report['summary']['total']==len(report['rows'])
  for row in report['rows']:
   assert row['id'] not in seen,'Duplicate case '+row['id']
   assert row['id'] in expected and all(row[k]==expected[row['id']][k] for k in ['request','family'])
   assert row.get('model_calls',0)>0,'Missing model response: '+row['id']
   seen.add(row['id']);rows.append(row)
 assert seen==expected.keys(),('Incomplete coverage',len(seen),len(expected))
 return {**{k:v for k,v in first.items() if k not in ['rows','summary']},'rows':sorted(rows,key=lambda r:r['id']),'summary':{'passed':sum(r['passed'] for r in rows),'total':len(rows)}}

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--data',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('shards',nargs='+',type=Path);a=p.parse_args()
 expected={r['id']:r for r in map(json.loads,a.data.read_text().splitlines())}
 result=merge([json.loads(f.read_text()) for f in a.shards],expected)
 a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result['summary']))
