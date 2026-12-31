import json,os
from collections import defaultdict,Counter
S=os.path.dirname(os.path.abspath(__file__));K=defaultdict(list);A=defaultdict(list);kot=set()
def words(p):
    c=Counter()
    for l in open(p):
        o=json.loads(l)
        if 'props' not in o:
            continue
        for k in ('Text','ContentDescription','EditableText','StateDescription'):
            if k in o['props']: c[str(o['props'][k]).strip('[]')]+=1
    return c
tab=lambda s:s in('07','09','Duel','Shootout','≈43k','≈42k','≈41k')
for l in open(S+'/list'):
    p=l.split()[1]
    if not p.endswith('.jsonl'): continue
    if 'by the Rust' not in open(f'{S}/a/{p}').readline(): kot.add(p[12:-16])
    a,b=words(f'{S}/a/{p}'),words(f'{S}/b/{p}')
    g,n=a-b,b-a
    K[(tuple(sorted(g.items())),tuple(sorted(n.items())))].append(p[12:-16])
print('written by Kotlin before:',len(kot),sorted(kot))
for (g,n),v in sorted(K.items(),key=lambda x:-len(x[1])):
    f=lambda x:' | '.join((f'{c}x ' if c>1 else '')+w.replace('\n','⏎')[:260] for w,c in x)[:2600]
    print(f'## {len(v)}',' '.join(v[:60]));print('  -',f(g));print('  +',f(n))
