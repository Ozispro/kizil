# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Rust ile torch aynı kareyi üretiyor mu
import sys,subprocess,numpy as np,torch,os; from ag import *; from yaz import yaz; from egit import VERI
EX=os.environ.get('CIFTLE','../../target/release/examples/ciftle')   # cargo build --release --example ciftle
n=Ag().eval()
if len(sys.argv)>1: n.load_state_dict(torch.load(sys.argv[1]))
else:
    torch.manual_seed(3)
    for i,o in enumerate(n.o): nn.init.normal_(o.weight,0,.02 if i<3 else .05)
yaz(n.state_dict(),'t.bin')
import glob
for p_ in sorted(glob.glob(VERI+'/kup/*.npz')):
    f=np.load(p_)['f'][0]
    if 3<np.abs(f[2].astype(float)-f[4]).mean()<14: break
a,b=f[2,:256,:480],f[4,:256,:480]; H,W=a.shape; c=np.full(W*H//2,128,np.uint8).tobytes()
r=subprocess.run([EX,str(W),str(H),'2','1','t.bin'],input=a.tobytes()+c+b.tobytes()+c,stdout=subprocess.PIPE)
o=np.frombuffer(r.stdout,np.uint8).reshape(3,-1)[1]; print('renk',o[W*H:].min(),o[W*H:].max()); o=o[:W*H].reshape(H,W)
with torch.no_grad():
    A,B=[torch.from_numpy(x.copy()).float()[None,None]/255 for x in (a,b)]; t=torch.tensor([.5])
    Vs,V,m,_,_=n(A,B,t); p=synth(A,B,V,m,t)[0][0,0].numpy()*255
print('hareket',float(V.abs().mean()),float(V.abs().max()),'fark ort %.3f p99 %.2f en çok %.1f'%(np.abs(p-o).mean(),np.percentile(np.abs(p-o),99),np.abs(p-o).max()),'| ham kare farkı %.2f'%np.abs(a.astype(float)-b).mean())
