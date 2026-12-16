use std::time::Instant;

use wasmtime::{Caller, Engine, Instance, Linker, Module, Store, TypedFunc, Val};

const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples");
const NORD: i64 = 1000;
const NCUST: i64 = 200;

const OP_ORDER: u8 = 0;
const OP_CUST: u8 = 1;
const OP_RATE: u8 = 2;

#[derive(Clone, Copy, PartialEq)]
enum HVal {
    Order(i64),
    Cust(i64),
}

struct Data {
    orders: Vec<(i64, i64)>,
    custs: Vec<(i64, i64)>,
    rates: Vec<i64>,
}

fn data() -> Data {
    let orders = (0..NORD)
        .map(|i| ((i * 31) % NCUST, (i * 7919) % 2000 - 100))
        .collect();
    let custs = (0..NCUST).map(|c| ((c * 17) % 10, c % 5)).collect();
    let rates = (0..10).map(|r| r * 97 + 100).collect();
    Data {
        orders,
        custs,
        rates,
    }
}

#[derive(Default)]
struct Host {
    d: Option<Data>,
    ready: bool,
    pending: Option<(u8, i64)>,
    result: i64,
    handles: Vec<Option<HVal>>,
    free: Vec<i32>,
    owned: Vec<i32>,
    live: usize,
    keeps: u64,
    host_calls: u64,
}

impl Host {
    fn d(&self) -> &Data {
        self.d.as_ref().unwrap()
    }
    fn new_handle(&mut self, v: HVal) -> i32 {
        self.live += 1;
        let h = match self.free.pop() {
            Some(h) => {
                self.handles[h as usize - 1] = Some(v);
                h
            }
            None => {
                self.handles.push(Some(v));
                self.handles.len() as i32
            }
        };
        self.owned.push(h);
        h
    }
    fn get(&self, h: i32) -> HVal {
        self.handles
            .get(h as usize - 1)
            .copied()
            .flatten()
            .expect("use of a dropped or unknown handle")
    }
    fn free_handle(&mut self, h: i32) {
        let s = &mut self.handles[h as usize - 1];
        assert!(s.is_some(), "double free of handle {h}");
        *s = None;
        self.free.push(h);
        self.live -= 1;
    }
    fn answer(&mut self, op: u8, arg: i64) -> i64 {
        match op {
            OP_ORDER => self.new_handle(HVal::Order(arg.rem_euclid(NORD))) as i64,
            OP_CUST => self.new_handle(HVal::Cust(arg.rem_euclid(NCUST))) as i64,
            _ => self.d().rates[arg.rem_euclid(10) as usize],
        }
    }
    fn call(&mut self, op: u8, arg: i64) -> i32 {
        self.host_calls += 1;
        if self.ready {
            self.result = self.answer(op, arg);
            1
        } else {
            assert!(self.pending.is_none(), "two host calls pending in one task");
            self.pending = Some((op, arg));
            0
        }
    }
}

fn order(c: &Caller<'_, Host>, h: i32) -> (i64, i64) {
    match c.data().get(h) {
        HVal::Order(i) => c.data().d().orders[i as usize],
        _ => panic!("not an Order"),
    }
}

fn cust(c: &Caller<'_, Host>, h: i32) -> (i64, i64) {
    match c.data().get(h) {
        HVal::Cust(i) => c.data().d().custs[i as usize],
        _ => panic!("not a Customer"),
    }
}

fn linker(engine: &Engine) -> Linker<Host> {
    let mut l = Linker::new(engine);
    l.func_wrap("host", "fetchOrder", |mut c: Caller<'_, Host>, id: i64| {
        c.data_mut().call(OP_ORDER, id)
    })
    .unwrap();
    l.func_wrap(
        "host",
        "fetchCustomer",
        |mut c: Caller<'_, Host>, id: i64| c.data_mut().call(OP_CUST, id),
    )
    .unwrap();
    l.func_wrap("host", "fetchRate", |mut c: Caller<'_, Host>, r: i64| {
        c.data_mut().call(OP_RATE, r)
    })
    .unwrap();
    l.func_wrap("host", "[result]fetchOrder", |c: Caller<'_, Host>| {
        c.data().result as i32
    })
    .unwrap();
    l.func_wrap("host", "[result]fetchCustomer", |c: Caller<'_, Host>| {
        c.data().result as i32
    })
    .unwrap();
    l.func_wrap("host", "[result]fetchRate", |c: Caller<'_, Host>| {
        c.data().result
    })
    .unwrap();
    l.func_wrap("host", "getOrder", |mut c: Caller<'_, Host>, id: i64| {
        c.data_mut().host_calls += 1;
        c.data_mut().answer(OP_ORDER, id) as i32
    })
    .unwrap();
    l.func_wrap("host", "getCustomer", |mut c: Caller<'_, Host>, id: i64| {
        c.data_mut().host_calls += 1;
        c.data_mut().answer(OP_CUST, id) as i32
    })
    .unwrap();
    l.func_wrap("host", "getRate", |mut c: Caller<'_, Host>, r: i64| {
        c.data_mut().host_calls += 1;
        c.data_mut().answer(OP_RATE, r)
    })
    .unwrap();
    l.func_wrap(
        "host",
        "[method]Order.customer",
        |c: Caller<'_, Host>, h: i32| order(&c, h).0,
    )
    .unwrap();
    l.func_wrap(
        "host",
        "[method]Order.amount",
        |c: Caller<'_, Host>, h: i32| order(&c, h).1,
    )
    .unwrap();
    l.func_wrap(
        "host",
        "[method]Customer.region",
        |c: Caller<'_, Host>, h: i32| cust(&c, h).0,
    )
    .unwrap();
    l.func_wrap(
        "host",
        "[method]Customer.tier",
        |c: Caller<'_, Host>, h: i32| cust(&c, h).1,
    )
    .unwrap();
    l.func_wrap(
        "host",
        "[resource-drop]Order",
        |mut c: Caller<'_, Host>, h: i32| c.data_mut().free_handle(h),
    )
    .unwrap();
    l.func_wrap(
        "host",
        "[resource-drop]Customer",
        |mut c: Caller<'_, Host>, h: i32| c.data_mut().free_handle(h),
    )
    .unwrap();
    l.func_wrap("host", "__keep", |mut c: Caller<'_, Host>, _h: i32| {
        c.data_mut().keeps += 1
    })
    .unwrap();
    l
}

fn rhe(n: i64, d: i64) -> i64 {
    let mut q = n / d;
    let mut r = n % d;
    if r < 0 {
        q -= 1;
        r += d;
    }
    let twice = r * 2;
    if twice > d || (twice == d && q % 2 != 0) {
        q += 1;
    }
    q
}

struct Native<'a>(&'a Data);

impl Native<'_> {
    fn order(&self, id: i64) -> (i64, i64) {
        self.0.orders[id.rem_euclid(NORD) as usize]
    }
    fn cust(&self, id: i64) -> (i64, i64) {
        self.0.custs[id.rem_euclid(NCUST) as usize]
    }
    fn rate(&self, r: i64) -> i64 {
        self.0.rates[r.rem_euclid(10) as usize]
    }
    fn quote_flat(&self, id: i64) -> i64 {
        let (c, amt) = self.order(id);
        let (reg, tier) = self.cust(c);
        let disc = if tier > 2 { 50 } else { 0 };
        amt + rhe(amt * (self.rate(reg) - disc), 10000)
    }
    fn cr(&self, cid: i64) -> i64 {
        let (reg, tier) = self.cust(cid);
        let r = self.rate(reg);
        if tier > 2 { r - 50 } else { r }
    }
    fn quote(&self, id: i64) -> i64 {
        let (c, amt) = self.order(id);
        amt + rhe(amt * self.cr(c), 10000)
    }
    fn pick(&self, id: i64) -> i64 {
        let (c, amt) = self.order(id);
        if amt <= 0 {
            return -1;
        }
        let rate = self.cr(c);
        if rate > 900 {
            return -2;
        }
        amt + rhe(amt * rate, 10000) + self.rate(0)
    }
    fn batch(&self, first: i64, n: i64) -> i64 {
        let mut sum = 0;
        let mut m = 0;
        for i in 0..n {
            let (c, amt) = self.order(first + i);
            if amt > 500 {
                sum += self.cr(c);
            }
            m = m.max(amt);
        }
        sum * 7 + m * 3 + n
    }
    fn cart(&self, first: i64) -> i64 {
        let a = self.order(first).1;
        let b = a + self.order(first + 1).1;
        let t = b + self.order(first + 2).1;
        a + b * 3 + t * 5 + 3
    }
    fn awaits(&self, f: &str, args: &[i64]) -> u64 {
        match f {
            "quoteFlat" | "quote" => 3,
            "pick" => {
                let (c, amt) = self.order(args[0]);
                if amt <= 0 {
                    1
                } else if self.cr(c) > 900 {
                    3
                } else {
                    4
                }
            }
            "batch" => (0..args[1])
                .map(|i| {
                    if self.order(args[0] + i).1 > 500 {
                        3
                    } else {
                        1
                    }
                })
                .sum(),
            "cart" => 3,
            _ => 0,
        }
    }
    fn run(&self, f: &str, args: &[i64]) -> i64 {
        match f {
            "quoteFlat" => self.quote_flat(args[0]),
            "quote" => self.quote(args[0]),
            "pick" => self.pick(args[0]),
            "batch" => self.batch(args[0], args[1]),
            "cart" => self.cart(args[0]),
            _ => unreachable!(),
        }
    }
}

struct Inst {
    store: Store<Host>,
    inst: Instance,
}

impl Inst {
    fn new(engine: &Engine, module: &Module, l: &Linker<Host>) -> Inst {
        let host = Host {
            d: Some(data()),
            ready: true,
            ..Default::default()
        };
        let mut store = Store::new(engine, host);
        let inst = l.instantiate(&mut store, module).unwrap();
        Inst { store, inst }
    }
    fn f<P: wasmtime::WasmParams, R: wasmtime::WasmResults>(&mut self, n: &str) -> TypedFunc<P, R> {
        self.inst
            .get_typed_func::<P, R>(&mut self.store, n)
            .unwrap()
    }
    fn g(&mut self, n: &str) -> i32 {
        self.inst
            .get_global(&mut self.store, n)
            .unwrap()
            .get(&mut self.store)
            .i32()
            .unwrap()
    }
    fn mem(&mut self) -> wasmtime::Memory {
        self.inst.get_memory(&mut self.store, "memory").unwrap()
    }
    fn state(&mut self, fp: i32) -> i64 {
        let m = self.mem();
        let d = m.data(&self.store);
        i64::from_le_bytes(d[fp as usize..fp as usize + 8].try_into().unwrap())
    }
    fn start(&mut self, f: &str, args: &[i64]) -> i32 {
        let func = self.inst.get_func(&mut self.store, f).unwrap();
        let a: Vec<Val> = args.iter().map(|x| Val::I64(*x)).collect();
        let mut r = [Val::I32(0)];
        func.call(&mut self.store, &a, &mut r).unwrap();
        r[0].unwrap_i32()
    }
}

struct Task {
    f: &'static str,
    args: Vec<i64>,
    blob: Vec<u8>,
    off: i32,
    pending: (u8, i64),
    handles: Vec<i32>,
    suspends: u64,
}

struct Stats {
    suspends: u64,
    max_blob: usize,
    blob_bytes: u64,
}

struct Async<'a> {
    i: &'a mut Inst,
    reset: TypedFunc<(), ()>,
    pack: TypedFunc<i32, i32>,
    blob: TypedFunc<i32, i32>,
    unpack: TypedFunc<(i32, i32), i32>,
    scramble: bool,
    st: Stats,
}

impl<'a> Async<'a> {
    fn new(i: &'a mut Inst, scramble: bool) -> Async<'a> {
        let reset = i.f::<(), ()>("__reset");
        let pack = i.f::<i32, i32>("__pack");
        let blob = i.f::<i32, i32>("__blob");
        let unpack = i.f::<(i32, i32), i32>("__unpack");
        Async {
            i,
            reset,
            pack,
            blob,
            unpack,
            scramble,
            st: Stats {
                suspends: 0,
                max_blob: 0,
                blob_bytes: 0,
            },
        }
    }

    fn after(&mut self, t: &mut Task, fp: i32) -> Option<i64> {
        let s = self.i.state(fp);
        let owned = std::mem::take(&mut self.i.store.data_mut().owned);
        t.handles.extend(owned);
        if s == -1 {
            let rf = self
                .i
                .inst
                .get_func(&mut self.i.store, &format!("{}$result", t.f))
                .unwrap();
            let mut r = [Val::I64(0)];
            rf.call(&mut self.i.store, &[Val::I32(fp)], &mut r).unwrap();
            let h = self.i.store.data_mut();
            for x in t.handles.drain(..) {
                h.free_handle(x);
            }
            return Some(r[0].unwrap_i64());
        }
        t.pending = self
            .i
            .store
            .data_mut()
            .pending
            .take()
            .expect("suspended without a pending host call");
        t.off = self.pack.call(&mut self.i.store, fp).unwrap();
        let lo = self.i.g("__live_lo") as usize;
        let hi = self.i.g("__live_hi") as usize;
        let m = self.i.mem();
        t.blob.clear();
        t.blob.extend_from_slice(&m.data(&self.i.store)[lo..hi]);
        t.suspends += 1;
        self.st.suspends += 1;
        self.st.max_blob = self.st.max_blob.max(hi - lo);
        self.st.blob_bytes += (hi - lo) as u64;
        None
    }

    fn start(&mut self, f: &'static str, args: &[i64]) -> (Task, Option<i64>) {
        self.reset.call(&mut self.i.store, ()).unwrap();
        let fp = self.i.start(f, args);
        let mut t = Task {
            f,
            args: args.to_vec(),
            blob: vec![],
            off: 0,
            pending: (0, 0),
            handles: vec![],
            suspends: 0,
        };
        let r = self.after(&mut t, fp);
        (t, r)
    }

    fn resume(&mut self, t: &mut Task) -> Option<i64> {
        let (op, arg) = t.pending;
        let v = self.i.store.data_mut().answer(op, arg);
        self.i.store.data_mut().result = v;
        let base = self
            .blob
            .call(&mut self.i.store, t.blob.len() as i32)
            .unwrap() as usize;
        let m = self.i.mem();
        let d = m.data_mut(&mut self.i.store);
        if self.scramble {
            for b in &mut d[base..] {
                *b = 0xa5;
            }
        }
        d[base..base + t.blob.len()].copy_from_slice(&t.blob);
        let fp = self
            .unpack
            .call(&mut self.i.store, (t.blob.len() as i32, t.off))
            .unwrap();
        let rf = self
            .i
            .inst
            .get_typed_func::<i32, ()>(&mut self.i.store, &format!("{}$resume", t.f))
            .unwrap();
        rf.call(&mut self.i.store, fp).unwrap();
        self.after(t, fp)
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn compile(name: &str) -> Vec<u8> {
    let src = std::fs::read_to_string(format!("{SAMPLES}/{name}")).unwrap();
    match tsw::compile(&src) {
        Ok(o) => o.wasm,
        Err(e) => panic!("{name}: {e}"),
    }
}

fn cases() -> Vec<(&'static str, Vec<i64>)> {
    let mut v = vec![];
    for id in 0..NORD {
        v.push(("quoteFlat", vec![id]));
        v.push(("quote", vec![id]));
        v.push(("pick", vec![id]));
        v.push(("cart", vec![id]));
        v.push(("batch", vec![id, id % 7]));
    }
    v
}

fn correctness(engine: &Engine, m: &Module, l: &Linker<Host>) {
    println!("== correctness: async.ts against native Rust");
    let d = data();
    let nat = Native(&d);
    let cs = cases();
    let mut i = Inst::new(engine, m, l);
    let mut bad = 0;
    {
        let mut a = Async::new(&mut i, false);
        for (f, args) in &cs {
            let (_, r) = a.start(f, args);
            if r != Some(nat.run(f, args)) {
                bad += 1;
            }
        }
        assert_eq!(a.st.suspends, 0);
    }
    println!(
        "ready mode (host answers at once, no suspend): {} calls, {bad} wrong, live handles {}",
        cs.len(),
        i.store.data().live
    );
    i.store.data_mut().ready = false;
    let mut bad = 0;
    let mut want_awaits = 0;
    let stats;
    {
        let mut a = Async::new(&mut i, true);
        for (f, args) in &cs {
            let (mut t, mut r) = a.start(f, args);
            while r.is_none() {
                r = a.resume(&mut t);
            }
            want_awaits += nat.awaits(f, args);
            if r != Some(nat.run(f, args)) {
                bad += 1;
            }
        }
        stats = (a.st.suspends, a.st.max_blob);
    }
    println!(
        "suspend mode, one task at a time, heap scrambled before each resume: {} calls, {bad} wrong, {} suspends (expected {want_awaits}), largest frame {} bytes, live handles {}",
        cs.len(),
        stats.0,
        stats.1,
        i.store.data().live
    );
    let mut bad = 0;
    let n_tasks = 10_000usize;
    let mut rng = Rng(0x9e3779b97f4a7c15);
    let mut a = Async::new(&mut i, true);
    let mut open: Vec<(Task, i64)> = vec![];
    let mut done = 0;
    let mut peak = 0;
    let mut k = 0usize;
    while done < n_tasks {
        let launch = k < n_tasks && (open.is_empty() || rng.next() % 3 != 0);
        if launch {
            let (f, args) = &cs[(k * 7919) % cs.len()];
            k += 1;
            let want = nat.run(f, args);
            let (t, r) = a.start(f, args);
            match r {
                Some(v) => {
                    done += 1;
                    if v != want {
                        bad += 1;
                    }
                }
                None => open.push((t, want)),
            }
        } else {
            let j = (rng.next() % open.len() as u64) as usize;
            let (mut t, want) = open.swap_remove(j);
            match a.resume(&mut t) {
                Some(v) => {
                    done += 1;
                    if v != want {
                        bad += 1;
                    }
                }
                None => open.push((t, want)),
            }
        }
        peak = peak.max(open.len());
    }
    let s = a.st.suspends;
    drop(a);
    println!(
        "{n_tasks} tasks interleaved, finished in random order: {bad} wrong, up to {peak} waiting at once, {s} suspends, live handles at end {}",
        i.store.data().live
    );
}

fn per(d: std::time::Duration, n: u64) -> f64 {
    d.as_secs_f64() * 1e9 / n as f64
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn timing(engine: &Engine, ma: &Module, ms: &Module, me: &Module, l: &Linker<Host>) {
    println!(
        "== cost: quoteFlat (fetch order -> fetch customer -> fetch rate -> compute), ns per call, median of 7"
    );
    let d = data();
    let nat = Native(&d);
    let n: u64 = 200_000;
    let ids: Vec<i64> = (0..n as i64).map(|i| (i * 7919) % NORD).collect();
    let mut i = Inst::new(engine, ms, l);
    let f = i.f::<i64, i64>("quoteFlat");
    let reset = i.f::<(), ()>("__reset");
    let mut rs = vec![];
    for _ in 0..7 {
        let t = Instant::now();
        let mut s = 0i64;
        for id in &ids {
            reset.call(&mut i.store, ()).unwrap();
            s = s.wrapping_add(f.call(&mut i.store, *id).unwrap());
            let h = i.store.data_mut();
            for x in std::mem::take(&mut h.owned) {
                h.free_handle(x);
            }
        }
        rs.push(per(t.elapsed(), n));
        std::hint::black_box(s);
    }
    let sync_ns = median(rs);
    println!("sync twin (blocking host calls): {sync_ns:.0}");

    let mut i = Inst::new(engine, me, l);
    let f1 = i.f::<i32, i64>("onOrder");
    let f2 = i.f::<i32, i64>("onCustomer");
    let f3 = i.f::<(i32, i32, i64), i64>("onRate");
    let reset = i.f::<(), ()>("__reset");
    let mut rs = vec![];
    for _ in 0..7 {
        let t = Instant::now();
        let mut s = 0i64;
        for id in &ids {
            reset.call(&mut i.store, ()).unwrap();
            let o = i.store.data_mut().answer(OP_ORDER, *id) as i32;
            let cid = f1.call(&mut i.store, o).unwrap();
            reset.call(&mut i.store, ()).unwrap();
            let c = i.store.data_mut().answer(OP_CUST, cid) as i32;
            let reg = f2.call(&mut i.store, c).unwrap();
            reset.call(&mut i.store, ()).unwrap();
            let rate = i.store.data_mut().answer(OP_RATE, reg);
            s = s.wrapping_add(f3.call(&mut i.store, (o, c, rate)).unwrap());
            let h = i.store.data_mut();
            for x in std::mem::take(&mut h.owned) {
                h.free_handle(x);
            }
        }
        rs.push(per(t.elapsed(), n));
        std::hint::black_box(s);
    }
    let ev_ns = median(rs);
    println!("event twin (3 guest calls, host keeps the values between them): {ev_ns:.0}");

    let mut i = Inst::new(engine, ma, l);
    let mut rs = vec![];
    let mut check = 0i64;
    for _ in 0..7 {
        let mut a = Async::new(&mut i, false);
        let start = a.i.f::<i64, i32>("quoteFlat");
        let result = a.i.f::<i32, i64>("quoteFlat$result");
        let t = Instant::now();
        let mut s = 0i64;
        for id in &ids {
            a.reset.call(&mut a.i.store, ()).unwrap();
            let fp = start.call(&mut a.i.store, *id).unwrap();
            s = s.wrapping_add(result.call(&mut a.i.store, fp).unwrap());
            let h = a.i.store.data_mut();
            for x in std::mem::take(&mut h.owned) {
                h.free_handle(x);
            }
        }
        rs.push(per(t.elapsed(), n));
        check = s;
    }
    let want: i64 = ids
        .iter()
        .fold(0i64, |s, id| s.wrapping_add(nat.quote_flat(*id)));
    assert_eq!(check, want);
    let ready_ns = median(rs);
    println!("async, host answers at once (no suspend, frame on heap only): {ready_ns:.0}");

    i.store.data_mut().ready = false;
    let m: u64 = 50_000;
    let mut rs = vec![];
    let mut sizes = (0, 0);
    for _ in 0..7 {
        let mut a = Async::new(&mut i, false);
        let t = Instant::now();
        let mut s = 0i64;
        for id in &ids[..m as usize] {
            let (mut tk, mut r) = a.start("quoteFlat", &[*id]);
            while r.is_none() {
                r = a.resume(&mut tk);
            }
            s = s.wrapping_add(r.unwrap());
        }
        rs.push(per(t.elapsed(), m));
        sizes = (a.st.max_blob, a.st.blob_bytes / a.st.suspends);
        std::hint::black_box(s);
    }
    let susp_ns = median(rs);
    println!(
        "async, every await suspends, generic test runner (looks functions up by name each step): {susp_ns:.0}; frame {} bytes largest, {} average",
        sizes.0, sizes.1
    );

    for f in ["quoteFlat", "quote"] {
        lean(&mut i, f, &ids[..m as usize], &nat, false, None);
        lean(&mut i, f, &ids[..m as usize], &nat, true, None);
    }
    println!(
        "-- batch(first, n): an array grows by one per loop round and is carried across every await"
    );
    for (n, cnt) in [(10i64, 5000usize), (100, 500), (1000, 50)] {
        lean(&mut i, "batch", &ids[..cnt], &nat, false, Some(n));
    }
    let native_ns = {
        let t = Instant::now();
        let mut s = 0i64;
        for _ in 0..7 {
            for id in &ids {
                s = s.wrapping_add(nat.quote_flat(*id));
            }
        }
        std::hint::black_box(s);
        per(t.elapsed(), 7 * n)
    };
    println!("native Rust, same logic, data in memory: {native_ns:.1}");
}

struct LeanTask {
    blob: Vec<u8>,
    off: i32,
    pending: (u8, i64),
    handles: Vec<i32>,
    want: i64,
}

fn lean(i: &mut Inst, f: &str, ids: &[i64], nat: &Native, interleave: bool, second: Option<i64>) {
    let reset = i.f::<(), ()>("__reset");
    let pack = i.f::<i32, i32>("__pack");
    let blob = i.f::<i32, i32>("__blob");
    let unpack = i.f::<(i32, i32), i32>("__unpack");
    let start1 = if second.is_none() {
        Some(i.f::<i64, i32>(f))
    } else {
        None
    };
    let start2 = if second.is_some() {
        Some(i.f::<(i64, i64), i32>(f))
    } else {
        None
    };
    let resume = i.f::<i32, ()>(&format!("{f}$resume"));
    let result = i.f::<i32, i64>(&format!("{f}$result"));
    let mem = i.mem();
    let glo = i.inst.get_global(&mut i.store, "__live_lo").unwrap();
    let ghi = i.inst.get_global(&mut i.store, "__live_hi").unwrap();
    i.store.data_mut().ready = false;
    let mut times = vec![];
    let mut parts = (0f64, 0f64, 0u64, 0usize);
    for rep in 0..7 {
        let mut open: Vec<LeanTask> = Vec::with_capacity(ids.len());
        let mut pool: Vec<LeanTask> = vec![];
        let mut bad = 0;
        let mut awaits = 0u64;
        let mut rng = Rng(77 + rep);
        let mut t_pack = 0u64;
        let mut t_unpack = 0u64;
        let mut maxb = 0usize;
        let t = Instant::now();
        let mut k = 0;
        let mut done = 0;
        let timed = rep == 0;
        let step = |fp: i32,
                    mut tk: LeanTask,
                    i: &mut Inst,
                    open: &mut Vec<LeanTask>,
                    pool: &mut Vec<LeanTask>,
                    bad: &mut i32,
                    done: &mut usize,
                    awaits: &mut u64,
                    t_pack: &mut u64,
                    maxb: &mut usize| {
            let d = mem.data(&i.store);
            let st = i64::from_le_bytes(d[fp as usize..fp as usize + 8].try_into().unwrap());
            let h = i.store.data_mut();
            tk.handles.extend(h.owned.drain(..));
            if st == -1 {
                let r = result.call(&mut i.store, fp).unwrap();
                if r != tk.want {
                    *bad += 1;
                }
                let h = i.store.data_mut();
                for x in tk.handles.drain(..) {
                    h.free_handle(x);
                }
                *done += 1;
                pool.push(tk);
                return;
            }
            tk.pending = h.pending.take().unwrap();
            let c0 = if timed { tsc() } else { 0 };
            tk.off = pack.call(&mut i.store, fp).unwrap();
            let lo = glo.get(&mut i.store).unwrap_i32() as usize;
            let hi = ghi.get(&mut i.store).unwrap_i32() as usize;
            tk.blob.clear();
            tk.blob.extend_from_slice(&mem.data(&i.store)[lo..hi]);
            if timed {
                *t_pack += tsc() - c0;
            }
            *maxb = (*maxb).max(hi - lo);
            *awaits += 1;
            open.push(tk);
        };
        while done < ids.len() {
            let launch = k < ids.len() && (open.is_empty() || !interleave || rng.next() % 3 != 0);
            if launch && (open.is_empty() || interleave) {
                let id = ids[k];
                k += 1;
                let mut tk = pool.pop().unwrap_or(LeanTask {
                    blob: vec![],
                    off: 0,
                    pending: (0, 0),
                    handles: vec![],
                    want: 0,
                });
                tk.want = match second {
                    Some(n) => nat.run(f, &[id, n]),
                    None => nat.run(f, &[id]),
                };
                reset.call(&mut i.store, ()).unwrap();
                let fp = match second {
                    Some(n) => start2
                        .as_ref()
                        .unwrap()
                        .call(&mut i.store, (id, n))
                        .unwrap(),
                    None => start1.as_ref().unwrap().call(&mut i.store, id).unwrap(),
                };
                step(
                    fp,
                    tk,
                    i,
                    &mut open,
                    &mut pool,
                    &mut bad,
                    &mut done,
                    &mut awaits,
                    &mut t_pack,
                    &mut maxb,
                );
            } else {
                let j = if interleave {
                    (rng.next() % open.len() as u64) as usize
                } else {
                    open.len() - 1
                };
                let tk = open.swap_remove(j);
                let (op, arg) = tk.pending;
                let v = i.store.data_mut().answer(op, arg);
                i.store.data_mut().result = v;
                let c0 = if timed { tsc() } else { 0 };
                let base = blob.call(&mut i.store, tk.blob.len() as i32).unwrap() as usize;
                mem.data_mut(&mut i.store)[base..base + tk.blob.len()].copy_from_slice(&tk.blob);
                let fp = unpack
                    .call(&mut i.store, (tk.blob.len() as i32, tk.off))
                    .unwrap();
                if timed {
                    t_unpack += tsc() - c0;
                }
                resume.call(&mut i.store, fp).unwrap();
                step(
                    fp,
                    tk,
                    i,
                    &mut open,
                    &mut pool,
                    &mut bad,
                    &mut done,
                    &mut awaits,
                    &mut t_pack,
                    &mut maxb,
                );
            }
        }
        let el = t.elapsed();
        assert_eq!(bad, 0, "{f} gave wrong results");
        if !timed {
            times.push(per(el, ids.len() as u64));
        } else {
            parts = (
                t_pack as f64 / awaits as f64,
                t_unpack as f64 / awaits as f64,
                awaits / ids.len() as u64,
                maxb,
            );
        }
    }
    let ghz = tsc_ghz();
    let med = median(times);
    println!(
        "async {f}, every await suspends{}: {med:.0} ns per call ({} awaits, frame up to {} bytes); per await: pack + copy out {:.0} ns, blob + copy in + unpack {:.0} ns",
        match (interleave, second) {
            (_, Some(n)) => format!(" (n = {n})"),
            (true, _) => ", tasks interleaved in random order".to_string(),
            _ => ", one task at a time".to_string(),
        },
        parts.2,
        parts.3,
        parts.0 / ghz,
        parts.1 / ghz
    );
}

fn tsc() -> u64 {
    // SAFETY: `_rdtsc` reads the time stamp counter and has no preconditions.
    unsafe { core::arch::x86_64::_rdtsc() }
}

fn tsc_ghz() -> f64 {
    let t = Instant::now();
    let c = tsc();
    while t.elapsed().as_millis() < 50 {}
    (tsc() - c) as f64 / t.elapsed().as_nanos() as f64
}

fn code_sizes(name: &str, wasm: &[u8], funcs: &[&str]) {
    use wasmparser::{Parser, Payload};
    let mut nimp = 0u32;
    let mut exports = std::collections::HashMap::new();
    let mut bodies = vec![];
    for p in Parser::new(0).parse_all(wasm) {
        match p.unwrap() {
            Payload::ImportSection(s) => {
                for i in s.into_imports() {
                    let _ = i.unwrap();
                    nimp += 1;
                }
            }
            Payload::ExportSection(s) => {
                for e in s {
                    let e = e.unwrap();
                    exports.insert(e.name.to_string(), e.index);
                }
            }
            Payload::CodeSectionEntry(b) => {
                let r = b.range();
                bodies.push((r.end - r.start) as usize)
            }
            _ => {}
        }
    }
    let total: usize = bodies.iter().sum();
    let helpers: usize = bodies[..tsw::RUNTIME_HELPERS].iter().sum();
    let mut parts = vec![];
    for f in funcs {
        let mut s = 0;
        for suffix in ["", "$resume", "$result"] {
            if let Some(ix) = exports.get(&format!("{f}{suffix}")) {
                s += bodies[(*ix - nimp) as usize];
            }
        }
        parts.push(format!("{f} {s}"));
    }
    println!(
        "{name}: module {} bytes, code {total} (runtime helpers {helpers}); {}",
        wasm.len(),
        parts.join(", ")
    );
}

fn business(engine: &Engine, l: &Linker<Host>) {
    println!("== business.ts (classes, result unions) against native Rust");
    let m = Module::new(engine, compile("business.ts")).unwrap();
    let mut i = Inst::new(engine, &m, l);
    let run = i.f::<i64, i64>("run");
    let reset = i.f::<(), ()>("__reset");
    for n in [1i64, 10, 1000, 100_000, 100_000] {
        reset.call(&mut i.store, ()).unwrap();
        let t = Instant::now();
        let got = run.call(&mut i.store, n).unwrap();
        let el = t.elapsed();
        let t2 = Instant::now();
        let want = native_business(n);
        let el2 = t2.elapsed();
        println!(
            "run({n}): {} ({:.2} ms wasm, {:.2} ms native)",
            if got == want {
                "same as native"
            } else {
                "DIFFERENT"
            },
            el.as_secs_f64() * 1e3,
            el2.as_secs_f64() * 1e3
        );
    }
    let mb = i.mem().data_size(&i.store) as f64 / 1048576.0;
    println!(
        "wasm memory after the runs: {mb:.1} MB (the second 100000 run reuses memory already grown by the first)"
    );
}

fn native_business(n: i64) -> i64 {
    struct Inv {
        customer: i64,
        q: Vec<i64>,
        p: Vec<i64>,
        disc: i64,
        closed: bool,
    }
    impl Inv {
        fn total(&self) -> i64 {
            let s: i64 = self.q.iter().zip(&self.p).map(|(a, b)| a * b).sum();
            s - rhe(s * self.disc, 10000)
        }
        fn add(&mut self, q: i64, p: i64) -> Result<i64, i64> {
            if self.closed {
                return Err(1);
            }
            if q <= 0 {
                return Err(2);
            }
            if p < 0 {
                return Err(3);
            }
            self.q.push(q);
            self.p.push(p);
            Ok(self.total())
        }
        fn set_disc(&mut self, bp: i64) -> Result<i64, i64> {
            if !(0..=5000).contains(&bp) {
                return Err(4);
            }
            self.disc = bp;
            Ok(self.total())
        }
    }
    let (mut ok, mut sum, mut errs) = (0i64, 0i64, [0i64; 5]);
    let mut rec = |r: Result<i64, i64>, ok: &mut i64, sum: &mut i64| match r {
        Ok(t) => {
            *ok += 1;
            *sum += t;
        }
        Err(c) => errs[c as usize] += 1,
    };
    for i in 0..n {
        let mut inv = Inv {
            customer: i % 97,
            q: vec![],
            p: vec![],
            disc: 0,
            closed: false,
        };
        let mut last = Ok(0);
        for k in 0..1 + i % 5 {
            let q = (i * 7 + k * 3) % 11 - 1;
            let p = (i * 13 + k * 5) % 1000 - 3;
            match inv.add(q, p) {
                Err(c) => {
                    last = Err(c);
                    break;
                }
                Ok(t) => last = Ok(t),
            }
        }
        rec(last, &mut ok, &mut sum);
        let d = inv.set_disc((i * 37) % 6000);
        rec(d, &mut ok, &mut sum);
        inv.closed = true;
        assert!(inv.add(1, 1).is_err());
        sum += inv.q.len() as i64 + inv.customer;
    }
    let mut c = ok.wrapping_mul(1000003).wrapping_add(sum);
    for e in errs {
        c = c.wrapping_mul(31).wrapping_add(e);
    }
    c
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("check") => {
            for f in &args[2..] {
                let src = std::fs::read_to_string(f).unwrap();
                match tsw::compile(&src) {
                    Ok(o) => println!("ok    {f} {} bytes", o.wasm.len()),
                    Err(e) => println!("error {f} {e}"),
                }
            }
            return;
        }
        Some("dump") => {
            use wasmparser::{Parser, Payload};
            let w = compile(&args[2]);
            let want: String = args[3].clone();
            let mut nimp = 0u32;
            let mut target = None;
            let mut k = 0u32;
            for p in Parser::new(0).parse_all(&w) {
                match p.unwrap() {
                    Payload::ImportSection(s) => {
                        for i in s.into_imports() {
                            let i = i.unwrap();
                            println!("import {} = {}", nimp, i.name);
                            nimp += 1;
                        }
                    }
                    Payload::ExportSection(s) => {
                        for e in s {
                            let e = e.unwrap();
                            println!("export {} = {}", e.name, e.index);
                            if e.name == want {
                                target = Some(e.index);
                            }
                        }
                    }
                    Payload::CodeSectionEntry(b) => {
                        if Some(k + nimp) == target {
                            let mut depth = 0usize;
                            for op in b.get_operators_reader().unwrap() {
                                let op = op.unwrap();
                                let s = format!("{op:?}");
                                if s.starts_with("End") || s.starts_with("Else") {
                                    depth = depth.saturating_sub(1);
                                }
                                println!("{}{}", "  ".repeat(depth), s);
                                if s.starts_with("Block")
                                    || s.starts_with("Loop")
                                    || s.starts_with("If")
                                    || s.starts_with("Else")
                                {
                                    depth += 1;
                                }
                            }
                        }
                        k += 1;
                    }
                    _ => {}
                }
            }
            return;
        }
        Some("one") => {
            let engine = Engine::default();
            let l = linker(&engine);
            let m = Module::new(&engine, compile("async.ts")).unwrap();
            let mut i = Inst::new(&engine, &m, &l);
            i.store.data_mut().ready = false;
            let f: &'static str = Box::leak(args[2].clone().into_boxed_str());
            let a_: Vec<i64> = args[3..].iter().map(|x| x.parse().unwrap()).collect();
            let mut a = Async::new(&mut i, false);
            let (mut t, mut r) = a.start(f, &a_);
            while r.is_none() {
                println!(
                    "suspended: pending {:?} blob {} bytes off {} : {:?}",
                    t.pending,
                    t.blob.len(),
                    t.off,
                    t.blob
                        .chunks(8)
                        .map(|c| i64::from_le_bytes(c.try_into().unwrap()))
                        .collect::<Vec<_>>()
                );
                r = a.resume(&mut t);
            }
            let d = data();
            println!("result {:?} native {}", r, Native(&d).run(f, &a_));
            return;
        }
        _ => {}
    }
    let engine = Engine::default();
    let l = linker(&engine);
    let wa = compile("async.ts");
    let ws = compile("sync.ts");
    let we = compile("event.ts");
    let ma = Module::new(&engine, &wa).unwrap();
    let ms = Module::new(&engine, &ws).unwrap();
    let me = Module::new(&engine, &we).unwrap();
    business(&engine, &l);
    correctness(&engine, &ma, &l);
    timing(&engine, &ma, &ms, &me, &l);
    println!("== generated code, bytes of function bodies");
    code_sizes(
        "async.ts",
        &wa,
        &["quoteFlat", "quote", "pick", "batch", "cart"],
    );
    code_sizes("sync.ts", &ws, &["quoteFlat"]);
    code_sizes("event.ts", &we, &["onOrder", "onCustomer", "onRate"]);
}
