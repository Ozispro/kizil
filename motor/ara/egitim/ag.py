# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Ağın kendisi (torch). Ürünün kullandığı eşi: ../src/lib.rs ve ../../assets/akis.js; biri değişince üçü birlikte değişir
import ctypes,os,torch,torch.nn as nn,torch.nn.functional as F
# (yarıçap, genişlik) kabadan inceye
LV=[(4,64),(2,48),(2,32),(1,16)]
def pyr(x):
    o=[x]
    for _ in range(3): o.append(torch.floor(F.avg_pool2d(o[-1],2)*255+.5)/255)  # ürün 8 bitle çalışır
    return o[::-1]            # /8,/4,/2,/1
def soft(l,r):
    p=torch.softmax(l,1); d=torch.arange(-r,r+1.)
    B,_,h,w=p.shape; p=p.view(B,2*r+1,2*r+1,h,w); return torch.stack([(p.sum(1)*d.view(1,-1,1,1)).sum(1),(p.sum(2)*d.view(1,-1,1,1)).sum(1)],1)
def warp(x,V,k):
    """x: B,1,h,w ; V: B,2,h,w ; x + k*V yerinden okur"""
    B,_,h,w=x.shape
    gy,gx=torch.meshgrid(torch.arange(h),torch.arange(w),indexing='ij')
    px=gx+k*V[:,0]; py=gy+k*V[:,1]
    g=torch.stack([(px*2+1)/w-1,(py*2+1)/h-1],-1)
    return F.grid_sample(x,g,mode='bilinear',padding_mode='border',align_corners=False)
class Ag(nn.Module):
    def __init__(s,lv=LV):
        super().__init__(); s.lv=lv; s.beta=nn.Parameter(torch.tensor([6.,6.,6.,3.])); s.a=nn.ModuleList(); s.b=nn.ModuleList(); s.o=nn.ModuleList(); p=0
        for i,(r,c) in enumerate(lv):
            n=(2*r+1)**2+1+3+p+(16 if i==3 else 0)
            s.a.append(nn.Conv2d(n,c,1)); s.b.append(nn.ModuleList([nn.Conv2d(c,c,3,padding=1) for _ in range(3)]))
            s.o.append(nn.Conv2d(c,2 if i<3 else 8+16,1)); p=c
        for o in s.o: nn.init.zeros_(o.weight); nn.init.zeros_(o.bias)
    def forward(s,I0,I1,t):
        A,B=pyr(I0),pyr(I1); n=I0.shape[0]; h=None; Vs=[]
        V=torch.zeros(n,2,A[0].shape[2]//4,A[0].shape[3]//4)
        for i,(r,c) in enumerate(s.lv):
            if i: V=F.interpolate(V,scale_factor=2)*2; h=F.interpolate(h,scale_factor=2)
            rel,m,base,df=cost(A[i][:,0],B[i][:,0],V.detach(),t,r)
            V=base+soft(rel*-s.beta[i],r)
            x=[rel,m,V-base,t.view(n,1,1,1).expand(n,1,*V.shape[2:])]
            if i: x.append(h)
            if i==3: x.append(df)
            h=F.relu(s.a[i](torch.cat(x,1)))
            for k,f in enumerate(s.b[i]): h=F.relu(f(h)+ (h if k==1 else 0))
            o=s.o[i](h)
            if i<3: V=V+o; Vs.append(V)
            else:
                V=F.interpolate(V,scale_factor=2)+F.pixel_shuffle(o[:,:8],2)      # yarı çözünürlükte, tam nokta cinsinden
                mask=F.pixel_shuffle(o[:,8:],4)
        return Vs,V,mask,A,B
def synth(I0,I1,V,mask,t):
    n=len(t); U=F.interpolate(V,scale_factor=2,mode='bilinear',align_corners=False); T=t.view(n,1,1)
    a,b=warp(I0,U,-T),warp(I1,U,1-T)
    m=torch.sigmoid(mask+torch.log(t/(1-t)).view(n,1,1,1))
    return a*(1-m)+b*m,a,b,U
_L=ctypes.CDLL(os.path.join(os.path.dirname(os.path.abspath(__file__)),'maliyet.so'))
@torch.no_grad()
def cost(a,b,V,t,r):
    """V: B,2(x,y),gh,gw düzeyin noktası cinsinden. Göreli maliyet, ortalama, taban, taban farkı (16)"""
    n,h,w=a.shape; gh,gw=h//4,w//4; K=(2*r+1)**2; a,b,V=[x.contiguous() for x in (a,b,V)]; t=t.contiguous()
    o=[torch.empty(n,k,gh,gw) for k in (K,1,2,16)]
    P=lambda x:ctypes.c_void_p(x.data_ptr())
    _L.cost(P(a),P(b),P(V),P(t),n,h,w,r,*[P(x) for x in o]); return tuple(o)
