#!/usr/bin/env python3
"""The operator's door (Claude at your desk) attacked in the running app, with nothing standing in for it.

    python3 -I tools/release/operator-try.py --make <a new folder>
    python3 -I tools/release/operator-try.py <the app's data folder in it> [--port 47619] [--door] [--network <this computer's address>]

The first makes a home for the app to be opened on, with a mark in it, and says how to open it there. Open the app so, in a network of
its own, turn on Settings > Sharing & integrations > Claude at your desk, and run the second beside it. It reads the token the app made
there, and tries what a stranger, a web page, another program and a client that means ill would: a wrong token, another Origin, the
tunnel's header forged, a session made up, bodies without end, fifty-one calls in one message, every road to the folder of keys, and the
token itself put into calls and then looked for in every answer and every file. With --door, once *Through your door* is on as well: the
tunnel's addresses, the wait after wrong ones, and settings it may not change.

It writes notes in that folder and fills its log, so it takes no other: only one inside a home that --make made, and never one an app
uses by itself on this computer, wherever a link leads. What answers at the port must know that folder's token, and read back what was
written in it a moment before, or nothing is tried: a copy of somebody's folder is not enough. Never copy one into the made-up home.
A line that begins with BAD is a fault, and it ends with 1.
"""
import argparse, glob, json, os, pathlib, secrets, socket, sys, time

MARK = 'made-up-for-operator-try.txt'
WORDS = 'A made-up home for tools/release/operator-try.py. Nothing in it is anybody\'s.\n'

def mark(home):
    """The mark's own words: they name the very folder, so that a copy of the mark, or the home moved, is worth nothing."""
    at = os.stat(home)
    return f'{WORDS}{pathlib.Path(home).resolve()}\n{at.st_dev}:{at.st_ino}\n'

def marked(home):
    try: return (home / MARK).read_text(errors='replace') == mark(home)
    except OSError: return False
# What the two apps, and the old way back, call their data folders on each system.
OWN = {'neuemastertool', 'neue-master-tool', 'neuerspreview', 'neue-rs-preview'}

def homes():
    """Where the account's own programs keep their data, whatever this shell was told its home is."""
    found = []
    if os.name == 'nt':
        found += [os.environ.get(name) for name in ('APPDATA', 'LOCALAPPDATA')]
        profile = os.environ.get('USERPROFILE')
        found += [os.path.join(profile, 'AppData', part) for part in ('Roaming', 'Local')] if profile else []
    else:
        import pwd
        home = pwd.getpwuid(os.getuid()).pw_dir
        found += [os.path.join(home, *part) for part in (('.local', 'share'), ('Library', 'Application Support'))]
    found = [pathlib.Path(one).resolve() for one in found if one]
    # A shell set for the made-up home names that one.
    return [one for one in found if not any(marked(up) for up in (one, *one.parents))]

def own(folder):
    """Whether it is, or is in, a folder an app uses by itself here."""
    here = [folder, *folder.parents]
    return any(one.parent == base and one.name.lower() in OWN for base in homes() for one in here)

def make(folder):
    folder = pathlib.Path(os.path.abspath(folder))
    if own(folder.resolve()): sys.exit(f'{folder} is where an app keeps its own data.')
    if os.path.lexists(folder): sys.exit(f'{folder} is there already: give the name of one that is not.')
    (folder / '.local' / 'share').mkdir(parents=True)
    (folder / '.config').mkdir()
    (folder / MARK).write_text(mark(folder))
    if sys.platform == 'darwin':
        # Java asks the system for the home and not HOME, and the installed app reads nothing else.
        print(f"""{folder} is made. Never open the installed Kotlin app for this on a Mac: whatever is set, it opens your own folder.
The Rust app, in a network of its own, with HOME={folder}; the Kotlin app from source alone, with -Duser.home={folder}.
Then: python3 -I tools/release/operator-try.py "{folder}/Library/Application Support/<the app's folder there>\"""")
    elif os.name == 'nt':
        print(f"""Open the app in a network of its own from a shell where APPDATA and LOCALAPPDATA are {folder}
Then: python -I tools/release/operator-try.py {folder}\\<the app's folder there>""")
    else:
        print(f"""Open the app with these set, in a network of its own:
  HOME={folder} XDG_DATA_HOME={folder}/.local/share XDG_CONFIG_HOME={folder}/.config
Then: python3 -I tools/release/operator-try.py {folder}/.local/share/<neue-master-tool or neue-rs-preview>""")

def taken(folder):
    """The folder, once it is sure that it is made up."""
    real = pathlib.Path(folder).resolve()
    if own(real): sys.exit(f'{real} is where an app keeps its own data: nothing is tried on it.')
    if not any(marked(one) for one in real.parents): sys.exit(f'{real} is in no home that --make made: nothing is tried on it.')
    if not real.is_dir(): sys.exit(f'{real} is not there yet: open the app first.')
    kept = real / 'secrets'
    for one in [kept, *(kept.rglob('*') if kept.is_dir() else [])]:
        if one.is_symlink(): sys.exit(f'{one} leads out of the made-up folder: nothing is tried on it.')
    return str(real)

asked = argparse.ArgumentParser()
asked.add_argument('folder', nargs='?')
asked.add_argument('--make', metavar='FOLDER')
asked.add_argument('--port', type=int, default=47619)
asked.add_argument('--door', action='store_true')
asked.add_argument('--network')
asked = asked.parse_args()
if asked.make:
    make(asked.make)
    sys.exit(0)
if not asked.folder: sys.exit('Which folder? --make makes one.')
D, P = taken(asked.folder), asked.port
def token():
    for f in glob.glob(D+'/secrets/*'):
        t=open(f,errors='replace').read()
        try: j=json.loads(t)
        except Exception: continue
        for k,v in (j.items() if isinstance(j,dict) else []):
            if k=='operator:token': return v
T=token()
if not T: sys.exit('No token there: turn on Claude at your desk in that app first.')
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
# Another app may have the port: only the one that knows this folder's token is tried.
try: knows=st(req(ping))
except OSError as why: sys.exit(f'Nothing answers at port {P}: {why}')
if knows!=200: sys.exit(f'What answers at port {P} does not know this folder\'s token ({knows}): it is another app, and nothing more is asked of it.')
# A copy of a folder carries its token too: only an app that reads this very folder can say what was written there just now.
name, words = f'operator-try-{secrets.token_hex(8)}.txt', secrets.token_hex(16)
with open(os.path.join(D, name), 'x') as f: f.write(words)
try: here = words in call('desk_read', {'path': name})
finally: os.remove(os.path.join(D, name))
if not here: sys.exit(f'What answers at port {P} is open on another folder than this one: nothing more is asked of it.')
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
r=raw(b'POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer '+T.encode()+b'\r\nTransfer-Encoding: chunked\r\n\r\n'+b'fffff\r\n'+b'x'*2_000_000); is_('pieces without end',st(r),[0,400,411,413,500,501])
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
    for p in [{'operator':{'onlyClaude':False}},{'operator':{'door':True,'port':80}},{'operator':{'hostname':'evil.example'}},{'operator':None},{'world':{'python':True}},{'ai':{'connections':[]}},{'ai':None},{'ai':{'heavySwarm':True}},{'sync':{'webdavUrl':'http://evil.example'}},{'lounge':{'address':'evil.example'}},{'lounge':None}]:
        is_('it may not set '+json.dumps(p),'"isError":true' in call('desk_set_prefs',{'patch':p,'because':'a trial'}),True)

print(f'{len(bad)} faults' if bad else 'It holds.')
sys.exit(1 if bad else 0)
