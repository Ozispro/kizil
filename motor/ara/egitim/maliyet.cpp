// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// Denenen hareketlerin maliyeti: ../src/lib.rs `costs` ile aynı iş. g++ -O3 -march=native -fopenmp -shared -fPIC maliyet.cpp -o maliyet.so
#include <cmath>
#include <cstring>
#include <algorithm>
// a,b: n×h×w ; V: n×2×gh×gw ; çıkış: rel n×K×gh×gw, m n×1, base n×2, df n×16
extern "C" void cost(const float*a,const float*b,const float*V,const float*t,int n,int h,int w,int r,float*rel,float*m,float*base,float*df){
  int gh=h/4,gw=w/4,S=2*r+1,K=S*S,N=gh*gw;
  #pragma omp parallel for collapse(2) schedule(static)
  for(int i=0;i<n;i++)for(int gy=0;gy<gh;gy++){
    const float*A=a+(size_t)i*h*w,*B=b+(size_t)i*h*w; float T=t[i];
    for(int gx=0;gx<gw;gx++){
      size_t c=gy*gw+gx; int bx=(int)std::floor(V[(size_t)i*2*N+c]+.5f),by=(int)std::floor(V[(size_t)i*2*N+N+c]+.5f);
      base[(size_t)i*2*N+c]=bx; base[(size_t)i*2*N+N+c]=by; float cc[128],s=0;
      for(int k=0;k<K;k++){
        int dy=by+k/S-r,dx=bx+k%S-r,ay=(int)std::floor(dy*T+.5f),ax=(int)std::floor(dx*T+.5f),ey=dy-ay,ex=dx-ax; float e[16];
        int x0=gx*4-ax,x1=gx*4+ex; bool in=x0>=0&&x0+3<w&&x1>=0&&x1+3<w;
        for(int y=0;y<4;y++){
          const float*p=A+(size_t)std::clamp(gy*4+y-ay,0,h-1)*w,*q=B+(size_t)std::clamp(gy*4+y+ey,0,h-1)*w;
          if(in) for(int x=0;x<4;x++)e[y*4+x]=p[x0+x]-q[x1+x];
          else for(int x=0;x<4;x++)e[y*4+x]=p[std::clamp(x0+x,0,w-1)]-q[std::clamp(x1+x,0,w-1)];
        }
        float z=0;for(int j=0;j<16;j++)z+=std::fabs(e[j]); cc[k]=z/16; s+=z/16;
        if(k==K/2)for(int j=0;j<16;j++)df[((size_t)i*16+j)*N+c]=e[j]*4;
      }
      s/=K; m[(size_t)i*N+c]=s*8; for(int k=0;k<K;k++)rel[((size_t)i*K+k)*N+c]=cc[k]/(s+.02f);
    }}
}
