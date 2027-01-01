use std::io::{self, Read, Write};
use std::time::Instant;

// 64 bit target. Packed CSR arcs and 0-based 4-ary min-heap with bottom-up sift-down, ordered by (cost, node).
fn main() {
    let mut bytes = Vec::with_capacity(8388608);
    io::stdin().read_to_end(&mut bytes).unwrap();
    let input: Vec<usize> = bytes.chunks_exact(8)
        .map(|b|usize::from_le_bytes(b.try_into().unwrap())).collect();
    let (n,m,queries,trace)=(input[0], input[1], input[2], input[3]);
    let first=n+5;
    let pairs=first+m;
    assert_eq!(input.len(),pairs+queries);
    let mut cost=vec![4294967295usize;n];
    let mut prev=vec![usize::MAX;n];
    let mut heap=vec![usize::MAX;m+8];
    let mut records=vec![usize::MAX;queries*4];
    let mut paths=vec![usize::MAX;queries*384+n];
    let mut events=vec![usize::MAX;if trace==1 { n*2 } else { 0 }];
    let mut used=0;
    let mut q=0;
    let mut prev_size=0usize;
    let begin=Instant::now();
    while q < queries {
        let pair=input[pairs+q];
        let src=pair>>32;
        let dst=pair&4294967295;
        if q>0 {
            let mut i=0;
            while i<n { cost[i]=4294967295; i+=1; }
            heap[..prev_size].fill(usize::MAX);
        }
        cost[src]=0;
        prev[src]=src;
        let mut size=1usize;
        heap[0]=src;
        let mut settled=0;
        while size>0 {
            let key=heap[0];
            size-=1;
            let tail=heap[size];
            heap[size]=usize::MAX;
            if size>0 {
                let mut j=0usize;
                loop {
                    let c=(j<<2)+1;
                    if c>=size { break; }
                    let ch=&heap[c..c+4];
                    let (m01, i01) = if ch[1] < ch[0] { (ch[1], c + 1) } else { (ch[0], c) };
                    let (m23, i23) = if ch[3] < ch[2] { (ch[3], c + 3) } else { (ch[2], c + 2) };
                    let (best_v, best_i) = if m23 < m01 { (m23, i23) } else { (m01, i01) };
                    heap[j]=best_v;
                    j=best_i;
                }
                while j>0 {
                    let p=(j-1)>>2;
                    let pv=heap[p];
                    if pv<=tail { break; }
                    heap[j]=pv;
                    j=p;
                }
                heap[j]=tail;
            }
            let u=key&4294967295;
            let du=key>>32;
            if cost[u]==du {
                if trace==1 {
                    events[settled*2]=(prev[u]<<32)|u;
                    events[settled*2+1]=begin.elapsed().as_nanos() as usize;
                }
                settled+=1;
                if u==dst {break;}
                let mut e=input[4+u];
                let end=input[5+u];
                while e<end {
                    let edge=input[first+e];
                    let v=edge&4294967295;
                    let dv=du+(edge>>32);
                    if dv<cost[v] {
                        cost[v]=dv;
                        prev[v]=u;
                        let val=(dv<<32)|v;
                        let mut k=size;
                        size+=1;
                        while k>0 {
                            let p=(k-1)>>2;
                            let pv=heap[p];
                            if pv<=val { break; }
                            heap[k]=pv;
                            k=p;
                        }
                        heap[k]=val;
                    }
                    e+=1;
                }
            }
        }
        prev_size=size;
        assert_ne!(cost[dst],4294967295);
        let mut node=dst;
        while node!=src {
            paths[used]=node;
            used+=1;
            node=prev[node];
        }
        paths[used]=src;
        used+=1;
        records[q*4]=cost[dst];
        records[q*4+1]=used;
        records[q*4+2]=settled;
        records[q*4+3]=begin.elapsed().as_nanos() as usize;
        q+=1;
    }
    let mut out=Vec::with_capacity((queries*4+used+n*2)*8);
    for v in records.iter().chain(&paths[..used]) {out.extend_from_slice(&v.to_le_bytes());}
    if trace==1 {
        for v in &events[..records[2]*2] {out.extend_from_slice(&v.to_le_bytes());}
    }
    io::stdout().write_all(&out).unwrap();
}
