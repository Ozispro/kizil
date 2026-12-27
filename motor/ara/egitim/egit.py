# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# python egit.py ÇIKTI.pt ADIM PARTİ ÖĞRENME_HIZI [BAŞLANGIÇ.pt]
import sys,glob,zlib,numpy as np,torch,time,random,os
from ag import *
torch.set_num_threads(4); torch.set_flush_denormal(True)
C=256
VERI=os.environ.get('VERI','veri')
DUZ=float(os.environ.get('DUZ','.004'))   # hareketin düzgünlüğü: azı ince ayrıntıyı, çoğu bükülmeyi önler
def split(n): return zlib.crc32(n.encode())%12==0   # denemeye ayrılan videolar, eğitimde görülmez
class Data:
    def __init__(s): s.d={}; s.scan()
    def scan(s):
        for p in glob.glob(VERI+'/kup/*.npz'):
            b=os.path.basename(p)[:-4]
            if b in s.d or split(b): continue
            try:
                q=p[:-4]+'.npy'; z=np.load(p); f=float(z['fps'])
                if not os.path.exists(q): np.save(q,z['f'])
                s.d[b]=(np.load(q,mmap_mode='r'),f)
            except Exception: pass
        s.k=list(s.d); s.w=[min(len(s.d[k][0]),40)*(1.5 if s.d[k][1]>=48 else .8) for k in s.k]
    def one(s,R):
        b=R.choices(s.k,s.w)[0]; f,fps=s.d[b]; f=f[R.randrange(len(f))]
        g=R.choices([2,3,4,6,8],[4,2,3,3,2] if fps>=48 else [5,3,1,0,0])[0]   # 8: 60 FPS çekimde 7,5 FPS video
        i=R.randrange(9-g); k=R.randrange(1,g)
        if g==4 and R.random()<.5: k=2
        T=[i,i+k,i+g]
        vx=vy=0
        if R.random()<.3: vx=R.randint(-14,14)*2//g; vy=R.randint(-6,6)*2//g
        H,W=f.shape[1:]; 
        # kırpma alanı her karede hız kadar kayar
        lo=[max(0,-v*g) for v in (vy,vx)]; hi=[n-C-max(0,v*g) for v,n in ((vy,H),(vx,W))]
        if hi[0]<lo[0]: vy=0; lo[0]=0; hi[0]=H-C
        y=R.randint(lo[0],hi[0]); x=R.randint(lo[1],hi[1])
        o=np.stack([f[q][y+vy*(q-i):y+vy*(q-i)+C,x+vx*(q-i):x+vx*(q-i)+C] for q in T]).astype(np.float32)
        if R.random()<.15:   # yerinde duran yazı, logo
            b2=R.choice(s.k); p=s.d[b2][0][0][0]; h,w=R.randint(12,70),R.randint(20,160); yy,xx=R.randint(0,C-h),R.randint(0,C-w); q=p[yy:yy+h,xx:xx+w].astype(np.float32)
            if R.random()<.5: o[:,yy:yy+h,xx:xx+w]=q
            else: m=(q>q.mean()+q.std()*.5)[None]; o[:,yy:yy+h,xx:xx+w]=np.where(m,R.choice([255.,235.,16.]),o[:,yy:yy+h,xx:xx+w])
        if R.random()<.5: o=o[:,::-1]
        if R.random()<.5: o=o[:,:,::-1]
        if R.random()<.3: o=o.transpose(0,2,1)
        t=k/g
        if R.random()<.5: o=o[::-1]; t=1-t
        o=(o/255-.5)*R.uniform(.6,1.1)+.5+R.uniform(-.1,.1)
        return torch.from_numpy(np.ascontiguousarray(o)),t
def yazilar():
    from PIL import ImageFont
    return [ImageFont.truetype(p,n) for p in glob.glob('/usr/share/fonts/**/*.ttf',recursive=True)[:6] for n in (9,13,19,28)]
def cizim(R,F):
    """Düz renkli şekiller (çizgi film, grafik, sınama videosu): dokusuz nesneler döner, kayar, büyür; bir kısmı ve yazılar durur"""
    from PIL import Image,ImageDraw
    S=2; g=R.uniform(2,24); k=R.uniform(.12,.88) if R.random()<.5 else .5   # g: iki kare arasında en hızlı noktanın yolu
    zemin=R.randint(0,255) if R.random()<.7 else None
    if zemin is None:
        a=np.array([[R.randint(0,255) for _ in range(3)] for _ in range(3)],np.uint8); taban=Image.fromarray(a).resize((C,C),Image.BICUBIC)
    else: taban=Image.new('L',(C,C),zemin)
    sek=[]
    for _ in range(R.randint(1,5)):
        r=R.uniform(10,120); tur=R.randrange(3); m=np.array([R.uniform(0,C),R.uniform(0,C)]); a0=R.uniform(0,6.3)
        if tur==0: p=np.array([[np.cos(q),np.sin(q)] for q in np.linspace(0,6.283,40)[:-1]])*[1,R.uniform(.5,1)]
        elif tur==1: e=R.uniform(.04,.4); b=R.choice([0.,-1.]); p=np.array([[b,-e],[1,-e],[1,e],[b,e]]); r*=1.5
        else: n=R.randint(3,7); p=np.array([[np.cos(q),np.sin(q)] for q in sorted(R.uniform(0,6.283) for _ in range(n))])
        h=R.random(); v=np.zeros(2); w=0.; z=0.
        if h>.25:
            if R.random()<.6: q=R.uniform(0,6.283); v=np.array([np.cos(q),np.sin(q)])*R.uniform(.2,1)*g
            if R.random()<.6: w=R.uniform(-1,1)*g/r
            if R.random()<.15: z=R.uniform(-.1,.1)
        sek.append((p*r,m,a0,v,w,z,R.randint(0,255)))
    yaz=[(R.uniform(0,C*.8),R.uniform(0,C-20),''.join(R.choice('abcdefghijklmnoprstuvyzABCDEFGHKLMNPRST0123456789  ') for _ in range(R.randint(3,16))),R.choice(F),R.choice([0,16,235,255])) for _ in range(R.randint(0,3))]
    O=[]
    for u in (-k,0.,1-k):
        im=taban.resize((C*S,C*S)); d=ImageDraw.Draw(im)
        for p,m,a0,v,w,z,renk in sek:
            a=a0+w*u; c,s=np.cos(a),np.sin(a); q=(p*(1+z*u))@np.array([[c,s],[-s,c]])+m+v*u; d.polygon([(float(x)*S,float(y)*S) for x,y in q],fill=renk)
        im=im.resize((C,C),Image.BOX); d=ImageDraw.Draw(im)
        for x,y,t,f,renk in yaz: d.text((x,y),t,font=f,fill=renk)
        O.append(np.asarray(im,np.float32))
    o=np.stack(O)
    if R.random()<.5: o=(o+np.random.normal(0,R.uniform(.3,2),o.shape)).clip(0,255).astype(np.float32)
    return torch.from_numpy(np.ascontiguousarray(o/255)),k
CIZIM=float(os.environ.get('CIZIM','.2'))   # örneklerin ne kadarı çizim
class DS(torch.utils.data.IterableDataset):
    def __iter__(s):
        R=random.Random(time.time_ns()^os.getpid()); d=Data(); n=0; F=yazilar()
        while 1:
            n+=1
            if n%3000==0: d.scan()
            yield cizim(R,F) if R.random()<CIZIM else d.one(R)
if __name__=='__main__':
    OUT=sys.argv[1]; STEPS=int(sys.argv[2]); BS=int(sys.argv[3]); LR=float(sys.argv[4]); INIT=sys.argv[5] if len(sys.argv)>5 else ''
    torch.manual_seed(0)
    net=ac(torch.load(INIT)) if INIT else Ag()
    print('parametre',sum(p.numel() for p in net.parameters()))
    opt=torch.optim.AdamW(net.parameters(),LR,weight_decay=1e-4,betas=(.9,.99)); sch=torch.optim.lr_scheduler.OneCycleLR(opt,LR,STEPS,pct_start=.04 if not INIT else .1,div_factor=5,final_div_factor=100)
    ema={k:v.clone() for k,v in net.state_dict().items()}
    dl=iter(torch.utils.data.DataLoader(DS(),BS,num_workers=1,prefetch_factor=6))
    ch=lambda x:torch.sqrt(x*x+1e-6)
    def grad(x): return x[:,:,1:,:-1]-x[:,:,:-1,:-1],x[:,:,:-1,1:]-x[:,:,:-1,:-1]
    def rec(p,g,w=None):
        l=ch(p-g).mean(); return l+sum(ch(a-b).mean() for a,b in zip(grad(p),grad(g)))
    t0=time.time(); S=[0,0,0]; net=net.to(memory_format=torch.channels_last)
    for it in range(1,STEPS+1):
        o,t=next(dl); t=t.float(); I0,G,I1=o[:,0:1],o[:,1:2],o[:,2:3]
        Vs,V,mask,A,B=net(I0,I1,t); out,a,b,U=synth(I0,I1,V,mask,t); PG=pyr(G); n=len(t); T=t.view(n,1,1)
        l=rec(out,G); L=l+.1*(ch(a-G).mean()+ch(b-G).mean())
        for i,v in enumerate(Vs):
            u=F.interpolate(v,scale_factor=4,mode='bilinear',align_corners=False)
            L=L+[.25,.2,.15][i]*(ch((warp(A[i],u,-T)*(1-t.view(n,1,1,1))+warp(B[i],u,1-T)*t.view(n,1,1,1))-PG[i]).mean()+.3*ch(warp(A[i],u,-T)-warp(B[i],u,1-T)).mean())
        # hareket, resmin düz olduğu yerde düzgün
        gx=(V[:,:,:,1:]-V[:,:,:,:-1]).abs().sum(1); gy=(V[:,:,1:]-V[:,:,:-1]).abs().sum(1); q=PG[2][:,0]
        L=L+DUZ*((gx*torch.exp(-20*(q[:,:,1:]-q[:,:,:-1]).abs())).mean()+(gy*torch.exp(-20*(q[:,1:]-q[:,:-1]).abs())).mean())
        opt.zero_grad(); L.backward(); gn=torch.nn.utils.clip_grad_norm_(net.parameters(),1.); opt.step(); sch.step()
        dd=min(.999,it/(it+100))
        for k,v in net.state_dict().items(): ema[k].lerp_(v,1-dd)
        with torch.no_grad(): S[0]+=float(ch(out-G).mean()); S[1]+=float(ch(I0*(1-t.view(n,1,1,1))+I1*t.view(n,1,1,1)-G).mean()); S[2]+=1
        if it%100==0:
            print(it,'ağ %.5f karışım %.5f oran %.3f'%(S[0]/S[2],S[1]/S[2],S[0]/S[1]),'%.1f it/s'%(it/(time.time()-t0)),flush=True); S=[0,0,0]
        if it%1000==0 or it==STEPS: torch.save(ema,OUT)
