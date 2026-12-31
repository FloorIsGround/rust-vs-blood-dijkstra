import osmium as o
from shapely import from_wkb,box
import json
factory=o.geom.WKBFactory()
bounds=box(-.218,51.457,-.032,51.565)
counts={}
fl=open('data/areas.ndjson','w',encoding='utf8')
def store(kind,shape):
    if shape.is_empty:return
    if shape.geom_type=='Polygon':
        if shape.area < 0.000000005:return
        fl.write(json.dumps([kind,[list(s.coords) for s in (shape.exterior,*shape.interiors)]],separators=(',',':'))+'\n')
        counts[kind]=counts.get(kind,0)+1
    elif hasattr(shape,'geoms'):
        for p in shape.geoms:store(kind,p)
fp=o.FileProcessor('data/london.osm.pbf').with_locations().with_areas().with_filter(o.filter.EntityFilter(o.osm.AREA)).with_filter(o.filter.KeyFilter('natural','landuse','leisure','water','waterway','building'))
for obj in fp:
    t=obj.tags
    if t.get('natural')=='water' or t.get('waterway')=='riverbank' or t.get('water') in ('river','lake','canal','reservoir','pond'):kind='water'
    elif t.get('leisure') in ('park','garden','pitch','nature_reserve','common','recreation_ground') or t.get('landuse') in ('forest','grass','recreation_ground','cemetery','meadow') or t.get('natural') in ('wood','heath','grassland'):kind='green'
    elif t.get('building'):kind='building'
    else:continue
    try:
        n=next(iter(next(iter(obj.outer_rings()))))
        if kind=='building' and not (-.219<n.lon<-.031 and 51.456<n.lat<51.566):continue
        g=from_wkb(factory.create_multipolygon(obj))
        if not bounds.intersects(g):continue
        if not g.is_valid:g=g.buffer(0)
        store(kind,bounds.intersection(g).simplify(0.000009 if kind=='building' else .000004))
    except (RuntimeError,ValueError,StopIteration):continue
print(counts)
fl.close()
