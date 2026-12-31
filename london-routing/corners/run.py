"""Use the original two London programs. Log every settled vertex, stop on the target."""
import os,sys,array,hashlib,json,statistics,struct
from pathlib import Path
run=Path(__file__).resolve().parent
os.chdir(run.parent);sys.path.insert(0,str(run.parent))
from bench import execute,sha,src,names,exe,V,M,N
scenes=[
    (1445,290,'Priory Road','Trafalgar Square'),
    (7125,3905,'Studholme Street','St Paul’s'),
    (1200,286,'Richmond Road','Westminster Bridge')
]
out=run/'data';out.mkdir(exist_ok=True)
old=json.loads(Path('results/trials.json').read_bytes())
for n in names:
 assert old['binary_sha256'][n]==sha((exe/n).read_bytes())
assert old['input_sha256']==sha(src)
records=[]
def one(i,name):
 u,v,_,_=scenes[i]
 payload=struct.pack('<4Q',V,M,1,1)+src[32:-8*N]+struct.pack('<Q',(u<<32)|v)
 outbytes,proc=execute(name,payload)
 a=array.array('Q');a.frombytes(outbytes)
 d,k,count,ns=a[:4]
 assert len(a)==4+k+count*2 and a[4]==v and a[3+k]==u
 assert a[-2]&4294967295==v and a[-1]<=ns
 sig=sha(a[:3].tobytes()+a[4:4+k].tobytes()+a[4+k::2].tobytes())
 return ns,d,count,sig,outbytes
if __name__=='__main__':
 print('Warm-up',flush=True)
 for n in names: one(0,n)
 samples={(s,n):[] for s in range(3) for n in names}
 for r in range(21):
  for j in range(3):
   i=(j+r)%3
   for n in names[::1 if (i+r)%2==0 else -1]:
    ns,d,count,sig,buf=one(i,n)
    records.append(dict(scene=i+1,iteration=r+1,language=n,ns=ns,distance_mm=d,settled=count,signature=sig))
    samples[i,n].append((ns,r+1,buf))
  if r%5==0:print('Rep',r+1,flush=True)
 sel=[]
 for i,(u,v,start,goal) in enumerate(scenes):
  assert len({x['signature'] for x in records if x['scene']==i+1})==1
  meta=dict(source=u,target=v,start=start,goal=goal)
  for n in names:
   order=sorted(samples[i,n])
   ns,r,buf=order[10]
   (out/f'{i+1}-{n}.bin').write_bytes(buf)
   meta[n]=dict(ns=ns,run=r,sha256=sha(buf))
   print(i+1,n,ns/1e6,'ms',r,'range',order[0][0],order[-1][0],flush=True)
  sel.append(meta)
 (out/'captures.json').write_text(json.dumps(dict(inputs=old['input_sha256'],binaries=old['binary_sha256'],selected=sel,runs=records),indent=2))
