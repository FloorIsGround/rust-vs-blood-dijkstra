"""Validate final decoded frames against all six recorded target timestamps."""
from pathlib import Path
import cv2,json,os,math,csv,numpy as np,hashlib,zipfile
os.chdir(Path(__file__).resolve().parent)
Path('review').mkdir(exist_ok=True)
data=Path('data');out=Path('../../outputs')
m=json.loads((data/'captures.json').read_bytes())
timeline=json.loads((data/'timeline.json').read_bytes())
with (data/'timings.csv').open('w',newline='',encoding='utf8') as f:
 writer=csv.DictWriter(f,fieldnames=list(m['runs'][0]));writer.writeheader();writer.writerows(m['runs'])
geo=json.loads(Path('../data/map.json').read_bytes())
configs=[(.095,-175,-70),(.105,760,310),(.093,130,0)]
mov=out/'London-Target-Hunt-Light.mp4'
cap=cv2.VideoCapture(str(mov))
assert cap.isOpened()
assert cap.get(cv2.CAP_PROP_FRAME_WIDTH)==1920 and cap.get(cv2.CAP_PROP_FRAME_HEIGHT)==1080
assert cap.get(cv2.CAP_PROP_FPS)==30
n=int(cap.get(cv2.CAP_PROP_FRAME_COUNT))
assert n==sum(j['total'] for j in timeline)
track=[];frame=0;cv2.setNumThreads(2)
for i,shot in enumerate(timeline):
 s,dx,dy=configs[i]
 _,lon,lat=geo['nodes'][m['selected'][i]['target']]
 x=round(479+((lon+.125)*111195.08*math.cos(math.radians(51.511))-dx)*s)
 y=round(110+431+((51.511-lat)*111195.08-dy)*s)+(66 if i!=1 else -66)
 found=[None,None];times=[]
 for name in ('rust','blood'):
  vals=np.fromfile(data/f'{i+1}-{name}.bin','<u8')
  times.append(frame+math.ceil(int(vals[-1])*2000*30/1e9))
 assert times==shot['found_frame']
 for l in range(shot['total']):
  ok,im=cap.read();assert ok and im.shape==(1080,1920,3)
  if i==0 and l==100:cv2.imwrite(str(out/'London-Target-Light-Preview.jpg'),im,[cv2.IMWRITE_JPEG_QUALITY,96])
  for j,col in enumerate([x,x+962]):
   patch=im[y-18:y+18,col-70:col+70]
   g=cv2.inRange(patch,(138,190,42),(225,255,159))
   hit=cv2.countNonZero(g)>1400
   if hit and found[j] is None:found[j]=frame
   assert hit==(frame>=times[j]),(i,j,frame,found,times)
  if l==shot['total']-20:cv2.imwrite(f'review/scene{i+1}.jpg',cv2.resize(im,(960,540),interpolation=cv2.INTER_AREA))
  frame+=1
 assert found==times
 track.append(found)
cap.release()
print('Target frames verified',track,'total frames',n,'seconds',n/30)
(data/'audit.json').write_text(json.dumps(dict(mp4_sha256=hashlib.sha256(mov.read_bytes()).hexdigest(),frames=n,target_frames=track,fps=30),indent=2))
paths=['bench.py','src/main.blood','src/main.rs','src/package.blood','data/input.bin','data/map.json','data/meta.json','results/trials.json','film/public/race/inter.woff2','film/public/race/inter-LICENSE','corners/daylight.png']
paths+=['corners/'+k for k in ['run.py','verify.py','daylight.py','light_atlas.py','audit_light.py','README.md']]
paths+=['corners/'+k.as_posix() for k in Path('data').iterdir() if k.is_file()]
z=out/'London-Target-Tests-Light.zip'
with zipfile.ZipFile(z,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=4) as bundle:
 for path in paths:bundle.write(Path('..')/path,'london-routing/'+path)
with zipfile.ZipFile(z) as bundle:assert bundle.testzip() is None
print('Verified archive',z.stat().st_size)
