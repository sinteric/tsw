use wasm_encoder::MemArg;

pub(crate) const ZERO_ADDR: i32 = 8;
pub(crate) const RET_AREA: i32 = 16;
pub(crate) const G_HEAP: u32 = 0;
pub(crate) const G_HEAP_BASE: u32 = 1;
pub(crate) const G_FROM_LO: u32 = 2;
pub(crate) const G_FROM_HI: u32 = 3;
pub(crate) const G_TO: u32 = 4;
pub(crate) const G_LIVE_LO: u32 = 5;
pub(crate) const G_LIVE_HI: u32 = 6;
pub(crate) const F_ALLOC: u32 = 0;
pub(crate) const F_RESERVE: u32 = 1;
pub(crate) const F_RESET: u32 = 2;
pub(crate) const F_FWD: u32 = 3;
pub(crate) const F_SCAN: u32 = 4;
pub(crate) const F_GC: u32 = 5;
pub(crate) const F_RELF: u32 = 6;
pub(crate) const F_RSCAN: u32 = 7;
pub(crate) const F_PACK: u32 = 8;
pub(crate) const F_BLOB: u32 = 9;
pub(crate) const F_UNPACK: u32 = 10;
pub(crate) const F_CONCAT: u32 = 11;
pub(crate) const F_STREQ: u32 = 12;
pub(crate) const F_SLEN: u32 = 13;
pub(crate) const F_ITOS: u32 = 14;
pub(crate) const F_FTOS: u32 = 15;
pub(crate) const F_MULSHIFT: u32 = 16;
pub(crate) const F_MP5: u32 = 17;
pub(crate) const F_FPUSH: u32 = 18;
pub(crate) const F_REALLOC: u32 = 19;
pub(crate) const F_UTF8: u32 = 20;
pub(crate) const F_LIFT_STR: u32 = 21;
pub(crate) const F_HOLD: u32 = 22;
pub(crate) const F_COMPACT: u32 = 23;
pub(crate) const F_CPAT: u32 = 24;
pub(crate) const F_SCMP: u32 = 25;
pub(crate) const F_SBYTE: u32 = 26;
pub(crate) const F_SUNITS: u32 = 27;
pub(crate) const F_SFIND: u32 = 28;
pub(crate) const F_SAT: u32 = 29;
pub(crate) const F_SSUB: u32 = 30;
pub(crate) const F_SSLICE: u32 = 31;
pub(crate) const F_ISWS: u32 = 32;
pub(crate) const F_STRIM: u32 = 33;
pub(crate) const F_SSPLIT: u32 = 34;
pub(crate) const F_SJOIN: u32 = 35;
pub(crate) const F_SPAD: u32 = 36;
pub(crate) const F_SREPEAT: u32 = 37;
pub(crate) const F_SCASE: u32 = 38;
pub(crate) const F_CMAP: u32 = 39;
pub(crate) const F_CLOOK: u32 = 40;
pub(crate) const F_CCLASS: u32 = 41;
pub(crate) const F_SIGMA: u32 = 42;
pub(crate) const F_SRET: u32 = 43;
pub(crate) const F_SETU: u32 = 44;
pub(crate) const F_SIZE: u32 = 45;
pub(crate) const F_ULIM: u32 = 46;
pub(crate) const F_THAW: u32 = 47;
pub(crate) const F_WMUL: u32 = 48;
pub(crate) const F_WDIV: u32 = 49;
pub(crate) const F_WADD: u32 = 50;
pub(crate) const F_WSUB: u32 = 51;
pub(crate) const F_WCMP: u32 = 52;
pub(crate) const F_WTOP: u32 = 53;
pub(crate) const F_WSET: u32 = 54;
pub(crate) const F_WPOW: u32 = 55;
pub(crate) const F_WADDK: u32 = 56;
pub(crate) const F_DPACK: u32 = 57;
pub(crate) const F_DADD: u32 = 58;
pub(crate) const F_DMUL: u32 = 59;
pub(crate) const F_DDIV: u32 = 60;
pub(crate) const F_DCMP: u32 = 61;
pub(crate) const F_DROUND: u32 = 62;
pub(crate) const F_DTOS: u32 = 63;
pub(crate) const F_DPARSE: u32 = 64;
pub(crate) const F_DFROM: u32 = 65;
pub(crate) const F_DSIGN: u32 = 66;
pub(crate) const F_DFIX: u32 = 67;
pub(crate) const F_TOFIXED: u32 = 68;
pub(crate) const F_PINT: u32 = 69;
pub(crate) const F_PNUM: u32 = 70;
pub(crate) const N_HELPERS: u32 = 71;
pub(crate) const G_RMODE: u32 = 7;
pub(crate) const G_RLO: u32 = 8;
pub(crate) const G_RHI: u32 = 9;
pub(crate) const G_RBASE: u32 = 10;
pub(crate) const G_FNS: u32 = 11;
pub(crate) const G_HELD_LO: u32 = 12;
pub(crate) const G_INBOX: u32 = 13;
pub(crate) const G_INBOX_LEN: u32 = 14;
pub(crate) const G_SITE: u32 = 15;
pub(crate) const INBOX_LEN: i32 = 16 * 1024;
pub(crate) const ENV_TID: i32 = 1 << 20;
pub(crate) const PACK_BIT: i32 = i32::MIN;
pub(crate) const TID_RAW: i32 = 0;
pub(crate) const STR_HEAD: i32 = 8;
pub(crate) const MAX_UNITS: i32 = 536_870_888;
pub(crate) const MAX_BYTES: i32 = 3 * MAX_UNITS;
pub(crate) const TID_FWD: i32 = -1;

pub(crate) fn ma(off: u32, align: u32) -> MemArg {
    MemArg {
        offset: off as u64,
        align,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}
