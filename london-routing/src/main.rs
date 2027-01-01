use std::io::{self, Read, Write};
use std::time::Instant;

#[cfg(target_arch = "x86_64")]
struct Clock {
    start_tsc: u64,
    mult: u64,
}

#[cfg(target_arch = "x86_64")]
impl Clock {
    #[inline(always)]
    fn read_tsc() -> u64 {
        // SAFETY: rdtsc is part of baseline x86-64.
        unsafe { std::arch::x86_64::_rdtsc() }
    }

    fn calibrate() -> u64 {
        let t0 = Instant::now();
        let c0 = Self::read_tsc();
        let mut dt_ns = 0u64;
        while dt_ns < 10_000_000 {
            std::hint::spin_loop();
            dt_ns = t0.elapsed().as_nanos() as u64;
        }
        let c1 = Self::read_tsc();
        let dt_ticks = c1.saturating_sub(c0).max(1);
        (((dt_ns as u128) << 32) / (dt_ticks as u128)) as u64
    }

    fn start(mult: u64) -> Self {
        Self {
            start_tsc: Self::read_tsc(),
            mult,
        }
    }

    #[inline(always)]
    fn elapsed_ns(&self) -> u64 {
        let ticks = Self::read_tsc().saturating_sub(self.start_tsc);
        (((ticks as u128) * (self.mult as u128)) >> 32) as u64
    }
}

#[cfg(not(target_arch = "x86_64"))]
struct Clock {
    begin: Instant,
}

#[cfg(not(target_arch = "x86_64"))]
impl Clock {
    fn calibrate() -> u64 { 0 }
    fn start(_mult: u64) -> Self { Self { begin: Instant::now() } }
    #[inline(always)]
    fn elapsed_ns(&self) -> u64 { self.begin.elapsed().as_nanos() as u64 }
}

#[derive(Clone, Copy)]
struct NodeState {
    cost: u32,
    prev: u32,
}

#[derive(Clone, Copy)]
struct Edge {
    to: u32,
    weight: u32,
}

// 64 bit target. Compact CSR arcs, packed (cost, prev) state, and 0-based 4-ary min-heap.
fn main() {
    let mut bytes = Vec::with_capacity(8388608);
    io::stdin().read_to_end(&mut bytes).unwrap();
    let input: Vec<u64> = bytes.chunks_exact(8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
    drop(bytes);
    let (n, m, queries, trace) = (
        input[0] as usize,
        input[1] as usize,
        input[2] as usize,
        input[3] as usize,
    );
    let first = n + 5;
    let pairs = first + m;
    assert_eq!(input.len(), pairs + queries);

    let ptr: Vec<u32> = input[4..4 + n + 1].iter().map(|&x| x as u32).collect();
    let edges: Vec<Edge> = input[first..first + m]
        .iter()
        .map(|&e| Edge {
            to: (e & 0xffff_ffff) as u32,
            weight: (e >> 32) as u32,
        })
        .collect();
    let query_pairs: Vec<(u32, u32)> = input[pairs..pairs + queries]
        .iter()
        .map(|&p| ((p >> 32) as u32, (p & 0xffff_ffff) as u32))
        .collect();
    drop(input);

    let mut state = vec![NodeState { cost: u32::MAX, prev: u32::MAX }; n];
    let mut heap = vec![u64::MAX; m + 8];
    let mut records = vec![u64::MAX; queries * 4];
    let mut paths = vec![u32::MAX; queries * 384 + n];
    let mut events = vec![[u64::MAX; 2]; if trace == 1 { n } else { 0 }];
    let tsc_mult = Clock::calibrate();
    let mut used = 0usize;
    let mut q = 0usize;
    let mut prev_size = 0usize;
    let clock = Clock::start(tsc_mult);
    while q < queries {
        let (src, dst) = query_pairs[q];
        if q > 0 {
            for s in &mut state {
                s.cost = u32::MAX;
            }
            heap[..prev_size].fill(u64::MAX);
        }
        state[src as usize] = NodeState { cost: 0, prev: src };
        let mut size = 1usize;
        heap[0] = src as u64;
        let mut settled = 0usize;
        while size > 0 {
            let key = heap[0];
            size -= 1;
            let tail = heap[size];
            heap[size] = u64::MAX;
            if size > 0 {
                let mut j = 0usize;
                loop {
                    let c = (j << 2) + 1;
                    if c >= size { break; }
                    let ch = &heap[c..c + 4];
                    let (m01, i01) = if ch[1] < ch[0] { (ch[1], c + 1) } else { (ch[0], c) };
                    let (m23, i23) = if ch[3] < ch[2] { (ch[3], c + 3) } else { (ch[2], c + 2) };
                    let (best_v, best_i) = if m23 < m01 { (m23, i23) } else { (m01, i01) };
                    heap[j] = best_v;
                    j = best_i;
                }
                while j > 0 {
                    let p = (j - 1) >> 2;
                    let pv = heap[p];
                    if pv <= tail { break; }
                    heap[j] = pv;
                    j = p;
                }
                heap[j] = tail;
            }
            let u = (key & 0xffff_ffff) as u32;
            let du = (key >> 32) as u32;
            let su = state[u as usize];
            if su.cost == du {
                if trace == 1 {
                    events[settled] = [
                        ((su.prev as u64) << 32) | (u as u64),
                        clock.elapsed_ns(),
                    ];
                }
                settled += 1;
                if u == dst { break; }
                let start = ptr[u as usize] as usize;
                let end = ptr[u as usize + 1] as usize;
                for &edge in &edges[start..end] {
                    let v = edge.to;
                    let dv = du + edge.weight;
                    let sv = &mut state[v as usize];
                    if dv < sv.cost {
                        sv.cost = dv;
                        sv.prev = u;
                        let val = ((dv as u64) << 32) | (v as u64);
                        let mut k = size;
                        size += 1;
                        while k > 0 {
                            let p = (k - 1) >> 2;
                            let pv = heap[p];
                            if pv <= val { break; }
                            heap[k] = pv;
                            k = p;
                        }
                        heap[k] = val;
                    }
                }
            }
        }
        prev_size = size;
        let dst_cost = state[dst as usize].cost;
        assert_ne!(dst_cost, u32::MAX);
        let mut node = dst;
        while node != src {
            paths[used] = node;
            used += 1;
            node = state[node as usize].prev;
        }
        paths[used] = src;
        used += 1;
        records[q * 4] = dst_cost as u64;
        records[q * 4 + 1] = used as u64;
        records[q * 4 + 2] = settled as u64;
        records[q * 4 + 3] = clock.elapsed_ns();
        q += 1;
    }
    let mut out = Vec::with_capacity((queries * 4 + used + if trace == 1 { n * 2 } else { 0 }) * 8);
    for &v in &records { out.extend_from_slice(&v.to_le_bytes()); }
    for &v in &paths[..used] { out.extend_from_slice(&(v as u64).to_le_bytes()); }
    if trace == 1 {
        for &[a, b] in &events[..records[2] as usize] {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&b.to_le_bytes());
        }
    }
    io::stdout().write_all(&out).unwrap();
}
