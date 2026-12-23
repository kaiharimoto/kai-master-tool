import numpy as np
W,FE,OVER,LEAST,SYL,EN,STRETCH=500,25,1.6,.006,4,20,75
def run(levels,first=20000,later=60000,start=0):
    lv=np.zeros(W);vo=np.zeros(W,bool);floor=0;r=0;now=0;last=0;heard=False;silent=False;out=[]
    for fed,l in enumerate(levels):
        at=start+fed*42
        i=fed%W
        if vo[i]: now-=1
        vo[i]=False;lv[i]=l
        if fed%FE==0:
            n=min(fed+1,W);floor=np.sort(lv[:n])[n//10]
        idx=[]
        if l>max(LEAST,floor*OVER): r+=1
        else:
            if SYL<=r<=STRETCH: idx=[(fed-k)%W for k in range(1,r+1)]
            r=0
        for j in idx:
            if not vo[j]: now+=1;vo[j]=True
        if now>=EN: heard=True;last=at
        s=at-last>=(later if heard else first)
        if s!=silent: out.append((round(at/1000),s)); silent=s
    return out
R=16000
def lev(x): 
    n=len(x)//672; return np.minimum(1,4*np.sqrt((x[:n*672].reshape(n,672)**2).mean(1)))
def hiss(g,a,s=62): return g.standard_normal(s*R)*a
def voice(g,rms,pause=1.,s=62,gate=False):
    x=np.zeros(s*R);at=0
    while at<len(x):
        end=min(len(x),at+int(g.uniform(1,3.5)*R))
        while at<end:
            n=min(end-at,int(g.uniform(.13,.32)*R));t=np.arange(n)
            v=sum(np.sin(2*np.pi*120*g.uniform(.98,1.02)*h*t/R+g.uniform(0,6))/h for h in range(1,13))
            x[at:at+n]=v*g.uniform(.4,1.2)*np.sin(np.pi*t/max(n,1))**.6; at+=n+int(g.uniform(.02,.09)*R)
        at+=int(g.uniform(.3,1.7)*pause*R)
    on=x[np.abs(x)>1e-3]; return x*rms/np.sqrt((on**2).mean())
def typing(g,a,s=62,rate=5):
    x=np.zeros(s*R);t=1.
    while t<s-1:
        i=int(t*R);n=int(.03*R);x[i:i+n]+=g.standard_normal(n)*a*np.exp(-np.arange(n)/120); t+=g.exponential(1/rate)+.05
    return x
def gate(x,th=.004):
    n=len(x)//672; y=x[:n*672].reshape(n,672).copy(); y[np.sqrt((y**2).mean(1))<th]=0; return y.ravel()
def agc(x):
    out=x.copy();g_=1
    for i in range(0,len(x)-672,672):
        r=np.sqrt((x[i:i+672]**2).mean())+1e-6; g_=min(20,g_*1.02) if r*g_<.05 else g_*.8; out[i:i+672]*=g_
    return out
def hum(a,s=62): t=np.arange(s*R)/R; return a*1.414*np.sin(2*np.pi*50*t)
S={ # name: (maker, should be silent?)
'muted':(lambda g:np.zeros(62*R),True),
'mains hum':(lambda g:hum(.02)+hiss(g,.002),True),
'hiss that swells slowly (a kettle, traffic)':(lambda g:hiss(g,1)*.004*(1+.8*np.sin(2*np.pi*np.arange(62*R)/R/9)),True),
'automatic gain on hiss':(lambda g:agc(hiss(g,.003)),True),
'soft typing':(lambda g:typing(g,.05)+hiss(g,.002),None),
'loud typing':(lambda g:typing(g,.3,rate=8)+hiss(g,.002),None),
'voice through a noise gate':(lambda g:gate(voice(g,.03)+hiss(g,.002)),False),
'voice, automatic gain':(lambda g:agc(voice(g,.01)+hiss(g,.002)),False),
'voice over mains hum':(lambda g:voice(g,.03)+hum(.02),False),
'very loud voice (meter full)':(lambda g:np.clip(voice(g,.35),-1,1),False),
'whisper .0025 in hiss .001':(lambda g:voice(g,.0025)+hiss(g,.001),False),
'one short sentence in a minute, then thought':(lambda g:np.where(np.arange(62*R)<4*R,voice(g,.03),0)+hiss(g,.002),False),
'speaks from second 15':(lambda g:np.where(np.arange(62*R)>15*R,voice(g,.03),0)+hiss(g,.002),False),
'talks fast over a fan, hardly a gap':(lambda g:voice(g,.03,.05)+hiss(g,.012),False),
}
for k,(f,want) in S.items():
    n=sum(bool(run(lev(f(np.random.default_rng(q))))) for q in range(12))
    print(f"{k:46} said silent {n}/12", '' if want is None else ('ok' if n==(12 if want else 0) else 'WRONG'))
g=np.random.default_rng(3)
print('microphone opened 25 s in, talking at once:',run(lev(voice(g,.03)+hiss(g,.002)),start=25000)[:3])
