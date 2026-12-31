"""Make a simple directed road graph and retain the original road geometry."""
import osmium as o,math,os,json,random,hashlib,collections,struct
from pathlib import Path
import numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import connected_components
os.chdir(Path(__file__).parent)
P=Path('data/london.osm.pbf')
W,S,E,N=-.2,51.471,-.05,51.551
seed=314159
roads='motorway trunk primary secondary tertiary unclassified residential living_street'.split()
types=roads+[x+'_link' for x in roads[:5]]
def xy(lon,lat):return ((lon+.125)*111195.08*math.cos(math.radians(51.511)),(51.511-lat)*111195.08)
def mm(a,b):
    l1,t1=pos[a]; l2,t2=pos[b]
    k=math.pi/180
    h=math.sin((t1-t2)*k/2)**2+math.cos(t1*k)*math.cos(t2*k)*math.sin((l1-l2)*k/2)**2
    return 12742017600*math.asin(math.sqrt(h))
ways=[];pos={};freq=collections.Counter();geom=[]
fp=o.FileProcessor(P).with_locations().with_filter(o.filter.EntityFilter(o.osm.WAY)).with_filter(o.filter.TagFilter(*[('highway',v) for v in types]))
for w in fp:
    t=w.tags
    access=next((t.get(k) for k in ('motorcar','motor_vehicle','vehicle','access') if t.get(k)),None)
    if access not in (None,'yes','permissive','designated','official','public'):continue
    h=t['highway']
    if t.get('area')=='yes' or t.get('construction') or t.get('proposed'):continue
    one=t.get('oneway:motorcar') or t.get('oneway:motor_vehicle') or t.get('oneway')
    if one in ('reversible','alternating'):continue
    direction=-1 if one in ('-1','reverse') else 1 if one in ('yes','true','1') or (not one and (t.get('junction')=='roundabout' or h=='motorway')) else 0
    run=[]
    def save():
        if len(run)>1:
            ns=run[::-1] if direction==-1 else list(run)
            ways.append((ns,abs(direction),w.id,h,t.get('name','')))
            freq.update(ns);freq.update([ns[0],ns[-1]])
    for n in w.nodes:
        if n.location.valid() and W<=n.lon<=E and S<=n.lat<=N:
            pos[n.ref]=(n.lon,n.lat);run.append(n.ref)
        elif run:save();run=[]
    save()
print('OSM ways',len(ways),'nodes',len(freq),flush=True)
edges={}
for ns,d,way,h,name in ways:
    i=0;total=0
    for j in range(1,len(ns)):
        total+=mm(ns[j-1],ns[j])
        if freq[ns[j]]<2:continue
        a,b=ns[i],ns[j]
        if a!=b and total>0:
            for u,v,g in [(a,b,ns[i:j+1])]+([] if d else [(b,a,ns[i:j+1][::-1])]):
                length=max(1,round(total))
                if (u,v) not in edges or length<edges[u,v][0]:
                    edges[u,v]=(length,way,h,name,g)
        total=0;i=j
nodes=sorted(set(n for pair in edges for n in pair))
ids={n:i for i,n in enumerate(nodes)}
ab=np.array([[ids[u],ids[v]] for u,v in edges])
graph=csr_matrix((np.ones(len(ab)),(ab[:,0],ab[:,1])),shape=(len(ids),len(ids)))
_,lab=connected_components(graph,directed=True,connection='strong')
big=np.argmax(np.bincount(lab))
nodes=[n for i,n in enumerate(nodes) if lab[i]==big]
ids={n:i for i,n in enumerate(nodes)};V=len(ids)
assert V<65536
arcs=sorted((ids[u],ids[v],*e) for (u,v),e in edges.items() if u in ids and v in ids)
M=len(arcs)
ptr=[0]*(V+1);packed=[]
for u,v,d,*_ in arcs:
    assert d<2**32
    ptr[u+1]+=1;packed.append((d<<32)|v)
for i in range(V):ptr[i+1]+=ptr[i]
rng=random.Random(seed);pairs=[];seen=set()
while len(pairs)<10000:
    a,b=rng.randrange(V),rng.randrange(V)
    if a!=b and (a,b) not in seen:
        pairs.append((a,b));seen.add((a,b))
A=np.array([V,M,len(pairs),0]+ptr+packed+[(a<<32)|b for a,b in pairs],dtype='<u8')
A.tofile('data/input.bin')
meta=dict(source='https://download.geofabrik.de/europe/united-kingdom/england/greater-london/greater-london-261230.osm.pbf',timestamp=o.io.Reader(str(P)).header().get('osmosis_replication_timestamp'),bounds=[W,S,E,N],pbf_sha256=hashlib.sha256(P.read_bytes()).hexdigest(),n=V,m=M,seed=seed,input_sha256=hashlib.sha256(A.tobytes()).hexdigest(),original=len(lab))
print(meta,flush=True)
Path('data/meta.json').write_text(json.dumps(meta,indent=2))
Path('data/map.json').write_text(json.dumps(dict(nodes=[[n,*pos[n]] for n in nodes],edges=[[u,v,d,id,h,name,[[round(x,2),round(y,2)] for x,y in [xy(*pos[n]) for n in g]]] for u,v,d,id,h,name,g in arcs],pairs=pairs),separators=(',',':')))
