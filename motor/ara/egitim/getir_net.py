# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Görüntü yükseltme ağının verisi: aynı karenin 1920x1080 hali ve yarı boya küçültülüp H.264 ile sıkıştırılmış hali
# python getir_net.py [VERI]
import os,random,subprocess,sys,zlib,numpy as np
from concurrent.futures import ThreadPoolExecutor
from getir import liste,KOVA,TUR,tur
VERI=sys.argv[1] if len(sys.argv)>1 else 'veri'; os.makedirs(VERI+'/net',exist_ok=True); W,H=1920,1080
def oku(a,girdi,w,h):
    d=subprocess.run(['ffmpeg','-v','fatal',*a,'-f','rawvideo','-pix_fmt','gray','-'],input=girdi,stdout=subprocess.PIPE).stdout; return np.frombuffer(d,np.uint8)[:len(d)//(w*h)*w*h].reshape(-1,h,w)
def kes(n):
    ad=n.split('/')[-1][:-4]; out=f'{VERI}/net/{ad}.npz'; t=f'{VERI}/{ad}.tmp'
    if os.path.exists(out): return
    try:
        R=random.Random(ad); subprocess.run(['curl','-sS','--retry','3','-r','0-'+('160000000' if '2160P' in n else '60000000'),'-o',t,KOVA+n])
        y=oku(['-threads','2','-i',t,'-frames:v','24','-vf',f'scale={W}:{H}:force_original_aspect_ratio=increase:flags=lanczos,crop={W}:{H},format=gray'],None,W,H)
        if len(y)<6: return print(ad,'kısa',len(y))
        k=R.choice(['area','bicubic','lanczos']); crf=R.choice([17,20,23,26,29])
        s=subprocess.run(['ffmpeg','-v','fatal','-f','rawvideo','-pix_fmt','gray','-s',f'{W}x{H}','-i','-','-vf',f'scale={W//2}:{H//2}:flags={k}','-pix_fmt','yuv420p','-c:v','libx264','-preset','fast','-threads','2','-crf',str(crf),'-f','matroska','-'],input=y.tobytes(),stdout=subprocess.PIPE).stdout
        x=oku(['-i','-'],s,W//2,H//2); n=min(len(x),len(y)); i=range(1,n,5); np.savez(out,x=x[i],y=y[i],crf=crf); print(ad,k,crf,len(i),flush=True)
    except Exception as e: print(ad,'HATA',e,flush=True)
    finally:
        if os.path.exists(t): os.remove(t)
if __name__=='__main__':
    L=[n for n,s in liste() if n.startswith('original_videos/') and n.endswith('.mkv') and ('1080P' in n or '2160P' in n) and 'HDR' not in n]
    random.Random(2).shuffle(L); L.sort(key=lambda n:TUR.get(tur(n),1)//2); L=L[:140]
    with ThreadPoolExecutor(4) as x: list(x.map(kes,L))
