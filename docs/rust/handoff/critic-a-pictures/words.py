import re,os,sys
root='/home/user/wt-r/rust/crates/neue-pages/src'
out={}
for d,_,fs in os.walk(root):
    for f in fs:
        if not f.endswith('.rs'):continue
        p=os.path.join(d,f);r=p[len(root)+1:]
        if 'test' in r or r.startswith('tools/'):continue
        s=open(p).read();s=s.split('#[cfg(test)]\nmod tests')[0]
        # drop comments
        lines=s.split('\n');n=0
        s='\n'.join('' if l.lstrip().startswith('//') else l for l in lines)
        for m in re.finditer(r'"((?:[^"\\]|\\.)*)"',s,re.S):
            t=re.sub(r'\\\n\s*','',m.group(1)).replace('\\u{203a}','›').replace('\\u{201c}','“').replace('\\u{201d}','”').replace('\\u{b7}','·').replace('\\u{2014}','—').replace('\\"','"')
            if len(t.split())<3 or '\n' in t:continue
            out.setdefault(r,[]).append((s[:m.start()].count('\n')+1,t))
g={}
for r,v in out.items(): g.setdefault(r.split('/')[0] if '/' in r and not r.startswith('pages/') else '/'.join(r.split('/')[:2]),[]).extend((r,)+x for x in v)
if len(sys.argv)==1:
    for k,v in sorted(g.items(),key=lambda x:-len(x[1])): print(k,len(v),sum(len(x[2]) for x in v))
else:
    for k in sys.argv[1:]:
        last=''
        for r,n,t in g.get(k,[]):
            if r!=last: print('#',r);last=r
            print(n,t)
