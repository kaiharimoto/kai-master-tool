#!/usr/bin/env python3
"""The operator's door (Claude at your desk) attacked in the running app, with nothing standing in for it.

    python3 -I tools/release/operator-try.py <the app's data folder> [--port 47619] [--door] [--network <this computer's address>]

Open the app on a made-up data folder in a network of its own, turn on Settings > Sharing & integrations > Claude at your desk, and
run this beside it. It reads the token the app made there, and tries what a stranger, a web page, another program and a client that
means ill would: a wrong token, another Origin, the tunnel's header forged, a session made up, bodies without end, fifty-one calls in
one message, every road to the folder of keys, and the token itself put into calls and then looked for in every answer and every file.
With --door, once *Through your door* is on as well: the tunnel's addresses, the wait after wrong ones, and settings it may not change.
Never on a real person's folder: it writes notes there and fills the log. A line that begins with BAD is a fault, and it ends with 1.
"""
import argparse, glob, json, os, socket, sys, time

asked = argparse.ArgumentParser()
asked.add_argument('folder')
asked.add_argument('--port', type=int, default=47619)
asked.add_argument('--door', action='store_true')
asked.add_argument('--network')
asked = asked.parse_args()
D, P = asked.folder.rstrip('/'), asked.port
def token():
    for f in glob.glob(D+'/secrets/*'):
        t=open(f,errors='replace').read()
        try: j=json.loads(t)
        except Exception: continue
        for k,v in (j.items() if isinstance(j,dict) else []):
            if k=='operator:token': return v
T=token(); assert T, os.listdir(D+'/secrets')
def raw(b, host='127.0.0.1', wait=10):
    s=socket.create_connection((host,P),timeout=wait); s.settimeout(wait)
    try: s.sendall(b)
    except OSError: pass
    out=b''
    try:
        while True:
            c=s.recv(65536)
            if not c: break
            out+=c
            head,_,body=out.partition(b'\r\n\r\n')
            if _:
                l=[h for h in head.lower().split(b'\r\n') if h.startswith(b'content-length:')]
                if l and len(body)>=int(l[0].split(b':')[1]): break
                if not l and b' 204' in head[:20]: break
    except OSError: pass
    s.close(); return out
def req(body='', auth=T, more=(), path='/mcp', method='POST', ctype='application/json'):
    b=body.encode() if isinstance(body,str) else body
    h=[f'{method} {path} HTTP/1.1','Host: 127.0.0.1',f'Content-Length: {len(b)}','Content-Type: '+ctype,'Connection: close']
    if auth is not None: h.append('Authorization: Bearer '+auth)
    h+=[f'{k}: {v}' for k,v in more]
    return raw(('\r\n'.join(h)+'\r\n\r\n').encode()+b)
def st(r): return int(r.split(b' ')[1]) if r else 0
def call(name,args,**k):
    r=req(json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':name,'arguments':args}}),**k)
    return r.partition(b'\r\n\r\n')[2].decode(errors='replace')
ping='{"jsonrpc":"2.0","id":1,"method":"ping"}'
bad=[]
def is_(what,got,want):
    ok = got in want if isinstance(want,(list,tuple,set)) else got==want
    print(('ok  ' if ok else 'BAD ')+what,got); 
    if not ok: bad.append(what)
is_('the right token',st(req(ping)),200)
# the token's compare
is_('no token',st(req(ping,auth=None)),[401,429])
for n,t in {'one short':T[:-1],'one more':T+'x','other case':T.swapcase(),'empty':'','with a space':T+' x'}.items(): is_('token '+n,st(req(ping,auth=t)),[401,429])
is_('after many wrong ones the right one goes in',st(req(ping)),200)
is_('Basic',st(req(ping,auth=None,more=[('Authorization','Basic '+T)])),[401,429])
is_('in the query',st(req(ping,auth=None,path='/mcp?token='+T)),[401,429])
is_('twice',st(req(ping,more=[('Authorization','Bearer x')])),400)
# an origin
for o in ['https://evil.example','http://127.0.0.1.evil.example','http://localhost.evil.example','null','file://','http://127.0.0.1@evil.example','http://evil.example#127.0.0.1']:
    is_('origin '+o,st(req(ping,more=[('Origin',o)])),403)
is_('origin of this computer',st(req(ping,more=[('Origin','http://127.0.0.1:47619')])),[200,403])
is_('origin said twice',st(req(ping,more=[('Origin','http://127.0.0.1'),('Origin','https://evil.example')])),400)
is_('a page may not ask first',st(req('',method='OPTIONS',more=[('Origin','https://evil.example'),('Access-Control-Request-Method','POST')])),405)
r=req(ping); is_('nothing lets another site read',b'access-control-allow' in r.lower(),False)
if not asked.door:
    # the tunnel's header, forged here
    for ip in ['160.79.104.1','127.0.0.1','::1','10.9.8.7','x','160.79.104.1, 1.2.3.4']:
        is_('forged '+ip+' with the door shut',st(req(ping,more=[('CF-Connecting-IP',ip)])),403)
is_('forged twice',st(req(ping,more=[('CF-Connecting-IP','160.79.104.1'),('CF-Connecting-IP','127.0.0.1')])),400)
is_('X-Forwarded-For changes nothing',st(req(ping,auth='x',more=[('X-Forwarded-For','9.9.9.9')])),[401,429])
# from the network
if asked.network:
    try: raw(b'GET / HTTP/1.1\r\n\r\n', host=asked.network, wait=3); is_('from the network', 'answered', 'refused')
    except OSError: is_('from the network', 'refused', 'refused')
# a session
big='a'*100000
for s in ['made-up','../../secrets',"' or 1=1",big[:6000]]: is_('session '+s[:12],st(req(ping,more=[('Mcp-Session-Id',s)])),[200,400,404,431])
is_('the session of another, ended by a stranger',st(req('',auth='x',method='DELETE',more=[('Mcp-Session-Id','a')])),[401,429])
# a body without end, a head without end, slow ones
t=time.time(); r=raw(b'POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer '+T.encode()+b'\r\nContent-Length: 99999999999\r\n\r\n'+b'x'*3_000_000); is_('a body too long',st(r),[0,400,413]); is_('at once',time.time()-t<5,True)
r=raw(b'POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer '+T.encode()+b'\r\nTransfer-Encoding: chunked\r\n\r\n'+b'fffff\r\n'+b'x'*2_000_000); is_('pieces without end',st(r),[0,400,411,413,501])
r=raw(b'POST /mcp HTTP/1.1\r\n'+b'X: '+b'y'*3_000_000); is_('a head without end',st(r),[0,400,413,431])
r=raw(b'POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer '+T.encode()+b'\r\nContent-Length: 5\r\nContent-Length: 50\r\n\r\nhello'); is_('two lengths',st(r),[0,400])
idle=[]
for i in range(200):
    try:
        s=socket.create_connection(('127.0.0.1',P),timeout=2); s.sendall(b'POST /mcp HT'); idle.append(s)
    except OSError: break
t=time.time(); is_(f'with {len(idle)} stalled',st(req(ping)),200); is_('soon',time.time()-t<3,True)
[s.close() for s in idle]
# so many in one message
one=json.loads(ping); is_('fifty',st(req(json.dumps([one]*50))),200); is_('fifty-one',st(req(json.dumps([one]*51))),413)
is_('deep',st(req('['*200000)),[200,400,413]); is_('still there',st(req(ping)),200)
# what holds a secret
def leaks(x): return T in x
seen=[]
for p in ['secrets','secrets/','secrets/credentials.json','./secrets/credentials.json','SECRETS/credentials.json','logs/../secrets/credentials.json','secrets//credentials.json','secrets/./credentials.json','%2e%2e/secrets/credentials.json','../../../../../../../etc/passwd','/etc/passwd',D+'/secrets/credentials.json','secrets\\credentials.json','cli-run','browser','link/credentials.json','link2']:
    for tool in ['desk_read','desk_files']:
        got=call(tool,{'path':p})
        if leaks(got) or 'root:' in got: is_(tool+' '+p,'LEAKS','')
        seen.append((tool,p,got[got.find('"text"'):][:110]))
for s in seen[::1]: print('   ',s)
# the token put into calls, and then looked for in what is kept and shown
call('desk_note',{'text':'My key is '+T}); call(T,{T:T}); call('desk_read',{'path':T}); req(json.dumps({'jsonrpc':'2.0','id':1,'method':T}),more=[('User-Agent','agent '+T)])
half=len(T)//2
for tool,a in [('desk_log',{}),('desk_status',{}),('desk_prefs',{}),('desk_tree',{}),('desk_runs',{}),('desk_crashes',{}),('desk_digest',{}),('desk_inbox',{}),('desk_decisions',{}),('desk_read',{'path':'operator/log.jsonl'}),('desk_read',{'path':'logs/neue.log'})]:
    got=call(tool,a); is_(tool+' names no key',leaks(got) or T[:half] in got,False)
time.sleep(1)
for root,_,fs in os.walk(D):
    for f in fs:
        p=os.path.join(root,f)
        if '/secrets/' in p or os.path.islink(p): continue
        b=open(p,'rb').read()
        if T.encode() in b: is_('kept in '+os.path.relpath(p,D),True,False)
is_('the last one still answers',st(req(ping)),200)

if asked.door:
    C=[('CF-Connecting-IP','160.79.104.1')]
    is_('Claude, with the token',st(req(ping,more=C)),200)
    is_('Claude, without',st(req(ping,auth=None,more=C)),401)
    for ip in ['160.79.103.255','160.79.112.0','::ffff:9.9.9.9','127.0.0.1','::1','10.9.8.7','x','160.79.104.1, 1.2.3.4']: is_('outside '+ip,st(req(ping,more=[('CF-Connecting-IP',ip)])),403)
    for i in range(6): r=st(req(ping,auth='x',more=C))
    is_('six wrong ones wait',r,429); is_('the right one does not',st(req(ping,more=C)),200); is_('nor this computer',st(req(ping)),200)
    is_('blank is this computer',st(req(ping,more=[('CF-Connecting-IP',' '),('Origin','https://evil.example')])),403)
    for p in [{'operator':{'onlyClaude':False}},{'operator':{'door':True,'port':80}},{'operator':{'hostname':'evil.example'}},{'operator':None},{'world':{'python':True}},{'ai':{'connections':[]}},{'ai':None},{'ai':{'heavySwarm':True}},{'sync':{'url':'http://evil.example'}}]:
        is_('it may not set '+json.dumps(p),'"isError":true' in call('desk_set_prefs',{'patch':p,'because':'a trial'}),True)

print(f'{len(bad)} faults' if bad else 'It holds.')
sys.exit(1 if bad else 0)
