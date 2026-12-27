/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
// Sistem motorundaki videolara ara kare, kalite yükseltme ve istatistik panosu: motor/ara'daki ağların aynısı, ekran kartında
// (WebGL 2) çalışır. Yalnızca ayar açıkken ve bir video oynarken yüklenir (web.js 'akis' iletisi yollar). Ara kare üretilirken
// görüntü bir kare geç gösterilir. Ayarlar: [kare hızı, kalite yükseltme, istatistikler]
((NET, SHARP, [goal = 0, sharp = 0, stats = 0], chatty) => {
  const KEY = Symbol.for('kizil.akis');
  if (window[KEY]?.on) return window[KEY]([goal, sharp, stats]);
  const WORK = 480 * 272 * 1.25, CUT = 26 / 255;
  // ---- ağın dosyası (src/lib.rs `Read`) ----
  const open = (t) => new DataView(Uint8Array.from(atob(t), (c) => c.charCodeAt(0)).buffer); let D = open(NET), at = 0;
  const u16 = () => { at += 2; return D.getUint16(at - 2, true); }, half = (v) => { const e = v >> 10 & 31, m = v & 1023; return (v >> 15 ? -1 : 1) * (e ? 2 ** (e - 15) * (1 + m / 1024) : m * 2 ** -24); };
  const conv = () => { const d = D, side = u16(), from = u16(), to = u16(), w = at, b = at + side * side * from * to * 2; at = b + to * 2; return { side, from, to, w: (o, i, k) => d.getUint16(w + ((o * from + i) * side * side + k) * 2, true), b: (o) => d.getUint16(b + o * 2, true) }; };
  const levels = Array.from({ length: u16() }, () => { const r = u16(), n = u16(), sharp = half(u16()); return { r, sharp, first: conv(), mid: Array.from({ length: n }, conv), last: conv() }; });
  D = open(SHARP); at = 0; const lens = Array.from({ length: u16() }, conv).map((c) => { return { ...c, w: (o, i, k) => half(c.w(o, i, k)), b: (o) => half(c.b(o)) }; });

  // ---- ekran kartı ----
  const HEAD = '#version 300 es\nprecision highp float;precision highp int;precision highp sampler2D;\n';
  const VERT = HEAD + 'void main(){gl_Position=vec4(vec2((gl_VertexID<<1)&2,gl_VertexID&2)*2.-1.,0,1);}';
  class Card {
    constructor() {
      this.canvas = document.createElement('canvas');
      const g = this.g = this.canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'high-performance', desynchronized: false });
      if (!g || !g.getExtension('EXT_color_buffer_float') && !g.getExtension('EXT_color_buffer_half_float')) throw new Error('WebGL 2 yok');
      g.bindVertexArray(g.createVertexArray()); g.disable(g.DITHER);
      this.vert = this.shader(g.VERTEX_SHADER, VERT); this.fb = g.createFramebuffer(); this.pair = g.createFramebuffer(); this.size = ''; this.list = [];
      this.up = [0, 1].map(() => this.tex(g.LINEAR)); this.ids = [0, 0];
      this.shrink = this.prog(`uniform sampler2D a;uniform ivec2 s;uniform int n;out vec4 o;void main(){ivec2 p=min(ivec2(gl_FragCoord.xy),s-1)*n;vec3 c=vec3(0);for(int y=0;y<n;y++)for(int x=0;x<n;x++)c+=texelFetch(a,p+ivec2(x,y),0).rgb;o=vec4((dot(c/float(n*n),vec3(.2126,.7152,.0722))*219.+16.)/255.);}`);
      this.halve = this.prog(`uniform sampler2D a;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy)*2;o=vec4((texelFetch(a,p,0).r+texelFetch(a,p+ivec2(1,0),0).r+texelFetch(a,p+ivec2(0,1),0).r+texelFetch(a,p+1,0).r)*.25);}`);
      // `oku`: kübik okuma (kaydir.rs `CUBIC`), dokuz okumada on altı komşu; ikili okuma ara kareyi bulandırır
      this.show = this.prog(`uniform sampler2D a,b,v,m;uniform vec2 out_,full,grid;uniform float t,n,up;uniform int mode;out vec4 o;vec3 oku(sampler2D s,vec2 p){vec2 z=full,x=clamp(p,vec2(0),vec2(1))*z,i=floor(x-.5)+.5,f=x-i,g=1.-f;if(any(lessThan(i,vec2(1)))||any(greaterThan(i,z-2.)))return texture(s,p).rgb;vec2 u=1.+f,v=1.+g,a=((-.75*u+3.75)*u-6.)*u+3.,d=((-.75*v+3.75)*v-6.)*v+3.,c=((1.25*g-2.25)*g)*g+1.,b=1.-a-c-d,k=b+c,q=c/k;vec2 l=(i-1.)/z,m=(i+q)/z,r=(i+2.)/z;return clamp((texture(s,vec2(l.x,l.y)).rgb*a.x+texture(s,vec2(m.x,l.y)).rgb*k.x+texture(s,vec2(r.x,l.y)).rgb*d.x)*a.y+(texture(s,vec2(l.x,m.y)).rgb*a.x+texture(s,m).rgb*k.x+texture(s,vec2(r.x,m.y)).rgb*d.x)*k.y+(texture(s,vec2(l.x,r.y)).rgb*a.x+texture(s,vec2(m.x,r.y)).rgb*k.x+texture(s,r).rgb*d.x)*d.y,0.,1.);}void main(){vec2 p=gl_FragCoord.xy/out_;if(up>0.)p.y=1.-p.y;if(mode==0){o=vec4(texture(b,p).rgb,1);return;}vec2 g=p*full/(n*grid),d=texture(v,g).xy*n/full;o=vec4(mix(oku(a,p-t*d),oku(b,p+(1.-t)*d),texture(m,g).r),1);}`);
    }
    /** Ara kare ağı */
    flows() {
      if (this.net) return; this.net = levels.map((l, i) => this.level(l, i));
      const n = levels.length - 1; this.size = '';
      // Hareket iki, pay dört kat ince (son katmanın çıktısı yan yana döşenmiştir)
      this.fine = this.prog(`uniform sampler2D a,v;uniform int w;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy),c=p/2;int k=(p.y&1)*2+(p.x&1);o=vec4(texelFetch(v,c,0).xy+vec2(texelFetch(a,c,0)[k],texelFetch(a,c+ivec2(w,0),0)[k]),0,1);}`);
      // Tek başına kalan yanlış hareketler görüntüyü büker: 3x3 ortanca, sonra 5x5 ağırlıklı ortalama (ara/src/duz.rs)
      this.calm = [
        this.prog(`uniform sampler2D a;uniform ivec2 s;out vec4 o;void w(inout vec2 a,inout vec2 b){vec2 t=min(a,b);b=max(a,b);a=t;}void main(){ivec2 p=ivec2(gl_FragCoord.xy);vec2 v[9];for(int i=0;i<9;i++)v[i]=texelFetch(a,clamp(p+ivec2(i%3,i/3)-1,ivec2(0),s-1),0).xy;${[[1, 2], [4, 5], [7, 8], [0, 1], [3, 4], [6, 7], [1, 2], [4, 5], [7, 8], [0, 3], [5, 8], [4, 7], [3, 6], [1, 4], [2, 5], [4, 7], [4, 2], [6, 4], [4, 2]].map(([a, b]) => `w(v[${a}],v[${b}]);`).join('')}o=vec4(v[4],0,1);}`),
        this.prog(`uniform sampler2D a;uniform ivec2 s;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy);vec2 v=vec2(0);for(int y=-2;y<=2;y++)for(int x=-2;x<=2;x++)v+=texelFetch(a,clamp(p+ivec2(x,y),ivec2(0),s-1),0).xy*float((3-abs(x))*(3-abs(y)));o=vec4(v/81.,0,1);}`),
      ];
      // Olduğu yerde karıştırmak daha iyi tutuyorsa hareket sıfırlanır (duz.rs `still`): önce iki fark, sonra karar
      this.still = [
        this.prog(`uniform sampler2D a,b,v;uniform float t;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy);vec2 d=texelFetch(v,p,0).xy;vec2 r=vec2(0);for(int i=0;i<4;i++){ivec2 c=p*2+ivec2(i&1,i>>1);vec2 q=vec2(c)+.5;r+=vec2(abs(at(a,q-t*d)-at(b,q+(1.-t)*d)),abs(texelFetch(a,c,0).r-texelFetch(b,c,0).r));}o=vec4(r*63.75,0,1);}`.replace('void main', 'float at(sampler2D s,vec2 p){vec2 z=vec2(textureSize(s,0));p=clamp(p-.5,vec2(0),z-1.001);ivec2 i=ivec2(p);vec2 f=p-vec2(i);return mix(mix(texelFetch(s,i,0).r,texelFetch(s,i+ivec2(1,0),0).r,f.x),mix(texelFetch(s,i+ivec2(0,1),0).r,texelFetch(s,i+1,0).r,f.x),f.y);}void main')),
        this.prog(`uniform sampler2D a,v;uniform ivec2 s;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy);vec2 e=vec2(0);float m=0.;for(int i=0;i<9;i++){vec2 q=texelFetch(a,clamp(p+ivec2(i%3,i/3)-1,ivec2(0),s-1),0).xy;e+=q;m=max(m,q.y);}e/=9.;float k=1.-max((e.x-e.y-2.55)/5.1,1.-max(m-2.,0.)/2.);o=vec4(texelFetch(v,p,0).xy*clamp(k,0.,1.),0,1);}`),
      ];
      this.pay = this.prog(`uniform sampler2D a;uniform int w;uniform float t;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy),c=p/4;int k=(p.y&3)*4+(p.x&3);float m=texelFetch(a,c+ivec2(w*(2+k/4),0),0)[k&3]+log(t/(1.-t));o=vec4(1./(1.+exp(-m)));}`);
      // Buluşan karelerin ortalama farkı: sahne değiştiyse ara kare gösterilmez
      this.gap = this.prog(`uniform sampler2D a;uniform ivec2 s;uniform int k;out vec4 o;void main(){float e=0.;ivec2 z=s/16;ivec2 p=ivec2(gl_FragCoord.xy);for(int y=0;y<16;y++)for(int x=0;x<16;x++){ivec2 c=(p*16+ivec2(x,y))*s/(16*16);e+=texelFetch(a,c+ivec2(s.x*(k/4),0),0)[k&3];}o=vec4(e/256.);}`);
      this.last = n;
    }
    /** Kalite ağı (ara/src/net.rs ile aynı): parlaklığı iki katına çıkarırken eklenecek ayrıntı. Ağırlıklar betiğe sabit yazılır */
    lens() {
      if (this.zoom) return; this.size = ''; const [a, b, c] = lens, v4 = (f) => `vec4(${[0, 1, 2, 3].map((r) => f(r).toFixed(6)).join()})`, m4 = (l, o, i, k) => `mat4(${[0, 1, 2, 3].map((j) => v4((r) => l.w(o * 4 + r, i * 4 + j, k))).join()})`;
      const taps = (s, f) => Array.from({ length: s * s }, (_, k) => f(k, `ivec2(${k % s - (s >> 1)},${(k / s | 0) - (s >> 1)})`)).join('');
      this.zoom = [
        this.prog(`uniform sampler2D a;out vec4 o;void main(){o=vec4((dot(texelFetch(a,ivec2(gl_FragCoord.xy),0).rgb,vec3(.2126,.7152,.0722))*219.+16.)/255.);}`),
        this.prog(`uniform sampler2D a;uniform ivec2 s;layout(location=0)out vec4 o;layout(location=1)out vec4 q;void main(){ivec2 p=ivec2(gl_FragCoord.xy);vec4 x=${v4((r) => a.b(r))},y=${v4((r) => a.b(4 + r))};float v;${taps(a.side, (k, d) => `v=texelFetch(a,clamp(p+${d},ivec2(0),s-1),0).r-.5;x+=v*${v4((r) => a.w(r, 0, k))};y+=v*${v4((r) => a.w(4 + r, 0, k))};`)}o=max(x,0.);q=max(y,0.);}`),
        this.prog(`uniform sampler2D a,b;uniform ivec2 s;layout(location=0)out vec4 o;layout(location=1)out vec4 q;void main(){ivec2 p=ivec2(gl_FragCoord.xy),c;vec4 x=${v4((r) => b.b(r))},y=${v4((r) => b.b(4 + r))},u,v;${taps(b.side, (k, d) => `c=clamp(p+${d},ivec2(0),s-1);u=texelFetch(a,c,0);v=texelFetch(b,c,0);x+=${m4(b, 0, 0, k)}*u+${m4(b, 0, 1, k)}*v;y+=${m4(b, 1, 0, k)}*u+${m4(b, 1, 1, k)}*v;`)}o=max(x,0.);q=max(y,0.);}`),
        this.prog(`uniform sampler2D a,b;out vec4 o;void main(){ivec2 p=ivec2(gl_FragCoord.xy);o=${v4((r) => c.b(r))}+${m4(c, 0, 0, 0)}*texelFetch(a,p,0)+${m4(c, 0, 1, 0)}*texelFetch(b,p,0);}`),
        // Ayrıntı her noktanın dörde bölünmüş halidir (r: sol üst, g: sağ üst, b: sol alt, a: sağ alt)
        this.prog(`uniform sampler2D a,d;uniform vec2 out_;uniform ivec2 s;out vec4 o;float at(ivec2 p){p=clamp(p,ivec2(0),s*2-1);return texelFetch(d,p/2,0)[(p.y&1)*2+(p.x&1)];}void main(){vec2 p=gl_FragCoord.xy/out_;p.y=1.-p.y;vec2 g=p*vec2(s*2)-.5,f=fract(g);ivec2 i=ivec2(floor(g));float e=mix(mix(at(i),at(i+ivec2(1,0)),f.x),mix(at(i+ivec2(0,1)),at(i+1),f.x),f.y);o=vec4(texture(a,p).rgb+e*255./219.,1);}`),
      ];
    }
    /** Dokudaki görüntüyü ayrıntısını tamamlayarak tuvale çizer */
    enlarge(t) {
      const [luma, one, two, three, end] = this.zoom, [y, a, b, c, d, e] = this.rich, s = { i: this.full };
      this.run(luma, y, { a: t }); this.run(one, [a, b], { a: y, s }); this.run(two, [c, d], { a, b, s }); this.run(three, e, { a: c, b: d }); this.run(end, null, { a: t, d: e, s, out_: { v: [this.canvas.width, this.canvas.height] } });
    }
    shader(t, s) { const g = this.g, x = g.createShader(t); g.shaderSource(x, s); g.compileShader(x); return x; }
    prog(s) { const g = this.g, p = g.createProgram(); g.attachShader(p, this.vert); g.attachShader(p, this.shader(g.FRAGMENT_SHADER, HEAD + s)); g.linkProgram(p); const o = { p, u: {} }; (this.all ||= []).push(o); return o; }
    /** Gölgelendiriciler arka planda derlenir; bitmeden sorulursa sayfa donar */
    built() { const x = this.par ??= this.g.getExtension('KHR_parallel_shader_compile') || false; return !x || this.all.every((o) => this.g.getProgramParameter(o.p, x.COMPLETION_STATUS_KHR)); }
    ready() { const g = this.g; for (const o of this.all) if (!o.ok) { if (!g.getProgramParameter(o.p, g.LINK_STATUS)) throw new Error('gölgelendirici: ' + g.getProgramInfoLog(o.p) + g.getAttachedShaders(o.p).map((s) => g.getShaderInfoLog(s)).join()); o.ok = true; } }
    tex(f) { const g = this.g, t = g.createTexture(); g.bindTexture(g.TEXTURE_2D, t); for (const [k, v] of [[g.TEXTURE_MIN_FILTER, f], [g.TEXTURE_MAG_FILTER, f], [g.TEXTURE_WRAP_S, g.CLAMP_TO_EDGE], [g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE]]) g.texParameteri(g.TEXTURE_2D, k, v); return t; }
    /** Hesabın yazıldığı doku; boy değişince hepsi bırakılır */
    room(w, h, kind = 'RGBA16F', f) { const g = this.g, t = this.tex(f ?? g.NEAREST); g.texStorage2D(g.TEXTURE_2D, 1, g[kind], w, h); const o = { t, w, h }; this.list.push(o); return o; }
    run(o, to, u) {
      const g = this.g; g.useProgram(o.p); let n = 0;
      for (const k in u) { const l = o.u[k] ??= g.getUniformLocation(o.p, k), v = u[k]; if (v?.t || v instanceof WebGLTexture) { g.activeTexture(g.TEXTURE0 + n); g.bindTexture(g.TEXTURE_2D, v.t || v); g.uniform1i(l, n++); } else if (v.f !== undefined) g.uniform1f(l, v.f); else if (v.v) g.uniform2f(l, ...v.v); else if (v.i) g.uniform2i(l, ...v.i); else g.uniform1i(l, v); }
      if (to) { const two = to[1], z = to[0] || to; g.bindFramebuffer(g.FRAMEBUFFER, two ? this.pair : this.fb); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, z.t, 0); if (two) { g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT1, g.TEXTURE_2D, two.t, 0); g.drawBuffers([g.COLOR_ATTACHMENT0, g.COLOR_ATTACHMENT1]); } g.viewport(0, 0, z.w, z.h); } else { g.bindFramebuffer(g.FRAMEBUFFER, null); g.viewport(0, 0, this.canvas.width, this.canvas.height); }
      g.drawArrays(g.TRIANGLES, 0, 3);
    }
    /** Ağırlık dokusu. `cols`: girişteki yerlerin ağdaki kanal sırası (-1: boş). Son sütun sabit terimdir */
    weights(c, cols) {
      const g = this.g, q = cols.length / 4, n = c.to / 4, s = c.side * c.side, w = q * 4 + 1, d = new Uint16Array(w * n * s * 4);
      for (let o = 0; o < n; o++) for (let k = 0; k < s; k++) { const y = (o * s + k) * w * 4; for (let i = 0; i < q; i++) for (let r = 0; r < 4; r++) for (let j = 0; j < 4; j++) if (cols[i * 4 + j] >= 0) d[y + (i * 4 + r) * 4 + j] = c.w(o * 4 + r, cols[i * 4 + j], k); if (!k) for (let r = 0; r < 4; r++) d[y + q * 16 + r] = c.b(o * 4 + r); }
      const t = this.tex(g.NEAREST); g.texStorage2D(g.TEXTURE_2D, 1, g.RGBA16F, w, n * s); g.texSubImage2D(g.TEXTURE_2D, 0, 0, 0, w, n * s, g.RGBA, g.HALF_FLOAT, d); return t;
    }
    /** Evrişim: çıkışın her noktası dört kanaldır, gruplar yan yana döşenir */
    conv(c, { relu = true, add = false } = {}) {
      const q = c.from / 4, s = c.side, e = s >> 1;
      return { w: this.weights(c, Array.from({ length: c.from }, (_, i) => i)), p: this.prog(`uniform sampler2D a,k;uniform ivec2 s;out vec4 o;void main(){ivec2 f=ivec2(gl_FragCoord.xy);int g=f.x/s.x;ivec2 p=ivec2(f.x-g*s.x,f.y);vec4 r=texelFetch(k,ivec2(${q * 4},g*${s * s}),0);for(int y=0;y<${s};y++)for(int x=0;x<${s};x++){ivec2 c=p+ivec2(x,y)-${e};if(c.x<0||c.y<0||c.x>=s.x||c.y>=s.y)continue;int h=g*${s * s}+y*${s}+x;for(int i=0;i<${q};i++){vec4 v=texelFetch(a,ivec2(c.x+i*s.x,c.y),0);r+=vec4(dot(texelFetch(k,ivec2(i*4,h),0),v),dot(texelFetch(k,ivec2(i*4+1,h),0),v),dot(texelFetch(k,ivec2(i*4+2,h),0),v),dot(texelFetch(k,ivec2(i*4+3,h),0),v));}}${add ? 'r+=texelFetch(a,f,0);' : ''}${relu ? 'r=max(r,0.);' : ''}o=r;}`) };
    }
    level(l, i) {
      const S = 2 * l.r + 1, K = S * S, fine = i === levels.length - 1, prev = i ? levels[i - 1].first.to : 0, T = Math.ceil(K / 4), one = l.first;
      // Girişin sırası: maliyetler, ortalama, hareketin kalanı, an | önceki düzey | fark
      const head = Math.ceil((K + 4) / 4) * 4, cols = Array.from({ length: head }, (_, j) => (j < K + 4 ? j : -1)); if (fine) for (let j = 0; j < 16; j++) cols.push(K + 4 + prev + j);
      const base = `ivec2 bas(ivec2 p){return ivec2(floor(${i ? 'texelFetch(v,p/2,0).xy*2.+texelFetch(z,p/2,0).xy*2.' : 'vec2(0)'}+.5));}`;
      const cell = `uniform sampler2D a,b,v,z;uniform ivec2 s;uniform float t;out vec4 o;${base}float at(sampler2D q,ivec2 p){return texelFetch(q,clamp(p,ivec2(0),s*4-1),0).r;}`;
      const q = cols.length / 4;
      return {
        l, K, T, wide: q,
        raw: this.prog(cell + `void main(){ivec2 f=ivec2(gl_FragCoord.xy);int g=f.x/s.x;ivec2 p=ivec2(f.x-g*s.x,f.y),e=bas(p);vec4 r=vec4(0);for(int j=0;j<4;j++){int k=g*4+j;if(k>=${K})break;ivec2 d=e+ivec2(k%${S},k/${S})-${l.r},m=ivec2(floor(vec2(d)*t+.5)),h=d-m;float c=0.;for(int y=0;y<4;y++)for(int x=0;x<4;x++){ivec2 u=p*4+ivec2(x,y);c+=abs(at(a,u-m)-at(b,u+h));}r[j]=c/16.;}o=r;}`),
        // En iyi tutan hareketlerin ortalaması: (hareket, taban)
        best: this.prog(cell.replace('uniform sampler2D a,b,', 'uniform sampler2D c,') .replace(/float at.*$/, '') + `void main(){ivec2 p=ivec2(gl_FragCoord.xy);float n=0.,lo=1e9;for(int k=0;k<${K};k++){float x=texelFetch(c,ivec2(p.x+k/4*s.x,p.y),0)[k&3];n+=x;lo=min(lo,x);}n=n/${K}.+.02;vec3 m=vec3(0);for(int k=0;k<${K};k++){float x=texelFetch(c,ivec2(p.x+k/4*s.x,p.y),0)[k&3];m+=exp((lo-x)/n*${l.sharp.toFixed(6)})*vec3(vec2(ivec2(k%${S},k/${S})-${l.r}),1);}vec2 e=vec2(bas(p));o=vec4(e+m.xy/m.z,e);}`),
        pack: this.prog(`uniform sampler2D a,b,c,e;uniform ivec2 s;uniform float t;out vec4 o;float at(sampler2D q,ivec2 p){return texelFetch(q,clamp(p,ivec2(0),s*4-1),0).r;}void main(){ivec2 f=ivec2(gl_FragCoord.xy);int g=f.x/s.x;ivec2 p=ivec2(f.x-g*s.x,f.y);vec4 v=texelFetch(e,p,0),r=vec4(0);if(g>=${head / 4}){int y=g-${head / 4};ivec2 d=ivec2(v.zw),m=ivec2(floor(v.zw*t+.5)),h=d-m;for(int x=0;x<4;x++){ivec2 u=p*4+ivec2(x,y);r[x]=(at(a,u-m)-at(b,u+h))*4.;}o=r;return;}float n=0.;for(int k=0;k<${K};k++)n+=texelFetch(c,ivec2(p.x+k/4*s.x,p.y),0)[k&3];n/=${K}.;for(int j=0;j<4;j++){int k=g*4+j;if(k<${K})r[j]=texelFetch(c,ivec2(p.x+k/4*s.x,p.y),0)[k&3]/(n+.02);else if(k==${K})r[j]=n*8.;else if(k==${K + 1})r[j]=v.x-v.z;else if(k==${K + 2})r[j]=v.y-v.w;else if(k==${K + 3})r[j]=t;}o=r;}`),
        one: { w: this.weights(one, cols), z: prev ? this.weights(one, Array.from({ length: prev }, (_, j) => K + 4 + j)) : null, p: this.prog(`uniform sampler2D a,k,h,z;uniform ivec2 s;out vec4 o;void main(){ivec2 f=ivec2(gl_FragCoord.xy);int g=f.x/s.x;ivec2 p=ivec2(f.x-g*s.x,f.y);vec4 r=texelFetch(k,ivec2(${q * 4},g),0);for(int i=0;i<${q};i++){vec4 v=texelFetch(a,ivec2(p.x+i*s.x,p.y),0);r+=vec4(dot(texelFetch(k,ivec2(i*4,g),0),v),dot(texelFetch(k,ivec2(i*4+1,g),0),v),dot(texelFetch(k,ivec2(i*4+2,g),0),v),dot(texelFetch(k,ivec2(i*4+3,g),0),v));}${prev ? `for(int i=0;i<${prev / 4};i++){vec4 v=texelFetch(h,ivec2(p.x/2+i*s.x/2,p.y/2),0);r+=vec4(dot(texelFetch(z,ivec2(i*4,g),0),v),dot(texelFetch(z,ivec2(i*4+1,g),0),v),dot(texelFetch(z,ivec2(i*4+2,g),0),v),dot(texelFetch(z,ivec2(i*4+3,g),0),v));}` : ''}o=max(r,0.);}`) },
        mid: l.mid.map((c, k) => this.conv(c, { add: k === 1 })), last: this.conv(l.last, { relu: false }),
      };
    }
    fit(w, h) {
      if (this.size === w + 'x' + h) return; this.size = w + 'x' + h; const g = this.g; for (const o of this.list) g.deleteTexture(o.t); this.list = []; this.ids = [0, 0]; this.full = [w, h];
      if (this.zoom) { this.rich = [this.room(w, h, 'R8'), ...Array.from({ length: 5 }, () => this.room(w, h))]; this.mix = this.room(w, h, 'RGBA8', g.LINEAR); }
      if (!this.net) return; let n = 1; while (Math.floor(w / n) * Math.floor(h / n) > WORK) n++; if (this.light) n += Math.ceil(n / 3); this.n = n; this.in = [Math.floor(w / n), Math.floor(h / n)];
      const [gw, gh] = this.grid = this.in.map((v) => Math.ceil(v / 32) * 32);
      this.pics = [0, 1].map(() => [3, 2, 1, 0].map((k) => this.room(gw >> k, gh >> k, 'R8')));
      this.maps = this.net.map((l, i) => { const x = gw / 32 << i, y = gh / 32 << i, c = l.l.first.to / 4; return { s: [x, y], raw: this.room(x * l.T, y), best: this.room(x, y), pack: this.room(x * l.wide, y), a: this.room(x * c, y), b: this.room(x * c, y), last: this.room(x * l.l.last.to / 4, y) }; });
      this.flow = this.room(gw / 2, gh / 2, 'RGBA16F', g.LINEAR); this.temp = this.room(gw / 2, gh / 2, 'RGBA16F', g.LINEAR); this.diff = this.room(gw / 2, gh / 2); this.mask = this.room(gw, gh, 'R8', g.LINEAR); this.err = this.room(16, 16, 'RGBA8');
    }
    /** Videonun şimdiki karesini alır */
    take(v, id) {
      const g = this.g; this.fit(v.videoWidth, v.videoHeight); this.up.reverse(); this.pics?.reverse(); this.ids = [this.ids[1], id];
      g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, this.up[1]); g.pixelStorei(g.UNPACK_FLIP_Y_WEBGL, false); g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, g.RGBA, g.UNSIGNED_BYTE, v);
      if (!this.net || !goal) return; const p = this.pics[1]; this.run(this.shrink, p[3], { a: this.up[1], s: { i: this.in }, n: this.n }); for (let k = 2; k >= 0; k--) this.run(this.halve, p[k], { a: p[k + 1] });
    }
    /** `take` ile alınan son iki karenin arasındaki `t` anını hazırlar */
    think(t) {
      let was = null; const T = { f: t };
      this.net.forEach((l, i) => {
        const m = this.maps[i], s = { i: m.s }, a = this.pics[0][i], b = this.pics[1][i], v = was ? { v: was.best, z: was.last } : {};
        this.run(l.raw, m.raw, { a, b, ...v, s, t: T }); this.run(l.best, m.best, { c: m.raw, ...v, s }); this.run(l.pack, m.pack, { a, b, c: m.raw, e: m.best, s, t: T });
        this.run(l.one.p, m.a, { a: m.pack, k: l.one.w, ...(was ? { h: was.out, z: l.one.z } : {}), s }); let x = m.a, y = m.b;
        for (const c of l.mid) { this.run(c.p, y, { a: x, k: c.w, s }); [x, y] = [y, x]; } m.out = x; this.run(l.last.p, m.last, { a: x, k: l.last.w, s }); was = m;
      });
      const w = was.s[0]; { const z = this.flow, s = { i: [z.w, z.h] }; this.run(this.fine, z, { a: was.last, v: was.best, w }); this.run(this.calm[0], this.temp, { a: z, s }); this.run(this.calm[1], z, { a: this.temp, s }); this.run(this.still[0], this.diff, { a: this.pics[0][3], b: this.pics[1][3], v: z, t: T }); this.run(this.still[1], this.temp, { a: this.diff, v: z, s }); this.flow = this.temp; this.temp = z; } this.run(this.pay, this.mask, { a: was.last, w, t: T }); this.t = t;
      const l = this.net[this.last], k = (l.K - 1) / 2; this.run(this.gap, this.err, { a: was.raw, s: { i: was.s }, k });
    }
    /** Sahne değişti mi? Kartın bitirmesini bekler, bu yüzden yalnızca `done` olunca çağrılır */
    cut() { const g = this.g, d = new Uint8Array(16 * 16 * 4); g.bindFramebuffer(g.FRAMEBUFFER, this.fb); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, this.err.t, 0); g.readPixels(0, 0, 16, 16, g.RGBA, g.UNSIGNED_BYTE, d); let s = 0; for (let i = 0; i < d.length; i += 4) s += d[i]; return s / 256 / 255 > CUT; }
    /** 0: önceki kare, 1: ara kare, 2: son kare. `fine`: kalitesi yükseltilerek */
    draw(k, fine) {
      const src = this.up[k === 2 ? 1 : 0]; if (fine && k !== 1) return this.enlarge(src);
      const to = fine ? this.mix : null, o = { out_: { v: to ? this.full : [this.canvas.width, this.canvas.height] }, up: { f: to ? 0 : 1 } };
      if (k === 1) this.run(this.show, to, { a: this.up[0], b: this.up[1], v: this.flow, m: this.mask, ...o, full: { v: this.full }, grid: { v: this.grid }, t: { f: this.t }, n: { f: this.n }, mode: 1 }); else this.run(this.show, null, { b: src, ...o, mode: 0 });
      if (to) this.enlarge(to);
    }
    drop() { this.g.getExtension('WEBGL_lose_context')?.loseContext(); this.canvas.remove(); }
  }

  // ---- video ----
  // Video tuvalin altında değil: tek başına tam ekranda ya da küçük pencerede
  const away = (v) => document.fullscreenElement === v || document.webkitFullscreenElement === v || document.pictureInPictureElement === v;
  // Hedefe göre bir aralıkta gösterilecek anlar (src/film.rs `plan` ile aynı)
  const SLOW = 4.5, MANY = 8, plan = (dur, odd) => { const fps = 1 / dur, most = goal * (goal < 60 ? 1.12 : 1.02), k = Math.min(Math.floor(most / fps), MANY); if (!(fps >= SLOW)) return [[], true]; if (k < 2) return fps * 1.5 <= most ? (odd ? [[1 / 3], false] : [[2 / 3], true]) : [[], true]; return [Array.from({ length: k - 1 }, (_, i) => (i + 1) / k), true]; };
  // Yeniden denenmeyecek videolar (hangi ana kadar) ve kaç kez yetişilemediği
  const seen = new WeakMap(), tired = new WeakMap(); let live = null;
  // Kalite yükseltmeye yetişilemeyen videolar: kaç kez, hangi ana kadar
  const dull = new WeakMap();
  class Flow {
    constructor(v) { this.v = v; this.card = new Card(); this.id = this.runs = this.asked = this.hit = 0; this.q = []; this.todo = []; this.log = []; this.odd = false; this.gaps = []; this.slow = 0; this.count = { real: 0, made: 0, cut: 0 }; this.c = this.card.canvas; this.c.setAttribute('aria-hidden', 'true'); this.c.style.cssText = 'position:absolute;pointer-events:none;margin:0;padding:0;border:0;visibility:hidden;max-width:none;max-height:none'; this.c.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.stop('kart'); }); this.moved = -1e9; this.touch = () => { this.moved = performance.now(); }; for (const k of ['pointermove', 'pointerdown']) v.addEventListener(k, this.touch, { passive: true }); this.next(); this.tick = () => { if (this.dead) return; requestAnimationFrame(this.tick); this.beat(); }; requestAnimationFrame(this.tick); }
    next() { this.h = this.v.requestVideoFrameCallback((now, m) => { if (this.dead) return; this.next(); try { this.frame(now, m); } catch (e) { this.stop(e); } }); }
    stop(why) { if (this.dead) return; this.dead = true; this.v.cancelVideoFrameCallback?.(this.h); for (const k of ['pointermove', 'pointerdown']) this.v.removeEventListener(k, this.touch); this.card.drop(); if (live === this) live = null; if (why) { seen.set(this.v, Infinity); if (chatty) console.log('kizil akış durdu:', why); } }
    /** Yetişilemedi: önce daha küçük resimle, sonra araya daha az kareyle denenir, o da olmazsa video olduğu gibi oynar, bir süre sonra yeniden denenir; üçüncüde bırakılır */
    weary() { if (this.fine) return this.dim(); const c = this.card; if (!c.light) { c.light = true; c.size = ''; return this.calm(); } if (this.many > 1) { this.most = Math.max(1, Math.floor(this.many * .6)); return this.calm(); } const v = this.v, n = (tired.get(v) || 0) + 1; tired.set(v, n); this.stop('yavaş ' + JSON.stringify(this.count)); if (n < 3) seen.set(v, performance.now() + 20000); else post('akis-yavas'); }
    /** Kalite yükseltmeye yetişilemedi: kare hızından önce o bırakılır */
    dim() { const v = this.v, n = (dull.get(v)?.n || 0) + 1; dull.set(v, { n, until: n < 3 ? performance.now() + 20000 : Infinity }); if (n === 3) post('akis-soluk'); if (chatty) console.log('kizil kalite: yavaş', this.cost, this.room); this.calm(); }
    calm() { if (this.sync) this.card.g.deleteSync(this.sync); this.sync = null; this.cost = undefined; this.runs = this.slow = this.asked = this.hit = 0; this.reset(); }
    /** Bu kare yapay zekâyla büyütülecek mi: ekrandaki yeri kendi boyundan belirgin büyükse (film.rs `fine` ile aynı) */
    big() { const v = this.v, w = v.videoWidth; return !!sharp && Math.min(w, v.videoHeight) >= 64 && w <= 2560 && (this.wide || 0) >= w * 1.15 && !(dull.get(v)?.until > performance.now()); }
    /** Tuval videonun görüntüsünün tam üstünde durur; oynatıcının düğmeleri üstte kalır */
    place() {
      const v = this.v, c = this.c, s = getComputedStyle(v), n = (k) => parseFloat(s[k]) || 0; if (c.previousSibling !== v) v.after(c);
      let w = v.clientWidth - n('paddingLeft') - n('paddingRight'), h = v.clientHeight - n('paddingTop') - n('paddingBottom'), x = v.offsetLeft + v.clientLeft + n('paddingLeft'), y = v.offsetTop + v.clientTop + n('paddingTop');
      const fit = s.objectFit, k = v.videoWidth / v.videoHeight; let ok = w > 80 && h > 60 && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > .99 && (fit === 'fill' || fit === 'contain'); if (fit === 'contain') { const W = Math.min(w, h * k), H = W / k; x += (w - W) / 2; y += (h - H) / 2; w = W; h = H; }
      // Konumu belli olmayan bir kutudaysa ölçüler başka öğeye göredir
      const r = Math.min(devicePixelRatio || 1, 2), most = sharp ? Math.max(1920, Math.min(3840, v.videoWidth * 2)) : 1920; this.wide = w * r; const key = [x, y, w, h, s.zIndex, s.transform, most].join(); if (key !== this.key) { this.key = key; Object.assign(c.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px', zIndex: s.zIndex, transform: s.transform }); const z = Math.min(1, most / (w * r)); c.width = Math.round(w * r * z); c.height = Math.round(h * r * z); this.fresh = false; }
      return ok;
    }
    hide() { if (this.shown) { this.shown = false; this.c.style.visibility = 'hidden'; } }
    reveal() { if (!this.shown) { this.shown = true; this.c.style.visibility = 'visible'; } }
    reset() { this.q = []; this.todo = []; this.odd = false; this.last = null; this.hide(); }
    /** Aynı kare yineleniyor mu? 8 ya da 15 FPS'lik görüntü çoğu zaman 30 ya da 60 FPS'lik dosyada durur (film.rs `queue` ile aynı iş) */
    twin(t) {
      const W = 160, H = 90, x = this.eye ||= Object.assign(document.createElement('canvas'), { width: W, height: H }).getContext('2d', { willReadFrequently: true }); let d; try { x.drawImage(this.v, 0, 0, W, H); d = x.getImageData(0, 0, W, H).data; } catch { return false; }
      const o = this.old, gap = t - this.when; let same = !!o && gap > 0 && gap < 1 / SLOW - .03; for (let i = 1; same && i < d.length; i += 4) if (Math.abs(d[i] - o[i]) > 14) same = false;
      if (!same) { this.old = d; this.when = t; } return same;
    }
    frame(now, m) {
      const v = this.v; if (!v.videoWidth || away(v) || document.hidden || v.paused || v.seeking) return this.reset();
      if (goal && this.twin(m.mediaTime)) return;
      const gap = this.last === null || this.last === undefined ? 0 : (m.mediaTime - this.last), rate = v.playbackRate || 1; this.last = m.mediaTime; this.count.real++;
      if (gap < 0 || gap > 0.5) { this.gaps = []; this.odd = false; } else if (gap > 0.001) { this.gaps.push(gap); if (this.gaps.length > 9) this.gaps.shift(); }
      if (gap && gap <= 0.001) return;
      // Kaçan kareler aralığı uzatır: videonun kendi hızını kısa aralıklar söyler
      const dur = this.gaps.length ? [...this.gaps].sort((a, b) => a - b)[this.gaps.length >> 2] / rate : 0, [all, stay] = this.gaps.length < 4 ? [[], true] : plan(dur, this.odd), ts = this.most && all.length > this.most ? Array.from({ length: this.most }, (_, i) => (i + 1) / (this.most + 1)) : all; this.many = ts.length;
      this.dur = dur; if (!ts.length) { this.q = []; this.todo = []; if (this.gaps.length >= 9 && dur && (!goal || !plan(dur, false)[0].length)) this.idle = (this.idle || 0) + 1; } else this.idle = 0;
      const there = this.place(), fine = there && this.big();
      // Zaten yeterince akıcı ve büyük olmayan video için kart çalıştırılmaz
      if (!ts.length && !fine) { this.fine = false; this.hide(); if (this.card.size) this.card.ids = [0, 0]; if (this.gaps.length < 3 || this.idle > 3 || !goal) return; }
      if (!there) return this.hide();
      const c = this.card; if (goal && !c.net) { c.flows(); this.linked = false; } if (fine && !c.zoom) { c.lens(); this.linked = false; } if (!this.linked) { if (!c.built()) return; c.ready(); this.linked = true; }
      if (fine !== !!this.fine) { this.fine = fine; this.cost = undefined; this.runs = this.slow = 0; }
      const t0 = performance.now(), busy = () => { this.sync = c.g.fenceSync(c.g.SYNC_GPU_COMMANDS_COMPLETE, 0); c.g.flush(); this.sent = performance.now(); };
      if (!ts.length) {
        if (!fine) { c.take(v, ++this.id); return; }
        // Yalnızca kalite: video karesi beklemeden, o an çizilir. Kart hâlâ öncekiyle uğraşıyorsa bu kare atlanır
        this.room = dur * 1000 || 33; if (this.sync) { if (this.runs > 3) this.slow += 3; return; }
        c.take(v, ++this.id); this.paint(2); busy(); return;
      }
      c.take(v, ++this.id); if (!c.ids[0] || Math.abs(gap / rate - dur) > dur * .5) { this.q = []; this.todo = []; this.odd = false; if (fine) this.paint(2); return fine ? undefined : this.hide(); }
      // Tarayıcı kareyi bazen bir yenileme geç haber verir; öyle izlenirse aralıklar bir uzar bir kısalır, video titrer.
      // Kareler videonun kendi saatine göre dizilir, iki saatin farkı yavaşça izlenir
      const off = now - m.mediaTime * 1000 / rate; this.base = this.base === undefined || this.pace !== rate || Math.abs(off - this.base) > 40 ? off : this.base + (off - this.base) * .08; this.pace = rate;
      const start = Math.max(this.base + m.mediaTime * 1000 / rate, t0 - 8); this.q = stay ? [{ at: start, k: 0 }] : []; this.todo = [];
      // Kart hâlâ önceki kareyle uğraşıyor: bu aralığa ara kare yok
      if (this.sync) { if (this.runs > 3) this.slow++; this.q = [{ at: start, k: 0 }]; this.odd = false; return; }
      // Üretilenlerin çoğu ekrana yetişmiyorsa (kart hızlı, ekran yavaş olabilir) uğraşmanın anlamı yok
      if ((this.asked += ts.length) > 45) { const few = this.hit < this.asked * .6; this.asked = this.hit = 0; if (few) return this.weary(); }
      // Kart bir ara kareyi hesaplar, o çizilince sıradakine geçer
      this.room = dur * 1000 / ts.length; this.todo = ts.map((t) => ({ t, at: start + t * dur * 1000, k: 1 })); this.busy = busy; this.think(); this.odd = !this.odd && stay && ts.length === 1 && ts[0] !== .5;
    }
    think() { const n = this.todo.shift(); if (!n) return; this.card.think(n.t); this.busy(); this.q.push(n); }
    /** 0: önceki kare, 1: ara kare, 2: son kare. Tarayıcının kendi düğmeleri videonun içindedir, tuval onları örtmesin */
    paint(k) { const cover = this.v.controls && performance.now() - this.moved < 3500; this.card.draw(k, this.fine); this.log.push([performance.now(), k === 1]); cover ? this.hide() : this.reveal(); }
    /** Ekran her yenilendiğinde: sırası gelen kare çizilir */
    beat() {
      const v = this.v, c = this.card; if (!v.isConnected) return this.stop(); if (v.paused || v.seeking || v.ended || away(v)) {
        // Durunca netleşmiş kare kalır; ekrandaki yeri değişirse ya da ayar kapanırsa videonun kendisine dönülür
        if (this.shown) { this.fresh = true; if (!this.fine || v.seeking || away(v) || !this.place() || !this.fresh || !this.big()) this.reset(); } return;
      }
      if (this.sync) { const g = c.g, r = g.clientWaitSync(this.sync, 0, 0); if (r === g.TIMEOUT_EXPIRED) { if (performance.now() - this.sent > (this.runs > 3 ? 1000 : 6000)) return this.weary(); } else { g.deleteSync(this.sync); this.sync = null; const ms = performance.now() - this.sent; if (++this.runs > 3) this.cost = this.cost === undefined ? ms : this.cost * .9 + ms * .1; this.slow = (this.cost || 0) > this.room * .9 ? this.slow + 1 : Math.max(0, this.slow - 2); if (this.slow > 30) return this.weary(); if (this.q.some((n) => n.k)) { this.cutNow = c.cut(); if (this.cutNow) this.count.cut++; } } }
      const now = performance.now() + 6; let n = null; while (this.q.length && this.q[0].at <= now) n = this.q.shift(); if (!n) return;
      if (n.k) { if (this.sync) { this.todo = []; return; } this.hit++; if (!this.cutNow) { this.count.made++; this.paint(1); } this.think(); } else this.paint(0);
    }
  }
  const post = (t) => { try { window.ipc.postMessage(JSON.stringify({ t })); } catch {} };
  // ---- istatistikler ----
  const num = (v, n = 1) => (Number.isFinite(v) ? v.toFixed(n).replace('.', ',') : '–');
  let ping = NaN; const sound = async () => { const t = performance.now(); try { await fetch(location.origin + (/(^|\.)youtube\.com$/.test(location.hostname) ? '/generate_204' : '/favicon.ico'), { method: 'HEAD', cache: 'no-store', credentials: 'omit' }); ping = performance.now() - t; } catch { ping = NaN; } };
  /** Videonun sol üst köşesindeki pano (KızılFire'daki eşi: film.rs `board`) */
  class Board {
    constructor(v) {
      this.v = v; this.log = []; this.gaps = []; this.box = document.createElement('div'); this.box.setAttribute('aria-hidden', 'true');
      this.box.style.cssText = 'position:absolute;pointer-events:none;box-sizing:border-box;margin:0;padding:8px;border-radius:6px;background:rgba(0,0,0,.67);color:#fff;font:12px/17px sans-serif;text-align:left;white-space:pre;z-index:9;text-shadow:none;letter-spacing:0';
      const next = () => { this.h = v.requestVideoFrameCallback?.((now, m) => { if (this.dead) return; next(); const gap = m.mediaTime - this.last; this.last = m.mediaTime; if (gap > .001 && gap < .5) { this.gaps.push(gap); if (this.gaps.length > 15) this.gaps.shift(); } this.log.push([performance.now(), m.processingDuration]); }); }; next();
      this.t = setInterval(() => this.write(), 500); this.p = setInterval(sound, 5000); sound(); this.write();
    }
    write() {
      const v = this.v; if (!v.isConnected) return this.stop(); if (this.box.parentNode !== v.parentNode) v.after(this.box);
      this.box.style.left = v.offsetLeft + 8 + 'px'; this.box.style.top = v.offsetTop + 8 + 'px';
      const t = performance.now() - 1000, late = (l) => { while (l.length && l[0][0] < t) l.shift(); return l; }, l = late(this.log), f = live && !live.dead && live.v === v && live.shown ? live : null, on = f ? late(f.log) : l;
      const made = f ? on.filter((x) => x[1]).length : 0, q = v.getVideoPlaybackQuality?.(), gap = [...this.gaps].sort((a, b) => a - b)[this.gaps.length >> 1], k = Math.min(devicePixelRatio || 1, 2), b = v.buffered;
      const cost = l.map((x) => x[1]).filter((x) => x >= 0), wait = cost.length ? cost.reduce((a, b) => a + b) / cost.length * 1000 : NaN;
      let ahead = 0; for (let i = 0; i < b.length; i++) if (b.start(i) <= v.currentTime + .1 && b.end(i) > v.currentTime) ahead = b.end(i) - v.currentTime;
      const o = [`Ekranda: ${v.paused ? 0 : on.length} FPS (videonun kendisi ${gap ? Math.round(1 / gap) : '–'})`, `Atlanan kare: ${q?.droppedVideoFrames ?? '–'} / ${q?.totalVideoFrames ?? '–'}`, `Gecikme: ${num(f && made ? (wait || 0) + (live.dur || 0) * 1000 : wait)} ms`, `İnternet gecikmesi: ${num(ping, 0)} ms`, `Hazır bekleyen: ${num(ahead)} sn`, `Boy: ${v.videoWidth}x${v.videoHeight}, ekranda ${Math.round(v.clientWidth * k)}x${Math.round(v.clientHeight * k)}`];
      if (goal) o.push(`YDKOS ${goal} FPS: ` + (made ? `saniyede ${made} kare üretiyor` : 'üretmiyor')); if (sharp) o.push('Kalite yükseltme: ' + (f?.fine ? 'açık' : dull.get(v)?.until > performance.now() ? 'bilgisayar yetişemedi, durdu' : 'gerek yok, video küçük duruyor')); if (f?.cost !== undefined) o.push(`Yapay zekâ: kare başına ${num(f.cost)} ms`);
      this.box.textContent = o.join('\n');
    }
    stop() { this.dead = true; this.v.cancelVideoFrameCallback?.(this.h); clearInterval(this.t); clearInterval(this.p); this.box.remove(); if (board === this) board = null; }
  }
  let board = null;
  /** Oynayan en büyük video */
  const main = (ok) => [...document.querySelectorAll('video')].filter((v) => !v.paused && v.readyState > 2 && v.clientWidth > 200 && ok(v)).sort((a, b) => b.clientWidth * b.clientHeight - a.clientWidth * a.clientHeight)[0];
  const pick = () => {
    if (!stats) board?.stop(); else if (!board || !board.v.isConnected || board.v.paused) { const v = main(() => true); if (v && board?.v !== v) { board?.stop(); board = new Board(v); } }
    if (!goal && !sharp) return live?.stop(); if (live && !live.dead && live.v.isConnected && !live.v.paused) return;
    const l = main((v) => !(seen.get(v) > performance.now()) && !v.mediaKeys); if (!l || !l.requestVideoFrameCallback) return;
    if (live) { if (live.v === l) return; live.stop(); } try { live = new Flow(l); } catch (e) { seen.set(l, Infinity); if (chatty) console.log('kizil akış açılamadı:', String(e)); }
  };
  const set = ([a = 0, b = 0, c = 0]) => { if (a !== goal || b !== sharp) for (const v of document.querySelectorAll('video')) { seen.delete(v); tired.delete(v); dull.delete(v); } goal = a; sharp = b; stats = c; pick(); }; set.on = true; if (chatty) { set.card = Card; set.look = () => live && { ...live.count, cost: live.cost, dead: live.dead, shown: live.shown, fine: live.fine, w: live.c.width, n: live.card.n }; }
  Object.defineProperty(window, KEY, { value: set, configurable: true });
  addEventListener('playing', () => setTimeout(pick, 0), true); addEventListener('play', () => setTimeout(pick, 300), true); setInterval(pick, 2000); pick();
})
