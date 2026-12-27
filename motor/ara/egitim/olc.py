# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Eğitimde hiç görülmeyen videolarda PSNR; düz karıştırma ve kare tekrarıyla karşılaştırır: python olc.py AĞ.pt
import sys,glob,os,numpy as np,torch; from ag import *
from egit import VERI,split
torch.set_num_threads(2)
n=Ag(); n.load_state_dict(torch.load(sys.argv[1])); n.eval()
R=[]
for p in sorted(glob.glob(VERI+'/kup/*.npz')):
    b=os.path.basename(p)[:-4]
    if not split(b): continue
    z=np.load(p); f=z['f'][:6,:,:256]; g=2 
    o=torch.from_numpy(np.concatenate([f[:,[0,1,2]],f[:,[4,5,6]]]).astype(np.float32)/255); I0,G,I1=o[:,0:1],o[:,1:2],o[:,2:3]
    with torch.no_grad():
        t=torch.full((len(o),),.5); Vs,V,m,_,_=n(I0,I1,t); P=synth(I0,I1,V,m,t)[0]
    ps=lambda a:float((-10*torch.log10(((a-G)**2).mean((1,2,3))+1e-6)).mean())
    R.append((ps(P),ps((I0+I1)/2),ps(I0),float(z['fps']))); print('%-28s fps %.0f ağ %.2f karışım %.2f tekrar %.2f'%(b,R[-1][3],*R[-1][:3]))
R=np.array(R); print('ORT ağ %.2f karışım %.2f tekrar %.2f'%tuple(R[:,:3].mean(0)),'| 60fps:',R[R[:,3]>47,:3].mean(0).round(2))
