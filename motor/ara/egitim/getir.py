# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Eğitim verisi: YouTube UGC Dataset'ten (CC BY 4.0) videoları indirir, 480x272 gri 9 karelik parçalar keser: VERI/kup/*.npz
# python getir.py [VERI]   (ffmpeg gerekir; yaklaşık 60 GB iner, video başına silinir, geriye 6 GB kalır)
import json,os,random,subprocess,sys,urllib.parse,urllib.request,numpy as np
from concurrent.futures import ThreadPoolExecutor
VERI=sys.argv[1] if len(sys.argv)>1 else 'veri'; os.makedirs(VERI+'/kup',exist_ok=True)
KOVA='https://storage.googleapis.com/ugc-dataset/'; W,H=480,272
TUR={'Sports':0,'Gaming':0,'Animation':1,'HowTo':1,'Vlog':1,'MusicVideo':1,'VR':2,'Lecture':2,'TelevisionClip':2,'NewsClip':2,'VerticalVideo':2}
tur=lambda n:n.split('/')[1].split('_')[0]
def liste():
    o,p=[],''
    while p is not None:
        d=json.load(urllib.request.urlopen('https://storage.googleapis.com/storage/v1/b/ugc-dataset/o?fields=nextPageToken,items(name,size)&pageToken='+urllib.parse.quote(p)))
        o+=[(i['name'],int(i['size'])) for i in d.get('items',[])]; p=d.get('nextPageToken')
    return o
def hiz(yol,girdi=None):
    """Saniyedeki kare: h264 kopyaların hepsi 30 karedir, gerçek hız özgün dosyanın başından okunur"""
    try: x,y=subprocess.run(['ffprobe','-v','fatal','-select_streams','v:0','-show_entries','stream=r_frame_rate','-of','csv=p=0',yol],input=girdi,stdout=subprocess.PIPE).stdout.decode().split()[0].strip(',').split('/')[:2]; return int(x)/max(int(y),1)
    except Exception: return 0
def basi(n): return hiz('-',subprocess.run(['curl','-sS','-r','0-700000',KOVA+n],stdout=subprocess.PIPE).stdout)
def kes(n,hizli):
    ad=n.split('/')[-1].rsplit('.',1)[0].split('_crf')[0]+('_60' if hizli else ''); out=f'{VERI}/kup/{ad}.npz'; t=f'{VERI}/{ad}.tmp'
    if os.path.exists(out): return
    try:
        subprocess.run(['curl','-sS','--retry','3','-r','0-650000000','-o',t,KOVA+n]); fps=hiz(t)
        ham=subprocess.run(['ffmpeg','-v','fatal','-threads','1','-i',t,'-t','20','-vf',f'scale={W}:{H}:force_original_aspect_ratio=increase:flags=area,crop={W}:{H}','-pix_fmt','gray','-f','rawvideo','-'],stdout=subprocess.PIPE).stdout
        f=np.frombuffer(ham,np.uint8).reshape(-1,H,W); d=np.array([np.abs(f[i+1,::4,::4].astype(np.int16)-f[i,::4,::4]).mean() for i in range(len(f)-1)])
        # Duran, sahnesi değişen ve kare yineleyen yerler alınmaz
        c=[i for i in range(0,len(f)-9,3 if hizli else 5) if d[i:i+8].mean()>.6 and d[i:i+8].max()<25 and d[i:i+8].min()>.12*d[i:i+8].mean()]
        random.Random(ad).shuffle(c); c=c[:60 if hizli else 12]
        if c: np.savez(out,f=np.stack([f[i:i+9] for i in c]),fps=fps)
        print(ad,round(fps,1),len(c),flush=True)
    except Exception as e: print(ad,'HATA',e,flush=True)
    finally:
        if os.path.exists(t): os.remove(t)
if __name__=='__main__':
    L=liste(); ozgun=[n for n,s in L if n.startswith('original_videos/') and n.endswith('.mkv') and '2160P' not in n and TUR.get(tur(n),9)<3]
    with ThreadPoolExecutor(16) as x: h=dict(zip(ozgun,x.map(basi,ozgun)))
    cok=[n for n in ozgun if 47<h[n]<121]; az=[n for n,s in L if n.startswith('original_videos_h264/') and 0<s<330e6 and not any(k in n for k in ('HDR','2160P','360P'))]
    random.Random(1).shuffle(az); az.sort(key=lambda n:TUR.get(tur(n),3)); az=az[:63]
    with ThreadPoolExecutor(3) as x: list(x.map(lambda a:kes(*a),[(n,True) for n in cok]+[(n,False) for n in az]))
