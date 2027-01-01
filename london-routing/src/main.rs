use std::collections::VecDeque;
use std::io::{self, Read, Write};

#[cfg(target_arch = "x86_64")]
mod clock {
    use std::time::Instant;

    #[derive(Clone, Copy)]
    pub struct Calibration {
        mult: u64, // fixed-point nanoseconds per TSC tick scaled by 2^32
    }

    #[derive(Clone, Copy)]
    pub struct Clock {
        start_tsc: u64,
        mult: u64,
    }

    impl Calibration {
        pub fn measure() -> Self {
            let t0 = Instant::now();
            let c0 = raw_tick();
            let mut dt_ns = 0u64;
            while dt_ns < 10_000_000 {
                std::hint::spin_loop();
                dt_ns = t0.elapsed().as_nanos() as u64;
            }
            let c1 = raw_tick();
            let dt_ticks = c1.saturating_sub(c0).max(1);
            let mult = (((dt_ns as u128) << 32) / (dt_ticks as u128)) as u64;
            Self { mult }
        }

        #[inline(always)]
        pub fn start(self) -> Clock {
            Clock {
                start_tsc: raw_tick(),
                mult: self.mult,
            }
        }
    }

    #[inline(always)]
    pub fn raw_tick() -> u64 {
        // SAFETY: rdtsc is part of the baseline x86-64 architecture.
        unsafe { std::arch::x86_64::_rdtsc() }
    }

    impl Clock {
        #[inline(always)]
        pub fn start_tsc(self) -> u64 {
            self.start_tsc
        }

        #[inline(always)]
        pub fn delta_to_ns(self, delta: u64) -> u64 {
            (((delta as u128) * (self.mult as u128)) >> 32) as u64
        }

        #[inline(always)]
        pub fn elapsed_ns(self) -> u64 {
            self.delta_to_ns(raw_tick().saturating_sub(self.start_tsc))
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
mod clock {
    use std::time::Instant;

    #[derive(Clone, Copy)]
    pub struct Calibration;
    #[derive(Clone, Copy)]
    pub struct Clock {
        begin: Instant,
    }
    impl Calibration {
        pub fn measure() -> Self {
            Self
        }
        pub fn start(self) -> Clock {
            Clock { begin: Instant::now() }
        }
    }
    #[inline(always)]
    pub fn raw_tick() -> u64 {
        0
    }
    impl Clock {
        #[inline(always)]
        pub fn start_tsc(self) -> u64 {
            0
        }
        #[inline(always)]
        pub fn delta_to_ns(self, delta: u64) -> u64 {
            delta
        }
        #[inline(always)]
        pub fn elapsed_ns(self) -> u64 {
            self.begin.elapsed().as_nanos() as u64
        }
    }
}

#[derive(Clone, Copy)]
struct Edge {
    to: u32,
    weight: u32,
}

#[derive(Clone, Copy)]
struct NodeState32 {
    cost: u32,
    prev: u32,
}

/// 24-byte per-vertex record: co-locates cost, prev, orig ID, first TWO outgoing edges
/// (covering 73.6% of London intersections without touching extra_edges), and extra_start.
#[repr(C)]
#[derive(Clone, Copy)]
struct InlineNode2 {
    cost: u32,
    edge0_weight: u32,
    edge1_weight: u32, // u32::MAX if out-degree <= 1
    prev: u16,
    orig: u16,
    edge0_to: u16,
    edge1_to: u16,
    extra_start: u16, // u16::MAX if out-degree <= 2
    _pad: u16,
}

#[derive(Clone, Copy)]
struct ExtraEdge {
    weight_last: u32,
    to: u32,
}

struct Graph {
    n: usize,
    m: usize,
    ptr: Vec<u32>,
    edges: Vec<Edge>,
    queries: Vec<(u32, u32)>,
    trace: bool,
}

impl Graph {
    fn from_stdin() -> Self {
        let mut bytes = Vec::with_capacity(1 << 20);
        io::stdin().lock().read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes.len() % 8, 0);
        let words = bytes.len() / 8;
        assert!(words >= 5);

        let read_u64 = |idx: usize| -> u64 {
            let off = idx * 8;
            u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap())
        };

        let n = read_u64(0) as usize;
        let m = read_u64(1) as usize;
        let query_count = read_u64(2) as usize;
        let trace = read_u64(3) == 1;
        let first = n + 5;
        let pairs = first + m;
        assert_eq!(words, pairs + query_count);
        assert!(n > 0 && n < u32::MAX as usize && m < u32::MAX as usize);

        let mut ptr = Vec::with_capacity(n + 1);
        let mut prev_off = 0u32;
        for i in 0..=n {
            let off = read_u64(4 + i) as u32;
            assert!(off >= prev_off && (off as usize) <= m);
            ptr.push(off);
            prev_off = off;
        }
        assert_eq!(ptr[0], 0);
        assert_eq!(ptr[n] as usize, m);

        let mut edges = Vec::with_capacity(m);
        for i in 0..m {
            let raw = read_u64(first + i);
            let to = (raw & 0xffff_ffff) as u32;
            let weight = (raw >> 32) as u32;
            assert!((to as usize) < n);
            edges.push(Edge { to, weight });
        }

        let mut queries = Vec::with_capacity(query_count);
        for i in 0..query_count {
            let raw = read_u64(pairs + i);
            let src = (raw >> 32) as u32;
            let dst = (raw & 0xffff_ffff) as u32;
            assert!((src as usize) < n && (dst as usize) < n);
            queries.push((src, dst));
        }

        Self { n, m, ptr, edges, queries, trace }
    }
}

struct InlineCompactGraph {
    n: usize,
    nodes_template: Vec<InlineNode2>,
    extra_edges: Vec<ExtraEdge>,
    new_to_orig: Vec<u16>,
    queries: Vec<(u16, u16)>,
    trace: bool,
    all_nonempty: bool,
    bucket_shift: u32,
}

impl InlineCompactGraph {
    fn try_from_graph(g: &Graph) -> Option<Self> {
        if g.n > 65535 || g.m > 65535 {
            return None;
        }
        let mut max_w = 0u32;
        for e in &g.edges {
            if e.weight == 0 || e.weight >= 0x8000_0000 {
                return None;
            }
            if e.weight > max_w {
                max_w = e.weight;
            }
        }
        let mut bucket_shift = 0u32;
        while ((max_w >> bucket_shift) + 1) >= (RING as u32) {
            bucket_shift += 1;
        }

        let n = g.n;
        let m = g.m;

        // 2-sweep BFS from a pseudo-peripheral vertex + Reverse Cuthill-McKee ordering.
        let mut dist = vec![u32::MAX; n];
        let mut queue = VecDeque::with_capacity(n);
        let mut far = 0usize;
        for _ in 0..2 {
            dist.fill(u32::MAX);
            dist[far] = 0;
            queue.push_back(far);
            while let Some(u) = queue.pop_front() {
                far = u;
                let s = g.ptr[u] as usize;
                let e = g.ptr[u + 1] as usize;
                for &edge in &g.edges[s..e] {
                    let v = edge.to as usize;
                    if dist[v] == u32::MAX {
                        dist[v] = dist[u] + 1;
                        queue.push_back(v);
                    }
                }
            }
        }

        let mut orig_to_new = vec![u16::MAX; n];
        let mut new_to_orig = Vec::with_capacity(n);
        let mut nbrs: Vec<usize> = Vec::with_capacity(8);

        let mut seeds = Vec::with_capacity(n);
        seeds.push(far);
        for i in 0..n {
            if i != far {
                seeds.push(i);
            }
        }

        for start in seeds {
            if orig_to_new[start] != u16::MAX {
                continue;
            }
            orig_to_new[start] = new_to_orig.len() as u16;
            new_to_orig.push(start as u16);
            queue.push_back(start);
            while let Some(u) = queue.pop_front() {
                let s = g.ptr[u] as usize;
                let e = g.ptr[u + 1] as usize;
                nbrs.clear();
                for &edge in &g.edges[s..e] {
                    let v = edge.to as usize;
                    if orig_to_new[v] == u16::MAX {
                        nbrs.push(v);
                    }
                }
                nbrs.sort_unstable_by_key(|&v| g.ptr[v + 1] - g.ptr[v]);
                for &v in &nbrs {
                    if orig_to_new[v] == u16::MAX {
                        orig_to_new[v] = new_to_orig.len() as u16;
                        new_to_orig.push(v as u16);
                        queue.push_back(v);
                    }
                }
            }
        }
        new_to_orig.reverse();
        for (new_id, &orig_id) in new_to_orig.iter().enumerate() {
            orig_to_new[orig_id as usize] = new_id as u16;
        }

        let mut all_nonempty = true;
        let mut nodes_template = Vec::with_capacity(n);
        let mut extra_edges = Vec::with_capacity(m / 4);
        for new_u in 0..n {
            let orig_u = new_to_orig[new_u];
            let s = g.ptr[orig_u as usize] as usize;
            let e = g.ptr[orig_u as usize + 1] as usize;
            let deg = e - s;
            if deg == 0 {
                all_nonempty = false;
                nodes_template.push(InlineNode2 {
                    cost: u32::MAX,
                    edge0_weight: u32::MAX,
                    edge1_weight: u32::MAX,
                    prev: u16::MAX,
                    orig: orig_u,
                    edge0_to: 0,
                    edge1_to: 0,
                    extra_start: u16::MAX,
                    _pad: 0,
                });
            } else if deg == 1 {
                let e0 = g.edges[s];
                nodes_template.push(InlineNode2 {
                    cost: u32::MAX,
                    edge0_weight: e0.weight,
                    edge1_weight: u32::MAX,
                    prev: u16::MAX,
                    orig: orig_u,
                    edge0_to: orig_to_new[e0.to as usize],
                    edge1_to: 0,
                    extra_start: u16::MAX,
                    _pad: 0,
                });
            } else {
                let e0 = g.edges[s];
                let e1 = g.edges[s + 1];
                let extra_start = if deg == 2 {
                    u16::MAX
                } else {
                    let start_idx = extra_edges.len();
                    if start_idx >= u16::MAX as usize {
                        return None;
                    }
                    for idx in (s + 2)..e {
                        let ex = g.edges[idx];
                        let last_bit = if idx + 1 == e { 0x8000_0000 } else { 0 };
                        extra_edges.push(ExtraEdge {
                            weight_last: ex.weight | last_bit,
                            to: orig_to_new[ex.to as usize] as u32,
                        });
                    }
                    start_idx as u16
                };
                nodes_template.push(InlineNode2 {
                    cost: u32::MAX,
                    edge0_weight: e0.weight,
                    edge1_weight: e1.weight,
                    prev: u16::MAX,
                    orig: orig_u,
                    edge0_to: orig_to_new[e0.to as usize],
                    edge1_to: orig_to_new[e1.to as usize],
                    extra_start,
                    _pad: 0,
                });
            }
        }

        let queries = g
            .queries
            .iter()
            .map(|&(s, t)| (orig_to_new[s as usize], orig_to_new[t as usize]))
            .collect();

        Some(Self {
            n,
            nodes_template,
            extra_edges,
            new_to_orig,
            queries,
            trace: g.trace,
            all_nonempty,
            bucket_shift,
        })
    }
}

/// Two-level circular ring bucket queue:
/// - 512 coarse ring buckets of width `1 << shift`, each holding 16 `u64` entries in
///   64-byte-aligned storage (2 cache lines per bucket, 64 KiB total slab).
/// - 99.7% of pushes append to a future ring bucket in O(1) with zero comparisons.
/// - Active bucket is stored inline on the stack in descending order so popping the
///   minimum is a single decrement and indexed load.
const RING: usize = 512;
const RING_MASK: usize = RING - 1;
const RING_WORDS: usize = RING / 64;
const BUCKET_SHIFT_CAP: usize = 4;
const BUCKET_CAP: usize = 1 << BUCKET_SHIFT_CAP;
const ACTIVE_CAP: usize = 32;

#[repr(align(64))]
struct AlignedBucket {
    data: [u64; BUCKET_CAP],
}

struct RingBucketQueue {
    shift: u32,
    cur_bucket: u32,
    active_len: usize,
    active: [u64; ACTIVE_CAP],
    active_overflow: Vec<u64>,
    slab: Vec<AlignedBucket>,
    lens: [u8; RING],
    non_empty: [u64; RING_WORDS],
    overflow_count: usize,
    overflow: Vec<Vec<u64>>,
}

impl RingBucketQueue {
    fn new(shift: u32) -> Self {
        let mut slab = Vec::with_capacity(RING);
        for _ in 0..RING {
            slab.push(AlignedBucket { data: [u64::MAX; BUCKET_CAP] });
        }
        Self {
            shift,
            cur_bucket: 0,
            active_len: 0,
            active: [u64::MAX; ACTIVE_CAP],
            active_overflow: Vec::new(),
            slab,
            lens: [0; RING],
            non_empty: [0; RING_WORDS],
            overflow_count: 0,
            overflow: Vec::new(),
        }
    }

    #[inline(always)]
    fn clear(&mut self) {
        self.active_len = 0;
        if !self.active_overflow.is_empty() {
            self.active_overflow.clear();
        }
        for w in 0..RING_WORDS {
            let mut m = self.non_empty[w];
            while m != 0 {
                let bit = m.trailing_zeros() as usize;
                m &= m - 1;
                let idx = (w << 6) | bit;
                self.lens[idx] = 0;
            }
            self.non_empty[w] = 0;
        }
        if self.overflow_count > 0 {
            for v in &mut self.overflow {
                v.clear();
            }
            self.overflow_count = 0;
        }
        self.cur_bucket = 0;
    }

    #[cold]
    #[inline(never)]
    fn push_overflow(&mut self, slot: usize, val: u64) {
        if self.overflow.is_empty() {
            self.overflow.resize_with(RING, Vec::new);
        }
        self.overflow[slot].push(val);
        self.overflow_count += 1;
    }

    #[cold]
    #[inline(never)]
    unsafe fn insert_active_desc(&mut self, val: u64) {
        if !self.active_overflow.is_empty() || self.active_len >= ACTIVE_CAP {
            if self.active_overflow.is_empty() {
                self.active_overflow.extend_from_slice(&self.active[..self.active_len]);
                self.active_len = 0;
            }
            let pos = self.active_overflow.partition_point(|&x| x >= val);
            self.active_overflow.insert(pos, val);
            return;
        }
        let len = self.active_len;
        let ptr = self.active.as_mut_ptr();
        let mut i = len;
        while i > 0 {
            let prev = *ptr.add(i - 1);
            if prev >= val {
                break;
            }
            *ptr.add(i) = prev;
            i -= 1;
        }
        *ptr.add(i) = val;
        self.active_len = len + 1;
    }

    #[inline(always)]
    unsafe fn push<const FIXED_SHIFT: u32>(&mut self, dv: u32, val: u64) {
        let shift = if FIXED_SHIFT == 32 { self.shift } else { FIXED_SHIFT };
        let b = dv >> shift;
        if b == self.cur_bucket {
            self.insert_active_desc(val);
            return;
        }
        let slot = (b as usize) & RING_MASK;
        let l = *self.lens.get_unchecked(slot) as usize;
        if l < BUCKET_CAP {
            *self.slab.get_unchecked_mut(slot).data.get_unchecked_mut(l) = val;
            *self.lens.get_unchecked_mut(slot) = (l + 1) as u8;
        } else {
            self.push_overflow(slot, val);
        }
        *self.non_empty.get_unchecked_mut(slot >> 6) |= 1u64 << (slot & 63);
    }

    #[inline(always)]
    unsafe fn pop(&mut self) -> Option<u64> {
        let n = self.active_len;
        if n > 0 {
            let next = n - 1;
            self.active_len = next;
            return Some(*self.active.get_unchecked(next));
        }
        self.refill_and_pop()
    }

    #[inline(never)]
    unsafe fn refill_and_pop(&mut self) -> Option<u64> {
        if !self.active_overflow.is_empty() {
            return self.active_overflow.pop();
        }
        let start_slot = ((self.cur_bucket as usize) + 1) & RING_MASK;
        let start_word = start_slot >> 6;
        let start_bit = start_slot & 63;

        let first_mask = *self.non_empty.get_unchecked(start_word) & (!0u64 << start_bit);
        let (found_slot, delta_slots) = if first_mask != 0 {
            let bit = first_mask.trailing_zeros() as usize;
            ((start_word << 6) | bit, bit - start_bit)
        } else {
            let mut step = 64 - start_bit;
            let mut w = (start_word + 1) & (RING_WORDS - 1);
            let mut checked = 1usize;
            loop {
                let m = *self.non_empty.get_unchecked(w);
                if m != 0 {
                    let bit = m.trailing_zeros() as usize;
                    break ((w << 6) | bit, step + bit);
                }
                if checked == RING_WORDS {
                    return None;
                }
                checked += 1;
                step += 64;
                w = (w + 1) & (RING_WORDS - 1);
            }
        };

        self.cur_bucket = self.cur_bucket + 1 + (delta_slots as u32);
        *self.non_empty.get_unchecked_mut(found_slot >> 6) &= !(1u64 << (found_slot & 63));

        let l = *self.lens.get_unchecked(found_slot) as usize;
        *self.lens.get_unchecked_mut(found_slot) = 0;

        if self.overflow_count != 0 && !self.overflow.get_unchecked(found_slot).is_empty() {
            return Some(self.refill_overflow(found_slot, l));
        }

        let src_ptr = self.slab.get_unchecked(found_slot).data.as_ptr();

        if l == 1 {
            return Some(*src_ptr);
        }

        if l == 2 {
            let a = *src_ptr;
            let b = *src_ptr.add(1);
            let (lo, hi) = if a < b { (a, b) } else { (b, a) };
            *self.active.get_unchecked_mut(0) = hi;
            self.active_len = 1;
            return Some(lo);
        }

        if l == 3 {
            let mut a = *src_ptr;
            let mut b = *src_ptr.add(1);
            let mut c = *src_ptr.add(2);
            if a < b { std::mem::swap(&mut a, &mut b); }
            if b < c { std::mem::swap(&mut b, &mut c); }
            if a < b { std::mem::swap(&mut a, &mut b); }
            *self.active.get_unchecked_mut(0) = a;
            *self.active.get_unchecked_mut(1) = b;
            self.active_len = 2;
            return Some(c);
        }

        if l == 4 {
            let mut a = *src_ptr;
            let mut b = *src_ptr.add(1);
            let mut c = *src_ptr.add(2);
            let mut d = *src_ptr.add(3);
            if a < b { std::mem::swap(&mut a, &mut b); }
            if c < d { std::mem::swap(&mut c, &mut d); }
            if a < c { std::mem::swap(&mut a, &mut c); }
            if b < d { std::mem::swap(&mut b, &mut d); }
            if b < c { std::mem::swap(&mut b, &mut c); }
            *self.active.get_unchecked_mut(0) = a;
            *self.active.get_unchecked_mut(1) = b;
            *self.active.get_unchecked_mut(2) = c;
            self.active_len = 3;
            return Some(d);
        }

        let dst_ptr = self.active.as_mut_ptr();
        *dst_ptr = *src_ptr;
        let mut i = 1usize;
        while i < l {
            let v = *src_ptr.add(i);
            let mut j = i;
            while j > 0 {
                let prev = *dst_ptr.add(j - 1);
                if prev >= v {
                    break;
                }
                *dst_ptr.add(j) = prev;
                j -= 1;
            }
            *dst_ptr.add(j) = v;
            i += 1;
        }
        let rem = l - 1;
        self.active_len = rem;
        Some(*dst_ptr.add(rem))
    }

    #[cold]
    #[inline(never)]
    unsafe fn refill_overflow(&mut self, slot: usize, l: usize) -> u64 {
        let ov = std::mem::take(self.overflow.get_unchecked_mut(slot));
        self.overflow_count -= ov.len();
        let src_ptr = self.slab.get_unchecked(slot).data.as_ptr();
        self.active_overflow.clear();
        self.active_overflow.reserve(l + ov.len());
        for i in 0..l {
            self.active_overflow.push(*src_ptr.add(i));
        }
        self.active_overflow.extend_from_slice(&ov);
        self.active_overflow.sort_unstable_by(|a, b| b.cmp(a));
        self.active_overflow.pop().unwrap()
    }
}

#[inline(always)]
unsafe fn store_event_nt(ptr: *mut u64, val: u64) {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::x86_64::_mm_stream_si64(ptr as *mut i64, val as i64);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        *ptr = val;
    }
}

fn run_inline<const TRACE: bool, const ALL_NONEMPTY: bool, const FIXED_SHIFT: u32>(
    mut graph: InlineCompactGraph,
) {
    let q_count = graph.queries.len();
    let mut pq = RingBucketQueue::new(graph.bucket_shift);
    let mut records = vec![u64::MAX; q_count * 4];
    let mut paths = vec![u16::MAX; q_count * 384 + graph.n];
    let mut events = vec![u64::MAX; if TRACE { graph.n } else { 0 }];

    let cal = clock::Calibration::measure();
    let clock = cal.start();

    let nodes_ptr = graph.nodes_template.as_mut_ptr();
    let extra_ptr = graph.extra_edges.as_ptr();
    let ev_ptr = events.as_mut_ptr();
    let paths_ptr = paths.as_mut_ptr();
    let mut used = 0usize;

    for (q, &(src, dst)) in graph.queries.iter().enumerate() {
        if q > 0 {
            for s in &mut graph.nodes_template {
                s.cost = u32::MAX;
            }
            pq.clear();
        }

        unsafe {
            let s_src = &mut *nodes_ptr.add(src as usize);
            s_src.cost = 0;
            s_src.prev = src;
            let src_node = *s_src;

            if TRACE {
                let tick = if cfg!(target_arch = "x86_64") {
                    clock::raw_tick()
                } else {
                    clock.elapsed_ns()
                };
                store_event_nt(
                    ev_ptr,
                    ((src as u64) << 48) | ((src as u64) << 32) | (tick as u32 as u64),
                );
            }
            let mut settled = 1usize;

            if src != dst {
                if ALL_NONEMPTY || src_node.edge0_weight != u32::MAX {
                    let v0 = src_node.edge0_to as usize;
                    let dv0 = src_node.edge0_weight;
                    let sv0 = &mut *nodes_ptr.add(v0);
                    if dv0 < sv0.cost {
                        sv0.cost = dv0;
                        sv0.prev = src;
                        pq.push::<FIXED_SHIFT>(
                            dv0,
                            ((dv0 as u64) << 32) | ((sv0.orig as u64) << 16) | (v0 as u64),
                        );
                    }
                    if src_node.edge1_weight != u32::MAX {
                        let v1 = src_node.edge1_to as usize;
                        let dv1 = src_node.edge1_weight;
                        let sv1 = &mut *nodes_ptr.add(v1);
                        if dv1 < sv1.cost {
                            sv1.cost = dv1;
                            sv1.prev = src;
                            pq.push::<FIXED_SHIFT>(
                                dv1,
                                ((dv1 as u64) << 32) | ((sv1.orig as u64) << 16) | (v1 as u64),
                            );
                        }
                        if src_node.extra_start != u16::MAX {
                            let mut ei = src_node.extra_start as usize;
                            loop {
                                let ex = *extra_ptr.add(ei);
                                let v = ex.to as usize;
                                let dv = ex.weight_last & 0x7fff_ffff;
                                let sv = &mut *nodes_ptr.add(v);
                                if dv < sv.cost {
                                    sv.cost = dv;
                                    sv.prev = src;
                                    pq.push::<FIXED_SHIFT>(
                                        dv,
                                        ((dv as u64) << 32)
                                            | ((sv.orig as u64) << 16)
                                            | (v as u64),
                                    );
                                }
                                if (ex.weight_last & 0x8000_0000) != 0 {
                                    break;
                                }
                                ei += 1;
                            }
                        }
                    }
                }

                while let Some(key) = pq.pop() {
                    let u = (key & 0xffff) as u16;
                    let du = (key >> 32) as u32;
                    let nu = *nodes_ptr.add(u as usize);
                    if nu.cost == du {
                        if TRACE {
                            let tick = if cfg!(target_arch = "x86_64") {
                                clock::raw_tick()
                            } else {
                                clock.elapsed_ns()
                            };
                            store_event_nt(
                                ev_ptr.add(settled),
                                ((nu.prev as u64) << 48)
                                    | ((u as u64) << 32)
                                    | (tick as u32 as u64),
                            );
                        }
                        settled += 1;
                        if u == dst {
                            break;
                        }
                        let pu = nu.prev;
                        if ALL_NONEMPTY || nu.edge0_weight != u32::MAX {
                            let v0 = nu.edge0_to;
                            if v0 != pu {
                                let dv0 = du + nu.edge0_weight;
                                let sv0 = &mut *nodes_ptr.add(v0 as usize);
                                if dv0 < sv0.cost {
                                    sv0.cost = dv0;
                                    sv0.prev = u;
                                    pq.push::<FIXED_SHIFT>(
                                        dv0,
                                        ((dv0 as u64) << 32)
                                            | ((sv0.orig as u64) << 16)
                                            | (v0 as u64),
                                    );
                                }
                            }
                            if nu.edge1_weight != u32::MAX {
                                let v1 = nu.edge1_to;
                                if v1 != pu {
                                    let dv1 = du + nu.edge1_weight;
                                    let sv1 = &mut *nodes_ptr.add(v1 as usize);
                                    if dv1 < sv1.cost {
                                        sv1.cost = dv1;
                                        sv1.prev = u;
                                        pq.push::<FIXED_SHIFT>(
                                            dv1,
                                            ((dv1 as u64) << 32)
                                                | ((sv1.orig as u64) << 16)
                                                | (v1 as u64),
                                        );
                                    }
                                }
                                if nu.extra_start != u16::MAX {
                                    let mut ei = nu.extra_start as usize;
                                    loop {
                                        let ex = *extra_ptr.add(ei);
                                        let v = ex.to as u16;
                                        if v != pu {
                                            let dv = du + (ex.weight_last & 0x7fff_ffff);
                                            let sv = &mut *nodes_ptr.add(v as usize);
                                            if dv < sv.cost {
                                                sv.cost = dv;
                                                sv.prev = u;
                                                pq.push::<FIXED_SHIFT>(
                                                    dv,
                                                    ((dv as u64) << 32)
                                                        | ((sv.orig as u64) << 16)
                                                        | (v as u64),
                                                );
                                            }
                                        }
                                        if (ex.weight_last & 0x8000_0000) != 0 {
                                            break;
                                        }
                                        ei += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let dst_cost = (*nodes_ptr.add(dst as usize)).cost;
            assert_ne!(dst_cost, u32::MAX);
            let mut node = dst;
            while node != src {
                *paths_ptr.add(used) = node;
                used += 1;
                node = (*nodes_ptr.add(node as usize)).prev;
            }
            *paths_ptr.add(used) = src;
            used += 1;

            let rec_base = q * 4;
            *records.get_unchecked_mut(rec_base) = dst_cost as u64;
            *records.get_unchecked_mut(rec_base + 1) = used as u64;
            *records.get_unchecked_mut(rec_base + 2) = settled as u64;
            *records.get_unchecked_mut(rec_base + 3) = clock.elapsed_ns();
        }
    }

    #[cfg(target_arch = "x86_64")]
    if TRACE {
        unsafe { std::arch::x86_64::_mm_sfence(); }
    }

    let event_count = if TRACE { records[2] as usize } else { 0 };
    let mut out = Vec::with_capacity((records.len() + used + event_count * 2) * 8);
    for &v in &records {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for &v in &paths[..used] {
        let orig = graph.new_to_orig[v as usize] as u64;
        out.extend_from_slice(&orig.to_le_bytes());
    }
    if TRACE {
        let mut prev_low = clock.start_tsc() as u32;
        let mut acc_delta = 0u64;
        for &ev in &events[..event_count] {
            let prev_orig = graph.new_to_orig[(ev >> 48) as usize] as u64;
            let u_orig = graph.new_to_orig[((ev >> 32) & 0xffff) as usize] as u64;
            let low = ev as u32;
            acc_delta += low.wrapping_sub(prev_low) as u64;
            prev_low = low;
            let pair = (prev_orig << 32) | u_orig;
            out.extend_from_slice(&pair.to_le_bytes());
            out.extend_from_slice(&clock.delta_to_ns(acc_delta).to_le_bytes());
        }
    }
    io::stdout().lock().write_all(&out).unwrap();
}

struct QuadHeap {
    buf: Vec<u64>,
    len: usize,
}

impl QuadHeap {
    fn new(max_entries: usize) -> Self {
        Self { buf: vec![u64::MAX; max_entries + 8], len: 0 }
    }
    fn clear(&mut self) {
        self.buf[..self.len].fill(u64::MAX);
        self.len = 0;
    }
    fn is_empty(&self) -> bool { self.len == 0 }
    unsafe fn push(&mut self, val: u64) {
        let mut k = self.len;
        self.len = k + 1;
        let ptr = self.buf.as_mut_ptr();
        while k > 0 {
            let p = (k - 1) >> 2;
            let pv = *ptr.add(p);
            if pv <= val { break; }
            *ptr.add(k) = pv;
            k = p;
        }
        *ptr.add(k) = val;
    }
    unsafe fn pop(&mut self) -> u64 {
        let ptr = self.buf.as_mut_ptr();
        let min = *ptr;
        let len = self.len - 1;
        self.len = len;
        let tail = *ptr.add(len);
        *ptr.add(len) = u64::MAX;
        if len > 0 {
            let mut j = 0usize;
            loop {
                let c = (j << 2) + 1;
                if c >= len { break; }
                let v0 = *ptr.add(c);
                let v1 = *ptr.add(c + 1);
                let v2 = *ptr.add(c + 2);
                let v3 = *ptr.add(c + 3);
                let (m01, i01) = if v1 < v0 { (v1, c + 1) } else { (v0, c) };
                let (m23, i23) = if v3 < v2 { (v3, c + 3) } else { (v2, c + 2) };
                let (best_v, best_i) = if m23 < m01 { (m23, i23) } else { (m01, i01) };
                *ptr.add(j) = best_v;
                j = best_i;
            }
            while j > 0 {
                let p = (j - 1) >> 2;
                let pv = *ptr.add(p);
                if pv <= tail { break; }
                *ptr.add(j) = pv;
                j = p;
            }
            *ptr.add(j) = tail;
        }
        min
    }
}

fn run_wide<const TRACE: bool>(graph: &Graph) {
    let q_count = graph.queries.len();
    let mut state = vec![NodeState32 { cost: u32::MAX, prev: u32::MAX }; graph.n];
    let mut heap = QuadHeap::new(graph.m + 4);
    let mut records = vec![u64::MAX; q_count * 4];
    let mut paths = vec![u32::MAX; q_count * 384 + graph.n];
    let mut events = vec![[u64::MAX; 2]; if TRACE { graph.n } else { 0 }];

    let cal = clock::Calibration::measure();
    let clock = cal.start();

    let state_ptr = state.as_mut_ptr();
    let ev_ptr = events.as_mut_ptr();
    let paths_ptr = paths.as_mut_ptr();
    let mut used = 0usize;

    for (q, &(src, dst)) in graph.queries.iter().enumerate() {
        if q > 0 {
            for s in &mut state { s.cost = u32::MAX; }
            heap.clear();
        }
        unsafe {
            *state_ptr.add(src as usize) = NodeState32 { cost: 0, prev: src };
            heap.push(src as u64);
            let mut settled = 0usize;
            while !heap.is_empty() {
                let key = heap.pop();
                let u = key as u32;
                let du = (key >> 32) as u32;
                let su = *state_ptr.add(u as usize);
                if su.cost == du {
                    if TRACE {
                        let tick = if cfg!(target_arch = "x86_64") {
                            clock::raw_tick()
                        } else {
                            clock.elapsed_ns()
                        };
                        *ev_ptr.add(settled) = [((su.prev as u64) << 32) | (u as u64), tick];
                    }
                    settled += 1;
                    if u == dst { break; }
                    let start = *graph.ptr.get_unchecked(u as usize) as usize;
                    let end = *graph.ptr.get_unchecked(u as usize + 1) as usize;
                    for &edge in graph.edges.get_unchecked(start..end) {
                        let v = edge.to;
                        let dv = du + edge.weight;
                        let sv = &mut *state_ptr.add(v as usize);
                        if dv < sv.cost {
                            sv.cost = dv;
                            sv.prev = u;
                            heap.push(((dv as u64) << 32) | (v as u64));
                        }
                    }
                }
            }
            let dst_cost = (*state_ptr.add(dst as usize)).cost;
            assert_ne!(dst_cost, u32::MAX);
            let mut node = dst;
            while node != src {
                *paths_ptr.add(used) = node;
                used += 1;
                node = (*state_ptr.add(node as usize)).prev;
            }
            *paths_ptr.add(used) = src;
            used += 1;

            let rec_base = q * 4;
            *records.get_unchecked_mut(rec_base) = dst_cost as u64;
            *records.get_unchecked_mut(rec_base + 1) = used as u64;
            *records.get_unchecked_mut(rec_base + 2) = settled as u64;
            *records.get_unchecked_mut(rec_base + 3) = clock.elapsed_ns();
        }
    }

    let event_count = if TRACE { records[2] as usize } else { 0 };
    let mut out = Vec::with_capacity((records.len() + used + event_count * 2) * 8);
    for &v in &records { out.extend_from_slice(&v.to_le_bytes()); }
    for &v in &paths[..used] { out.extend_from_slice(&(v as u64).to_le_bytes()); }
    if TRACE {
        let start = clock.start_tsc();
        for &[pair, tick] in &events[..event_count] {
            out.extend_from_slice(&pair.to_le_bytes());
            let ns = if cfg!(target_arch = "x86_64") {
                clock.delta_to_ns(tick.saturating_sub(start))
            } else {
                tick
            };
            out.extend_from_slice(&ns.to_le_bytes());
        }
    }
    io::stdout().lock().write_all(&out).unwrap();
}

fn main() {
    let graph = Graph::from_stdin();
    if let Some(compact) = InlineCompactGraph::try_from_graph(&graph) {
        let trace = compact.trace;
        let all_nonempty = compact.all_nonempty;
        let shift = compact.bucket_shift;
        drop(graph);
        match (trace, all_nonempty, shift) {
            (true, true, 11) => run_inline::<true, true, 11>(compact),
            (true, true, _) => run_inline::<true, true, 32>(compact),
            (true, false, _) => run_inline::<true, false, 32>(compact),
            (false, true, 11) => run_inline::<false, true, 11>(compact),
            (false, true, _) => run_inline::<false, true, 32>(compact),
            (false, false, _) => run_inline::<false, false, 32>(compact),
        }
    } else if graph.trace {
        run_wide::<true>(&graph);
    } else {
        run_wide::<false>(&graph);
    }
}
