import subprocess,os,random,sys,json,tempfile,shutil,re
S=os.environ['CROSS_ROOT']  # holds cross.old and cross.new, and the made-up devices' folders
class Dev:
    def __init__(s,name,ver,base):
        s.name,s.ver,s.base=name,ver,base; s.data=f'{base}/{name}'; s.p=None; s.start()
    def start(s):
        s.out=f'{s.base}/{s.name}.out'; open(s.out,'w').close(); s.f=open(s.out)
        env=dict(os.environ,CROSS_DATA=s.data,CROSS_NAME=s.name,CROSS_VERSION={'old':'1.90.3','new':'2.1.0'}[s.ver],CROSS_OUT=s.out)
        s.p=subprocess.Popen([f'{S}/cross.{s.ver}','--exact','sync::tests::zz_cross::zz_cross','--nocapture'],stdin=subprocess.PIPE,stdout=open(f'{s.base}/{s.name}.log','a'),stderr=subprocess.STDOUT,env=env,text=True)
    def swap(s,ver):
        s.p.stdin.close(); s.p.wait(); s.ver=ver; s.start()
    def do(s,*w):
        s.p.stdin.write('\t'.join(map(str,w))+'\n'); s.p.stdin.flush()
        import time; buf=''
        t=time.time()
        while True:
            l=s.f.readline(); buf+=l
            if buf.endswith('\n'): return buf[:-1]
            if not l:
                if s.p.poll() is not None: raise Exception(f'{s.name} {s.ver} died on {w}: '+open(f'{s.base}/{s.name}.log').read()[-1500:])
                time.sleep(0.0005)
            if time.time()-t>60: raise Exception('hang')
    def end(s):
        s.p.stdin.close(); s.p.wait()
def run(seed,steps=60,vers=('new','old','new'),swaps=True,verbose=False):
    r=random.Random(seed); base=tempfile.mkdtemp(dir=f'{S}/cr'); place=f'{base}/place'; os.mkdir(place)
    names=['Desk','Phone','Laptop'][:len(vers)]
    D=[Dev(n,v,base) for n,v in zip(names,vers)]
    clock=1_800_000_000_000
    tok=0; want={}; dropped=set(); decks={d.name:{} for d in D}; webs={d.name:{} for d in D}; log=[]
    def view(d):
        t=d.do('text'); out={}
        for part in t.split('\t'):
            k,_,v=part.partition('='); out[k]=v
        return out
    try:
        for step in range(steps):
            clock+=r.randint(1000,600000)
            d=r.choice(D); d.do('clock',clock)
            op=r.choice(['deck','deck','mem','mem','web','webnotes','game','game','scale','cap','sync','sync','sync','sync','drop','guide','sess','replay','marks','marks','plant','swap'])
            tok+=1; T=900000000+tok; said=''
            if op=='deck':
                ids=[k for k in view(d) if k.startswith('decks/')]
                if ids and r.random()<.6: i=r.choice(ids)[6:-5]
                else: i=f'd{tok}'
                # an edit adds a card to what stands
                cur=view(d).get(f'decks/{i}.json'); c=[]; nm=f'Deck {i}'
                if cur:
                    j=json.loads(cur); c=j.get('main',[]); nm=j['name']
                said=d.do('deck',i,nm,','.join(map(str,c+[T]))); want[T]=('deck',i)
            elif op=='drop':
                ids=[k for k in view(d) if k.startswith('decks/')]
                if ids and r.random()<.4:
                    k=r.choice(ids); 
                    for n in re.findall(r'9000\d{5}',view(d)[k]): want.pop(int(n),None); dropped.add(int(n))
                    said=d.do('drop',k[6:-5])
            elif op=='mem':
                cur=d.do('read','ai/MEMORY.md'); cur='' if cur=='-' else cur
                said=d.do('write','ai/MEMORY.md',cur+f'- note {T}\\n'); want[T]=('mem',)
            elif op=='web': said=d.do('web',f'Web {T}'); want[T]=('web',)
            elif op=='webnotes':
                ws=[k for k in view(d) if k.startswith('webs/')]
                if ws:
                    said=d.do('webnotes',r.choice(ws)[5:-5],f'words{tok}')
            elif op=='game':
                said=d.do('game',json.dumps({"id":f"g{T}","at":clock,"deckId":None,"opponent":"x","opponentName":"Foe","turn":"first","result":"win"})); want[T]=('game',)
            elif op in('scale','cap'): said=d.do(op,{'scale':r.choice([1,1.25,1.5]),'cap':r.randint(50,99)}[op]); 
            elif op=='guide': said=d.do('write',f'ai/guides/g{r.randint(1,3)}.md',f'- guide {T}\\n')
            elif op=='sess': said=d.do('write',f'ai/sessions/s{tok}.json',json.dumps({"id":f"s{tok}","title":str(T),"turns":[]})); want[T]=('sess',)
            elif op=='replay': said=d.do('write',f'duel/replays/r{tok}.json',json.dumps({"name":str(T)})); want[T]=('replay',)
            elif op=='play' :
                said=d.do('write',f'ai/predictions.json',d.do('read','ai/predictions.json') if False else '[]') if False else ''
            elif op=='marks' and d.ver=='new':
                cur=d.do('read','ai/remembered/MEMORY.json'); j=json.loads(cur) if cur!='-' else {"marks":[]}
                j['marks'].append({"id":f"m{T}","chat":"c","at":clock}); said=d.do('write','ai/remembered/MEMORY.json',json.dumps(j)); want[T]=('marks',)
            elif op=='plant' and os.environ.get('PLANT'):
                rs=[k for k in view(d) if k.startswith('duel/replays')]
                if rs: said=d.do('unfile',rs[0])
            elif op=='swap':
                if swaps and r.random()<.5:
                    to={'old':'new','new':'old'}[d.ver]; d.swap(to); said='-> '+to
                else: d.do('settle'); d.do('restart')
            else: said=d.do('sync',place)
            log.append(f'{step} {d.name}({d.ver}) {op} {T}: {said}')
            if 'FAILED' in said or 'refused' in said: raise Exception('said: '+said)
        # to rest
        for _ in range(4):
            for d in D:
                clock+=5000; d.do('clock',clock); s=d.do('sync',place); log.append(f'rest {d.name}({d.ver}): {s}')
                if 'FAILED' in s: raise Exception(s)
        V=[view(d) for d in D]
        for d,v in zip(D[1:],V[1:]):
            if v!=V[0]:
                diff=[k for k in set(v)|set(V[0]) if v.get(k)!=V[0].get(k)]
                raise Exception(f'{d.name} and {D[0].name} differ: '+'; '.join(f'{k}: {V[0].get(k)!s:.200} | {v.get(k)!s:.200}' for k in diff[:4]))
        if not s.startswith('sent 0 received 0'): raise Exception('never at rest: '+s)
        every=' '.join(V[0].values())
        lost=[(t,w) for t,w in want.items() if str(t) not in every]
        if lost: raise Exception(f'lost {lost}')
        for d in D: d.end()
        (open(f'{S}/cr/ok.log','w').write('\n'.join(log)+repr(len(want))) if seed%50==1 else 0); shutil.rmtree(base); return None
    except Exception as e:
        for d in D:
            try: d.end()
            except Exception: pass
        open(f'{S}/cr/fail-{seed}.log','w').write('\n'.join(log)+'\n'+str(e)); shutil.rmtree(base,ignore_errors=True)
        return str(e)
if __name__=='__main__':
    a,b=int(sys.argv[1]),int(sys.argv[2]); vers=sys.argv[3].split(',') if len(sys.argv)>3 else ('new','old','new'); sw=(sys.argv[4]=='1') if len(sys.argv)>4 else True
    os.makedirs(f'{S}/cr',exist_ok=True); bad=0
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(4) as x:
        for seed,e in zip(range(a,b),x.map(lambda s: run(s,60,vers,sw),range(a,b))):
            if e: bad+=1; print(seed,e[:700])
    print('done',b-a,'bad',bad)
