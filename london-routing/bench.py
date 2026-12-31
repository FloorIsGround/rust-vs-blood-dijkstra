"""Linux. Benchmark full routes. Record per-query completion times after path reconstruction."""
from pathlib import Path
import time,struct,os,sys,json,hashlib,array,statistics,subprocess,tempfile
exe=Path(os.environ.get('ROUTE_BIN',Path.home()/'.cache/london-10000-v1')).resolve()
out=Path('results');out.mkdir(exist_ok=True)
cpu=int(os.environ.get('CPU','3'))
src=Path('data/input.bin').read_bytes()
V,M,N,flag=struct.unpack_from('<4Q',src)
names=['rust','blood']
def sha(data):return hashlib.sha256(data).hexdigest()
def short(q,n,trace):
 return struct.pack('<4Q',V,M,n,trace)+src[32:-8*N]+src[len(src)-8*N+8*q:len(src)-8*N+8*(q+n)]
def execute(name,data):
 cmd=['taskset','-c',str(cpu),'bwrap','--unshare-all','--clearenv','--die-with-parent','--new-session','--proc','/proc','--dev','/dev','--tmpfs','/tmp','--ro-bind','/usr','/usr','--symlink','usr/lib','/lib','--symlink','usr/lib64','/lib64','--ro-bind',str(exe/name),'/main','--','/usr/bin/time','-f','%U %S %M','/main']
 with tempfile.TemporaryFile(dir='/tmp') as f,tempfile.TemporaryFile(dir='/tmp') as g,tempfile.TemporaryFile(dir='/tmp') as err:
  f.write(data);f.seek(0)
  st=time.monotonic()
  p=subprocess.Popen(cmd,stdin=f,stdout=g,stderr=err)
  pid,rc,r=os.wait4(p.pid,0);p.returncode=os.waitstatus_to_exitcode(rc)
  assert p.returncode==0,(name,p.returncode)
  elapsed=time.monotonic()-st
  g.seek(0);err.seek(0)
  user,kernel,peak=err.read().decode().strip().split()
  return g.read(),dict(wall_s=elapsed,cpu_s=float(user)+float(kernel),peak_rss_kib=int(peak))
def read(data,n):
 a=array.array('Q');a.frombytes(data[:32*n])
 assert len(a)==4*n
 t=a[3::4]
 assert all(v>u for u,v in zip(t,t[1:]))
 return a,t
def run():
 assert sys.byteorder=='little' and N==10000
 ref=list(map(int,Path('data/reference-mm.txt').read_text().split()))
 assert len(ref)==N and sha(src)==json.loads(Path('data/meta.json').read_bytes())['input_sha256']
 for name in names:
  data,proc=execute(name,short(0,250,0));a,t=read(data,250)
  assert list(a[::4])==ref[:250]
  print('Warm-up',name,t[-1]/1e9,proc,flush=True)
  assert .005<t[-1]/1e9<proc['wall_s']*1.01
 if 'warm' in sys.argv:return
 meta=dict(affinity_cpu=cpu,model=next(l.split(':')[1].strip() for l in Path('/proc/cpuinfo').read_text().splitlines() if l.startswith('model name')),os=os.uname().release,input_sha256=sha(src),binary_sha256={n:sha((exe/n).read_bytes()) for n in names},trials=[])
 digest=None
 for i in range(10):
  for name in names[::1 if i%2==0 else -1]:
   data,proc=execute(name,src)
   a,t=read(data,N)
   assert list(a[::4])==ref and len(data)==(N*4+a[-3])*8
   routehash=sha(a[0::4].tobytes()+a[1::4].tobytes()+a[2::4].tobytes()+data[N*32:])
   if digest is None:digest=routehash
   assert digest==routehash
   if i==0:(out/(name+'-paths.bin')).write_bytes(data)
   rec=dict(round=i+1,language=name,route_digest=routehash,elapsed_ns=t[-1],settled=sum(a[2::4]),**proc)
   print(i+1,name,round(t[-1]/1e9,4),'s',round(proc['cpu_s'],3),'CPU',proc['peak_rss_kib'],'KiB',flush=True)
   meta['trials'].append(rec)
   (out/(name+'-%02d.ns'%(i+1))).write_bytes(t.tobytes())
   (out/'trials.json').write_text(json.dumps(meta,indent=2))
 for name in names:
  print(name,statistics.median(t['elapsed_ns'] for t in meta['trials'] if t['language']==name)/1e9,flush=True)
if __name__=='__main__':run()
