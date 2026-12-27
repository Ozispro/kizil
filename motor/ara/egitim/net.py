# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Görüntüyü iki kat büyüten ağ: düz büyütmenin üstüne eklenecek farkı söyler. Eşleri: ../src/net.rs ve ../../assets/akis.js
# python net.py egit ÇIKTI.pt ADIM | olc AĞ.pt | yaz AĞ.pt ../net.bin
import glob,os,random,struct,sys,time,zlib,numpy as np,torch,torch.nn as nn,torch.nn.functional as F
VERI=os.environ.get('VERI','veri'); KESKIN=float(os.environ.get('KESKIN','.5'))   # hedefin ne kadar keskinleştirileceği
class Net(nn.Module):
    """5x5, 3x3 ve 1x1 evrişim. Kenarlar yalnızca girişte uzatılır"""
    def __init__(s,c=8):
        super().__init__(); s.a=nn.Conv2d(1,c,5); s.b=nn.Conv2d(c,c,3); s.o=nn.Conv2d(c,4,1); nn.init.zeros_(s.o.weight); nn.init.zeros_(s.o.bias)
    def forward(s,x): return F.pixel_shuffle(s.o(F.relu(s.b(F.relu(s.a(F.pad(x-.5,(3,3,3,3),mode='replicate')))))),2)
def duz(x): return F.interpolate(x,scale_factor=2,mode='bilinear',align_corners=False)
def ac(p): d=torch.load(p); n=Net(len(d['a.weight'])); n.load_state_dict(d); return n
def keskin(y,s=KESKIN):
    k=torch.exp(-torch.arange(-4,5.)**2/(2*1.4**2)); k=k/k.sum(); b=F.conv2d(F.conv2d(F.pad(y,(4,4,4,4),mode='replicate'),k.view(1,1,1,-1)),k.view(1,1,-1,1)); return (y+s*(y-b)).clamp(0,1)
ayri=lambda p:zlib.crc32(os.path.basename(p).encode())%10==0   # eğitimde görülmeyen videolar
def veri(sinav): return [(z['x'],z['y'],int(z['crf'])) for z in map(np.load,sorted(p for p in glob.glob(VERI+'/net/*.npz') if ayri(p)==sinav))]
def egit(cik,adim,c=8,P=96,B=16):
    D=veri(False); print(len(D),'video'); torch.manual_seed(0); R=random.Random(0); net=Net(c); print('parametre',sum(p.numel() for p in net.parameters()))
    opt=torch.optim.AdamW(net.parameters(),4e-3,weight_decay=1e-5); sch=torch.optim.lr_scheduler.OneCycleLR(opt,4e-3,adim,pct_start=.05,final_div_factor=300); ema=None; S=[0,0]; t0=time.time()
    ch=lambda x:torch.sqrt(x*x+1e-6).mean(); g=lambda x:(x[...,1:]-x[...,:-1],x[...,1:,:]-x[...,:-1,:])
    for it in range(1,adim+1):
        X,Y=[],[]
        while len(X)<B:
            x,y,_=R.choice(D); i=R.randrange(len(x)); best=None
            for _ in range(3):   # düz yerler az öğretir: üç adaydan en ayrıntılısı
                v,u=R.randrange(x.shape[1]-P),R.randrange(x.shape[2]-P); q=y[i,2*v:2*v+2*P:3,2*u:2*u+2*P:3].astype(np.int16); s=np.abs(np.diff(q)).mean()
                if best is None or s>best[0]: best=(s,v,u)
            _,v,u=best; a,b=x[i,v:v+P,u:u+P],y[i,2*v:2*v+2*P,2*u:2*u+2*P]
            if R.random()<.5: a,b=a[::-1],b[::-1]
            if R.random()<.5: a,b=a[:,::-1],b[:,::-1]
            if R.random()<.5: a,b=a.T,b.T
            X.append(a.copy()); Y.append(b.copy())
        x,y=[torch.from_numpy(np.stack(k)).float()[:,None]/255 for k in (X,Y)]; y=keskin(y); d=duz(x); p=d+net(x)
        L=ch(p-y)+.5*sum(ch(a-b) for a,b in zip(g(p),g(y))); opt.zero_grad(); L.backward(); nn.utils.clip_grad_norm_(net.parameters(),1.); opt.step(); sch.step()
        w=net.state_dict(); ema=ema or {k:v.clone() for k,v in w.items()}
        for k,v in w.items(): ema[k].lerp_(v,.005)
        S[0]+=float((p-y).abs().mean()); S[1]+=float((d-y).abs().mean())
        if it%500==0: print(it,'oran %.4f'%(S[0]/S[1]),'%.0f/s'%(it/(time.time()-t0)),flush=True); S=[0,0]; torch.save(ema,cik)
    torch.save(ema,cik)
def olc(p):
    n=ac(p); r=[]
    for x,y,crf in veri(True):
        x,y=[torch.from_numpy(k[:2]).float()[:,None]/255 for k in (x,y)]
        with torch.no_grad(): d=duz(x); o=(d+n(x)).clamp(0,1); c=F.interpolate(x,scale_factor=2,mode='bicubic',align_corners=False).clamp(0,1)
        ps=lambda a:float((-10*torch.log10(((a-y)**2).mean((1,2,3))+1e-7)).mean()); e=lambda a:float((a[...,1:]-a[...,:-1]).abs().mean()); r.append((crf,ps(o),ps(d),ps(c),e(o)/e(y),e(d)/e(y)))
    r=np.array(r); print(len(r),'video; ağ %.2f düz %.2f bikübik %.2f | ayrıntı (aslı 1): ağ %.2f düz %.2f'%tuple(r[:,1:].mean(0)),'| ağın kazancı en az %.2f en çok %.2f'%((r[:,1]-r[:,2]).min(),(r[:,1]-r[:,2]).max()))
def yaz(p,cik):
    d=torch.load(p); o=[struct.pack('<H',3)]
    for k in 'abo':
        w,b=d[k+'.weight'].numpy(),d[k+'.bias'].numpy(); t=-(-len(w)//8)*8; w=np.concatenate([w,np.zeros((t-len(w),)+w.shape[1:],w.dtype)]); b=np.concatenate([b,np.zeros(t-len(b),b.dtype)])
        o+=[struct.pack('<HHH',w.shape[2],w.shape[1],t),w.astype('<f2').tobytes(),b.astype('<f2').tobytes()]
    open(cik,'wb').write(b''.join(o))
if __name__=='__main__':
    a=sys.argv; torch.set_num_threads(int(os.environ.get('IS',4)))
    egit(a[2],*map(int,a[3:5])) if a[1]=='egit' else olc(a[2]) if a[1]=='olc' else yaz(a[2],a[3])
