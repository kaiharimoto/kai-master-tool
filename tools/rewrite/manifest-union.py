# Union of two manifests' lane lines: ours' header, every lane line from both (theirs wins for a lane in both), sorted.
import subprocess, sys, json, re
def side(stage):
    return subprocess.run(['git','show',f':{stage}:fixtures/parity/manifest.json'],capture_output=True,text=True,check=True).stdout
base, ours, theirs = side(1), side(2), side(3)
def lanes(t):
    return {m.group(1): m.group(0) for m in re.finditer(r'^"([a-z0-9-]+)":\{.*?\},?$', t, re.M)}
lo, lt = lanes(ours), lanes(theirs)
lb = lanes(base)
strip = lambda s: (s or '').rstrip(',')
merged = {k: (lo[k] if k in lo and (k not in lt or strip(lt[k]) == strip(lb.get(k))) else lt[k]) for k in {**lo, **lt}}
both = [k for k in lo if k in lt and strip(lo[k]) != strip(lb.get(k)) and strip(lt[k]) != strip(lb.get(k)) and strip(lo[k]) != strip(lt[k])]
print('changed on both sides:', both)
head = ours.split('\n',1)[0]
keys = sorted(merged)
body = [merged[k].rstrip(',') + (',' if i < len(keys)-1 else '') for i,k in enumerate(keys)]
tail = ours.rstrip('\n').rsplit('\n',1)[1]
open('fixtures/parity/manifest.json','w').write('\n'.join([head]+body+[tail])+'\n')
json.load(open('fixtures/parity/manifest.json'))
print(len(lo), len(lt), len(merged))
