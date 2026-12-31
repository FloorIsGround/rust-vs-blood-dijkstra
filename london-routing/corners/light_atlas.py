"""Rasterize our own vector map. All features come from the same local OSM extract."""
import numpy as np,cv2,json,math,os,collections
from pathlib import Path
cv2.setNumThreads(1)
file=Path('corners');file.mkdir(parents=True,exist_ok=True)
s=.30; w,h=round(14400*s),round(12000*s)
def c(hex): return tuple(bytes.fromhex(hex)[::-1])
picture=np.zeros((h,w,3),np.uint8);picture[:]=c('f8f5ee')
def xy(x,y):return round(w/2+(x+.125)*111195.08*math.cos(math.radians(51.511))*s),round(h/2+(51.511-y)*111195.08*s)
land={'building':'e7e3d9','green':'bbdebb','water':'82cbed'}
shapes=collections.defaultdict(list)
with open('data/areas.ndjson',encoding='utf8') as f:
 for l in f:
  kind,rings=json.loads(l)
  polys=[np.array([xy(a,b) for a,b in ring],np.int32) for ring in rings]
  if kind=='building': cv2.fillPoly(picture,polys,c(land[kind]),lineType=cv2.LINE_AA)
  else:shapes[kind].append(polys)
for kind in ['green','water']:
 for polys in shapes[kind]:
  cv2.fillPoly(picture,polys,c(land[kind]),lineType=cv2.LINE_AA)
  if kind=='water':cv2.polylines(picture,polys,True,c('57b3d9'),2,cv2.LINE_AA)
D=json.loads(Path('data/map.json').read_bytes())
roads=collections.defaultdict(list)
seen=set()
for u,v,d,i,kind,name,g in D['edges']:
 if (v,u,i) in seen:continue
 seen.add((u,v,i))
 pts=np.round(np.array(g)*s+np.array([w/2,h/2])).astype(np.int32)
 r=2 if kind.split('_')[0] in ('primary','trunk','motorway') else (1 if kind.split('_')[0] in ('secondary','tertiary') else 0)
 roads[r].append(pts)
for b in range(3):
 cv2.polylines(picture,roads[b],False,c('c0bfb9'),[5,8,10][b],cv2.LINE_AA)
for b in range(3):
 cv2.polylines(picture,roads[b],False,c(['fafaf8','fffffe','ffffff'][b]),[3,5,7][b],cv2.LINE_AA)
cv2.imwrite(str(file/'daylight.png'),picture,[cv2.IMWRITE_PNG_COMPRESSION,4])
cv2.imwrite('corners/review/daylight.jpg',cv2.resize(picture,(1008,840),interpolation=cv2.INTER_AREA))
print('atlas',w,h,len(seen))
