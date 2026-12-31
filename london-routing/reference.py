"""Independent SciPy implementation. Rebuild the directed sparse graph from map.json."""
import numpy as np,json,collections,time
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import dijkstra
from pathlib import Path
t=time.time()
D=json.loads(Path('data/map.json').read_bytes())
a,b,c=np.array([e[:3] for e in D['edges']]).T
p=np.array(D['pairs']);n=len(D['nodes'])
G=csr_matrix((c,(a,b)),shape=(n,n))
assert G.nnz==len(c) and len(set(map(tuple,p)))==10000
by=collections.defaultdict(list)
for i,(u,v) in enumerate(p):by[u].append((i,v))
dist=np.full(len(p),-1,dtype=np.int64)
keys=sorted(by)
for j in range(0,len(keys),32):
 batch=keys[j:j+32]
 rows=dijkstra(G,directed=True,indices=batch)
 for u,row in zip(batch,rows):
  for i,v in by[u]:dist[i]=int(row[v])
 if j%1024==0:print(j,len(keys),round(time.time()-t,1),flush=True)
assert (dist>0).all()
np.savetxt('data/reference-mm.txt',dist,fmt='%d')
print('Reference complete',len(dist),min(dist),max(dist),np.median(dist),time.time()-t)
