import os,sys,numpy as np
from PIL import Image
from collections import defaultdict
S=os.path.dirname(os.path.abspath(__file__)); K=defaultdict(list)
for l in open(S+'/list'):
    st,p=l.split()
    if not p.endswith('.png'): continue
    n=p[len('fixtures/ui/'):-4]
    if st!='M': K[(st,)].append(n);continue
    a=Image.open(f'{S}/a/{p}').convert('RGB');b=Image.open(f'{S}/b/{p}').convert('RGB')
    if a.size!=b.size: K[('size',a.size,b.size)].append(n);continue
    d=np.abs(np.asarray(a).astype(int)-np.asarray(b)).max(2)>0
    if not d.any(): K[('same',)].append(n);continue
    r=np.where(d.any(1))[0];c=np.where(d.any(0))[0]
    K[(a.size,(c[0],r[0],c[-1],r[-1]))].append((n,round(100*d.mean(),2)))
for k,v in sorted(K.items(),key=lambda x:-len(x[1])): print(len(v),k,v)
