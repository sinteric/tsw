use tsw::Wit;
use tsw_host::Shape;
use tsw_host::canon::{self, AbiError, Flat, FlatType, Guest, Val};

#[derive(Default)]
struct Bytes {
    mem: Vec<u8>,
}

impl Guest for Bytes {
    type Error = AbiError;

    fn read(&mut self, at: u32, n: u32) -> Result<Vec<u8>, AbiError> {
        let (at, n) = (at as usize, n as usize);
        self.mem
            .get(at..at + n)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| AbiError(format!("{n} bytes at {at} are out of memory")))
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), AbiError> {
        let at = at as usize;
        let end = at + bytes.len();
        if self.mem.len() < end {
            return Err(AbiError(format!("write to {end} is out of memory")));
        }
        self.mem[at..end].copy_from_slice(bytes);
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, AbiError> {
        let at = self.mem.len().next_multiple_of(align as usize);
        self.mem.resize(at + size as usize, 0);
        u32::try_from(at).map_err(|_| AbiError("memory past 4 GiB".into()))
    }
}

fn row() -> Wit {
    Wit::Record(vec![
        ("id".into(), Wit::S64),
        ("name".into(), Wit::String),
        ("done".into(), Wit::Bool),
        (
            "size".into(),
            Wit::Enum("Size".into(), vec!["s".into(), "m".into()]),
        ),
    ])
}

fn a_row(id: i64, name: &str) -> Val {
    Val::Record(vec![
        ("id".into(), Val::S64(id)),
        ("name".into(), Val::Str(name.into())),
        ("done".into(), Val::Bool(id % 2 == 0)),
        ("size".into(), Val::Str("m".into())),
    ])
}

#[test]
fn a_list_of_records_stored_and_loaded_comes_back_the_same() {
    let mut g = Bytes { mem: vec![0; 16] };
    let w = Wit::List(Box::new(row()));
    let v = Val::List(vec![a_row(1, "가나"), a_row(2, "")]);
    canon::store(&mut g, &w, &v, 8).expect("store");
    assert_eq!(canon::load(&mut g, &w, 8).expect("load"), v, "round trip");
}

#[test]
fn records_lay_out_as_the_canonical_abi_says() {
    assert_eq!(
        canon::size_align(&row()),
        (24, 8),
        "s64, string, bool, enum"
    );
    let opt = Wit::Option(Box::new(Wit::S64));
    assert_eq!(
        canon::size_align(&opt),
        (16, 8),
        "the value after its alignment"
    );
    assert_eq!(
        canon::flat(&opt),
        [FlatType::I32, FlatType::I64],
        "discriminant then value"
    );
}

#[test]
fn many_flat_parameters_go_through_memory() {
    let params = vec![Wit::String; 9];
    let (p, r) = canon::import_types(&params, Some(&Wit::String));
    assert_eq!(
        p,
        [FlatType::I32, FlatType::I32],
        "a tuple pointer and a return pointer"
    );
    assert!(r.is_empty(), "the result goes through memory");
    let mut g = Bytes::default();
    let vals: Vec<Val> = (0..9).map(|i| Val::Str(format!("s{i}"))).collect();
    let flat = canon::lower_args(&mut g, &params, &vals).expect("lower");
    assert_eq!(flat.len(), 1, "one pointer");
    let back = canon::lift_args(&mut g, &params, &flat).expect("lift");
    assert_eq!(back, vals, "the same strings");
}

#[test]
fn a_bad_option_byte_or_enum_case_is_an_error() {
    let mut g = Bytes {
        mem: vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    };
    let opt = Wit::Option(Box::new(Wit::S64));
    assert!(canon::load(&mut g, &opt, 0).is_err(), "option byte 2");
    let size = Wit::Enum("Size".into(), vec!["s".into(), "m".into()]);
    assert!(
        canon::from_flat(&mut g, &size, &mut [Flat::I32(2)].iter()).is_err(),
        "case past the last"
    );
}

#[test]
fn rust_values_cross_as_their_wit_shape() {
    let v: Vec<Option<String>> = vec![Some("a".into()), None];
    assert_eq!(
        <Vec<Option<String>>>::wit(),
        Wit::List(Box::new(Wit::Option(Box::new(Wit::String)))),
        "list of option of string"
    );
    let mut g = Bytes::default();
    let w = <Vec<Option<String>>>::wit();
    let flat = canon::lower_args(&mut g, std::slice::from_ref(&w), &[v.to_val()]).expect("lower");
    let back = canon::lift_args(&mut g, &[w], &flat).expect("lift");
    let back =
        <Vec<Option<String>>>::from_val(back.into_iter().next().expect("one")).expect("shape");
    assert_eq!(back, v, "round trip");
    assert!(
        i64::from_val(Val::Bool(true)).is_err(),
        "a bool is not an i64"
    );
}
