"""Generate the 3-scene film directly from the original map, route trees and event timestamps."""
import numpy as np, cv2, time, io,json,subprocess,math,sys,os
from pathlib import Path
from PIL import Image,ImageFont,ImageDraw
from fontTools.ttLib import TTFont
from functools import lru_cache
import imageio_ffmpeg
os.chdir(Path(__file__).resolve().parent)
Path('review').mkdir(exist_ok=True)
cv2.setNumThreads(3)
P=Path('data'); ART=Path('../film/public/race'); OUT=Path('../../outputs')
OUT.mkdir(exist_ok=True)
J=json.loads((P/'captures.json').read_bytes())
D=json.loads(Path('../data/map.json').read_bytes())
index={(a,b):q for q,(a,b,*_) in enumerate(D['edges'])}
geometry=[np.array(e[6],np.float32) for e in D['edges']]
coords=np.array([[(x+.125)*111195.08*math.cos(math.radians(51.511)),(51.511-y)*111195.08] for _,x,y in D['nodes']])
atlas=cv2.imread(str(Path('daylight.png')))
font=TTFont(ART/'inter.woff2');font.flavor=None
buff=io.BytesIO();font.save(buff)
def color(s):return tuple(bytes.fromhex(s)[::-1])
@lru_cache(maxsize=40)
def ft(size,w):
 f=ImageFont.truetype(io.BytesIO(buff.getvalue()),size)
 f.set_variation_by_axes([w]);return f
@lru_cache(maxsize=420)
def glyph(msg,size,w):
 f=ft(size,w)
 x,y,fwidth,fheight=f.getbbox(msg,anchor='lm')
 a=Image.new('L',(fwidth-x+6,size*2))
 ImageDraw.Draw(a).text((3-x,size),msg,fill=255,font=f,anchor='lm')
 return np.array(a)
def title(im,msg,x,y,size,co,w=550,align='l'):
 mask=glyph(msg,size,w);h,ww=mask.shape
 x=int(x-(ww if align=='r' else ww/2 if align=='c' else 0));y=int(y)-size
 assert x>=0 and x+ww<=im.shape[1] and y>=0 and y+h<=im.shape[0],(msg,x,y,im.shape,mask.shape)
 view=im[y:y+h,x:x+ww]
 alpha=cv2.cvtColor(mask,cv2.COLOR_GRAY2BGR)
 tmp=np.empty_like(view);tmp[:]=co
 view[:]=cv2.add(cv2.multiply(view,255-alpha,scale=1/255),cv2.multiply(tmp,alpha,scale=1/255))
def point(v):return tuple(int(round(x)) for x in v[:2])
def circle(im,p,r,c,w=-1):cv2.circle(im,point(p),int(r),c,w,cv2.LINE_AA)
def seg(im,p,q,c,w=1):cv2.line(im,point(p),point(q),c,w,cv2.LINE_AA)
def path(im,pts,c,w=1):cv2.polylines(im,[np.rint(np.array(pts)*16).astype(np.int32)],False,c,w,cv2.LINE_AA,4)
def smooth(t):
 t=max(0,min(1,t));return t*t*(3-2*t)
def pulse(im,p,f,c,r=42):
 k=f%42/42.
 rad=round(12+r*k)
 x,y=point(p);v=im[y-r-16:y+r+17,x-r-16:x+r+17]
 z=v.copy();circle(z,(r+16,r+16),rad,c,2)
 cv2.addWeighted(z,(1-k)*.68,v,1-(1-k)*.68,0,dst=v)
def box(im,x,y,w,h,c):
 x,y,w,h=map(int,(x,y,w,h))
 cv2.rectangle(im,(x+6,y),(x+w-6,y+h),c,-1)
 cv2.rectangle(im,(x,y+6),(x+w,y+h-6),c,-1)
 for a in (x+6,x+w-6):
  for b in (y+6,y+h-6):circle(im,(a,b),6,c)
C=[color('f25b0a'),color('e0155a')]
HI=[color('bc4307'),color('bb124c')]
IV=color('192c38');GOLD=color('ffdf41');INK=color('182f3f');SKY=color('4b6270');TEAL=color('62edbc')
PAPER=color('fffdf8');WHITE=color('ffffff');MATCH=color('007352')
W,H,TOP,FPS=958,862,110,30
SLOW=2000
STEP=1e9/SLOW/FPS
PROJ=[(.095,-175,-70),(.105,760,310),(.093,130,0)]
def roadseq(a,b):
 return geometry[index[a,b]]
class Scene:
 def __init__(self,i):
  self.i=i
  info=J['selected'][i]
  self.label=info['goal'];self.start=info['start']
  s,cx,cy=PROJ[i];offset=np.array((W/2-s*cx,H/2-s*cy))
  self.s=s;self.off=offset
  self.xy=coords*s+offset
  self.a,self.b=self.xy[info['source']],self.xy[info['target']]
  m=np.array([[s/.30,0,offset[0]-s*7200],[0,s/.30,offset[1]-s*6000]])
  base=cv2.warpAffine(atlas,m,(W,H),flags=cv2.INTER_LINEAR)
  base=cv2.GaussianBlur(base,(3,3),.53)
  self.base=base
  self.raster=[];self.wall=[];self.catch=[];self.ready=[]
  for j,lang in enumerate(['rust','blood']):
   vals=np.fromfile(P/f'{i+1}-{lang}.bin',dtype='<u8')
   d,k,n,ns=map(int,vals[:4])
   self.distance=d/1e6
   arr=vals[4+k:].reshape(-1,2)
   times=arr[:,1].astype(float)/STEP
   self.wall.append(ns)
   self.catch.append(times[-1]);self.ready.append(times[0])
   ids=(arr[:,0]&4294967295).tolist();parents=(arr[:,0]>>32).tolist()
   # A connection is drawn from its settled parent towards the child. Its tip
   # reaches each child on the exact recorded timestamp to within one frame.
   stamp=dict(zip(ids,times));AA=2
   sheet=np.zeros((H*AA,W*AA),np.uint8)
   for a,b in zip(parents[1:],ids[1:]):
    t0,t1=stamp[a],stamp[b];p=roadseq(a,b)*s+offset
    f0,f1=math.ceil(t0),math.ceil(t1)
    if f1-f0<=1:
     cv2.polylines(sheet,[np.rint(p*AA).astype(np.int32)],False,f1+1,2,cv2.LINE_8)
    else:
     ds=np.r_[0,np.cumsum(np.linalg.norm(np.diff(p,axis=0),axis=1))]
     keys=ds/max(1e-10,ds[-1])*(t1-t0)+t0
     samples=np.sort(np.r_[keys,np.arange(f0,f1)])
     xx=np.interp(samples,keys,p[:,0]);yy=np.interp(samples,keys,p[:,1])
     pts=np.round(np.stack((xx,yy),-1)*AA).astype(np.int32)
     for l,t in enumerate(samples[1:]):
      cv2.line(sheet,tuple(pts[l]),tuple(pts[l+1]),int(math.ceil(t))+1,2,cv2.LINE_8)
   self.raster.append(sheet)
   ns=vals[4:4+k].tolist()[::-1]
   if not j:self.route=np.concatenate([roadseq(a,b)[:-1] for a,b in zip(ns,ns[1:])]+[coords[ns[-1]][None,:]])*s+offset
  self.ll=np.r_[0,np.cumsum(np.linalg.norm(np.diff(self.route,axis=0),axis=1))]
  self.len=math.ceil(max(self.wall)/STEP)+88
  self.limit=math.ceil(max(self.wall)/STEP)
  print('Scene',i+1,self.label,self.len,self.catch,flush=True)
 def frame(self,f):
  im=np.full((1080,1920,3),PAPER,np.uint8)
  seg(im,(960,14),(960,TOP+H-1),color("acc0c6"),2)
  for j,x in enumerate([0,962]):
   c=C[j];a=self.a;b=self.b
   u=f-self.catch[j]
   caught=u>=0
   pull=smooth((u-7)/26)
   sheet=self.raster[j]
   age=f-np.arange(256)+1
   v=np.clip(1-age/17,0,1)
   light=np.where(age>=0,(.85-.60*pull)+.15*v,0.)
   light[0]=0
   mask=cv2.LUT(sheet,(255*light).astype(np.uint8))
   mask=cv2.resize(mask,(W,H),interpolation=cv2.INTER_AREA)
   hot=cv2.LUT(sheet,np.where((age>=0)&(age<12)&(np.arange(256)>0),np.clip(1-age/12,0,1)*255,0).astype(np.uint8))
   hot=cv2.resize(hot,(W,H),interpolation=cv2.INTER_AREA)
   wide=cv2.GaussianBlur(cv2.resize(hot,(W//3,H//3)),(7,7),1.7)
   wide=cv2.resize(wide,(W,H))
   # A denser, saturated wave over a light paper map.
   edge=cv2.dilate(hot,np.ones((3,3),np.uint8))
   pigment=cv2.addWeighted(mask,1,edge,.55,0)
   pigment=cv2.addWeighted(pigment,1,wide,.96,0)
   shade=cv2.applyColorMap(pigment,np.uint8(np.arange(256)[:,None,None]*(255-np.array(c))[None,None,:]/255))
   layer=cv2.subtract(self.base,shade)
   tipmask=cv2.addWeighted(hot,.58,wide,.42,0)
   layer=cv2.subtract(layer,cv2.cvtColor(tipmask,cv2.COLOR_GRAY2BGR))
   # The wave freezes on contact. Reveal the verified route inside that tree.
   if u>=1:
    reach=self.ll[-1]*smooth((u-1)/38)
    stop=np.searchsorted(self.ll,reach,'right')
    coords0=self.route[:stop]
    if stop<len(self.ll):
     tip=np.array([np.interp(reach,self.ll,self.route[:,i]) for i in (0,1)])
     coords0=np.vstack((coords0,tip))
    else:tip=coords0[-1]
    path(layer,coords0,WHITE,15);path(layer,coords0,HI[j],10);path(layer,coords0,c,6)
    circle(layer,tip,9,INK);circle(layer,tip,4,c)
   if not caught:pulse(layer,a,f,c,32)
   circle(layer,a,15,INK);circle(layer,a,11,WHITE);circle(layer,a,7,c)
   # A permanent stationary beacon, with a lock confirmation at the real goal.
   beacon=TEAL if caught else GOLD
   if caught:pulse(layer,b,u,MATCH,54 if u<42 else 23)
   if not caught:pulse(layer,b,f+17,INK,32)
   rad=round(23-6*smooth(u/9)+2*math.sin(f*.12)*(1-smooth(u/9)))
   circle(layer,b,rad+2,INK,4);circle(layer,b,rad,beacon,3)
   if not caught:
    circle(layer,b,7,INK);circle(layer,b,5,GOLD)
    for k in range(4):
     angle=math.pi*.5*k+f*.011
     unit=np.array([math.cos(angle),math.sin(angle)])
     seg(layer,b+unit*(rad-5),b+unit*(rad+7),GOLD,2)
   else:
    circle(layer,b,rad-1,TEAL)
    path(layer,b+np.array([[-8,-1],[-2,6],[9,-6]]),INK,4)
   # Overhead label sits on the side opposite the incoming search.
   sign=1 if a[1]<b[1] else -1
   label_y=int(b[1]+sign*66)
   label=self.label if not caught else self.label+'   '+format(self.distance,'.2f')+' km'
   wid=glyph(label,26,650).shape[1]+28
   box(layer,b[0]-wid/2-2,label_y-24,wid+4,48,INK)
   box(layer,b[0]-wid/2,label_y-22,wid,44,beacon)
   title(layer,label,b[0],label_y,26,INK,650,'c')
   if f>self.limit:
    z=1+.032*smooth((f-self.limit)/88)
    transform=cv2.getRotationMatrix2D((float(b[0]),float(b[1])),0,z)
    layer=cv2.warpAffine(layer,transform,(W,H),flags=cv2.INTER_LINEAR)
   im[TOP:TOP+H,x:x+W]=layer
   h=im[:,x:x+W]
   title(h,('Rust','Blood')[j],34,56,56,HI[j],690)
   clock=min(self.wall[j],f*STEP)/1e6
   state='Found' if caught else ('Starting' if f<self.ready[j] and self.ready[j]>8 else 'Searching')
   title(h,state,W-275,57,32,MATCH if caught else SKY,600,'r')
   title(h,format(clock,'.3f')+' ms',W-34,57,40,IV,610,'r')
   seg(im,(x,TOP-2),(x+W-1,TOP-2),HI[j],3)
  for z in range(3):
   circle(im,(46+24*z,1011),7 if z==self.i else 5,IV if z==self.i else color('c6d3d7'))
  title(im,self.start,133,1010,32,IV,600)
  x=133+glyph(self.start,32,600).shape[1]+17
  seg(im,(x,1010),(x+30,1010),SKY,3)
  path(im,[(x+20,1000),(x+30,1010),(x+20,1020)],SKY,3)
  title(im,self.label,x+47,1010,32,IV,600)
  title(im,'London   /   Dijkstra   /   2,000× slow motion',1886,1010,29,IV,560,'r')
  title(im,'© OpenStreetMap contributors   ·   ODbL 1.0   ·   openstreetmap.org/copyright',39,1054,19,SKY,480)
  title(im,'Median of 21 timed traces per language',1886,1054,20,SKY,490,'r')
  return im
def main():
 movie='movie' in sys.argv
 Path('review').mkdir(exist_ok=True)
 if movie:
  file=OUT/'London-Target-Hunt-Light.mp4'
  proc=subprocess.Popen([imageio_ffmpeg.get_ffmpeg_exe(),'-hide_banner','-loglevel','error','-y','-f','rawvideo','-pix_fmt','bgr24','-s','1920x1080','-r','30','-i','pipe:0','-an','-vf','scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p','-c:v','libx264','-threads','5','-preset','veryfast','-crf','15','-profile:v','high','-level:v','4.1','-pix_fmt','yuv420p','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-g','60','-movflags','+faststart',str(file)],stdin=subprocess.PIPE)
 t=time.monotonic();total=0;info=[]
 for i in range(3):
  scene=Scene(i)
  sample=[0,round(scene.limit*.47),round(scene.limit*.80),scene.limit+50]
  info.append(dict(first_frame=total,total=scene.len,found_frame=[total+math.ceil(x) for x in scene.catch]))
  for f in (range(scene.len) if movie else sample):
   frame=scene.frame(f)
   if movie:
    proc.stdin.write(frame.tobytes())
    if total%90==0:print(total,round(time.monotonic()-t,1),flush=True)
   if f in sample:
    cv2.imwrite('review/light%d-%d.jpg'%(i,sample.index(f)),cv2.resize(frame,(960,540),interpolation=cv2.INTER_AREA),[cv2.IMWRITE_JPEG_QUALITY,97])
   total+=1
 if movie:
  proc.stdin.close();assert proc.wait()==0
  (P/'timeline.json').write_text(json.dumps(info,indent=2))
  print('Frames',total,'length',total/FPS,'file',file.stat().st_size)
if __name__=='__main__':main()


