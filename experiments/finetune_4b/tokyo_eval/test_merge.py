from merge import merge
base=dict(model='m',data_sha256='d',binary_sha256='b',mode='held-out evaluation')
a=dict(id='a',request='A',family='f',passed=True,model_calls=1);b=dict(id='b',request='B',family='f',passed=False,model_calls=1)
reports=[dict(base,rows=[r],summary=dict(total=1,passed=int(r['passed']))) for r in [a,b]]
expected={r['id']:r for r in [a,b]}
assert merge(reports,expected)['summary']==dict(passed=1,total=2)
for bad in [[reports[0]],[reports[0],reports[0]]]:
 try:merge(bad,expected)
 except AssertionError:pass
 else:raise AssertionError('Accepted incomplete or duplicated results')
print('Disjoint merge, exact coverage, and duplicate/missing-row rejection passed.')
