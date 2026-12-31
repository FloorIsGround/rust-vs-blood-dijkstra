"""Validate all selected trace records and their predecessor trees against SciPy."""
from pathlib import Path
import os, json, hashlib, numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import dijkstra
os.chdir(Path(__file__).resolve().parent)
p=Path('data')
J=json.loads((p/'captures.json').read_bytes())
D=json.loads(Path('../data/map.json').read_bytes())
edges=D['edges'];node=D['nodes'];n=len(node)
a,b,c=np.array([x[:3] for x in edges],np.int64).T
G=csr_matrix((c,(a,b)),shape=(n,n))
arc={(u,v):i for i,(u,v,*_) in enumerate(edges)}
assert len(J['runs'])==3*2*21
checks=[]
for i,info in enumerate(J['selected'],1):
 s,t=info['source'],info['target']
 reference=dijkstra(G,directed=True,indices=s)
 ids=np.lexsort((np.arange(n),reference))
 count=int(np.nonzero(ids==t)[0][0])+1
 expected=ids[:count].tolist()
 summary={'id':i,'start':info['start'],'finish':info['goal'],'distance_mm':int(reference[t]),'settled':count,'from_osm':node[s][0],'to_osm':node[t][0]}
 for name in ['rust','blood']:
  content=(p/f'{i}-{name}.bin').read_bytes()
  assert hashlib.sha256(content).hexdigest()==info[name]['sha256']
  h=np.frombuffer(content,'<u8')
  d,k,r,ns=map(int,h[:4])
  trace=h[4+k:].reshape(-1,2)
  assert d==reference[t] and count==r==len(trace)
  assert np.all(trace[1:,1]>=trace[:-1,1]) and trace[-1,1]<=ns
  path=h[4:4+k].tolist()[::-1]
  parents=(trace[:,0]>>32).tolist()
  order=(trace[:,0]&4294967295).tolist()
  assert order==expected and parents[0]==s
  prev=dict(zip(order,parents))
  for v in order[1:]:
   u=prev[v]
   assert reference[u]+edges[arc[u,v]][2]==reference[v]
  assert path[0]==s and path[-1]==t and all(prev[v]==u for u,v in zip(path,path[1:]))
  assert sum(edges[arc[u,v]][2] for u,v in zip(path,path[1:]))==d
  digest=hashlib.sha256(h[:3].tobytes()+h[4:4+k].tobytes()+trace[:,0].tobytes()).hexdigest()
  times=sorted(m['ns'] for m in J['runs'] if m['scene']==i and m['language']==name and m['signature']==digest)
  assert len(times)==21 and ns==times[10]
  summary[name+'_ms']=ns/1e6
  summary[name+'_first_node_ms']=round(int(trace[0,1])/1e6,6)
  summary[name+'_arrival_ms']=round(int(trace[-1,1])/1e6,6)
 checks.append(summary)
 print(i,info['start'],d,r,summary['rust_ms'],summary['blood_ms'])
(p/'verified.json').write_text(json.dumps(checks,indent=2))
