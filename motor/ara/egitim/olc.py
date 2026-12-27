# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Eğitimde hiç görülmeyen videolarda PSNR; düz karıştırma ve kare tekrarıyla karşılaştırır: python olc.py AĞ.pt
import sys,glob,os,numpy as np,torch; from ag import *
from egit import VERI,split
torch.set_num_threads(2)
# python olc.py AĞ.pt [ARA]: ARA, iki asıl karenin kaç kare ayrı olduğudur; 60 FPS çekimlerde 2: 30, 4: 15, 8: 7,5 FPS videoya denktir
n=Ag(); n.load_state_dict(torch.load(sys.argv[1])); n.eval()
g=int(sys.argv[2]) if len(sys.argv)>2 else 2
R=[]
for p in sorted(glob.glob(VERI+'/kup/*.npz')):
    b=os.path.basename(p)[:-4]
    if not split(b): continue
    z=np.load(p); F=torch.from_numpy(z['f'][:6,:,:256].astype(np.float32)/255); fps=float(z['fps'])
    if g>2 and fps<47: continue
    ps=lambda a,G:(-10*torch.log10(((a-G)**2).mean((1,2,3))+1e-6))
    r=[]
    for i in ([0,4] if g==2 else [0]):
        for k in range(1,g):
            I0,G,I1=F[:,i:i+1],F[:,i+k:i+k+1],F[:,i+g:i+g+1]; t=torch.full((len(F),),k/g)
            with torch.no_grad(): _,V,m,_,_=n(I0,I1,t); P=synth(I0,I1,V,m,t)[0]
            r.append(torch.stack([ps(P,G),ps(I0+(I1-I0)*k/g,G),ps(I0 if 2*k<=g else I1,G)],1))
    r=torch.cat(r); worse=float((r[:,0]<r[:,2]-.3).float().mean())
    R.append((*r.mean(0).tolist(),fps,worse)); print('%-28s fps %.0f ağ %.2f karışım %.2f tekrar %.2f, tekrardan kötü %%%.0f'%(b,fps,*R[-1][:3],worse*100))
R=np.array(R); print('ORT ağ %.2f karışım %.2f tekrar %.2f tekrardan kötü %%%.0f'%(*R[:,:3].mean(0),R[:,4].mean()*100))
