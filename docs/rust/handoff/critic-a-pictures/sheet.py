# sheet.py out.png scale name[:x0,y0,x1,y1] ... : before | after, cropped to where they differ (padded) unless a box is given
import sys,os,numpy as np
from PIL import Image,ImageDraw
S=os.path.dirname(os.path.abspath(__file__));out,sc=sys.argv[1],float(sys.argv[2]);rows=[]
for n in sys.argv[3:]:
    n,_,box=n.partition(':')
    a,b=[Image.open(f'{S}/{s}/fixtures/ui/{n}.png').convert('RGB') for s in 'ab']
    if box=='all': c=(0,0)+a.size
    elif box: c=tuple(map(int,box.split(',')))
    else:
        d=np.abs(np.asarray(a).astype(int)-np.asarray(b)).max(2)>0
        r=np.where(d.any(1))[0];q=np.where(d.any(0))[0];c=(max(0,q[0]-30),max(0,r[0]-30),min(a.width,q[-1]+30),min(a.height,r[-1]+30))
    f=lambda i:i.crop(c).resize((max(1,int((c[2]-c[0])*sc)),max(1,int((c[3]-c[1])*sc))),Image.LANCZOS)
    rows.append((n,f(a),f(b)))
W=max(x.width for _,x,_ in rows)*2+30;H=sum(x.height+26 for _,x,_ in rows)
s=Image.new('RGB',(W,H),(200,120,120));d=ImageDraw.Draw(s);y=0
for n,a,b in rows:
    d.text((4,y+6),n,fill=0);y+=22;s.paste(a,(5,y));s.paste(b,(a.width+20,y));y+=a.height+4
s.save(out);print(s.size)
