# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Eğitilen ağı ürünün okuduğu biçime çevirir: python yaz.py AĞ.pt ../ag.bin
import sys,struct,numpy as np,torch
from ag import *
def yaz(sd,out,lv=LV):
    o=[struct.pack('<H',len(lv))]
    def conv(k):
        w,b=sd[k+'.weight'].numpy(),sd[k+'.bias'].numpy(); t=-(-w.shape[0]//8)*8
        if t!=w.shape[0]: w=np.concatenate([w,np.zeros((t-len(w),)+w.shape[1:],w.dtype)]); b=np.concatenate([b,np.zeros(t-len(b),b.dtype)])
        o.append(struct.pack('<HHH',w.shape[2],w.shape[1],w.shape[0])); o.append(w.astype('<f2').tobytes()); o.append(b.astype('<f2').tobytes())
    for i,(r,c) in enumerate(lv):
        n=sum(1 for k in sd if k.startswith(f'b.{i}.') and k.endswith('weight')); o.append(struct.pack('<HH',r,n)); o.append(sd['beta'][i].numpy().astype('<f2').tobytes()); conv(f'a.{i}')
        for k in range(n): conv(f'b.{i}.{k}')
        conv(f'o.{i}')
    open(out,'wb').write(b''.join(o))
if __name__=='__main__':
    n=Ag(); 
    if sys.argv[1]!='-': n.load_state_dict(torch.load(sys.argv[1]))
    yaz(n.state_dict(),sys.argv[2])
