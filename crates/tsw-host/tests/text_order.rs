use tsw_host::{Cx, Engine, Error, GuestFn, Host, Kept, Program};

const SRC: &str = r#"
export function sorted(names: string[]): string[] {
  return names.toSorted((a, b) => a.localeCompare(b));
}
export function order(a: string, b: string): i64 {
  return a.localeCompare(b);
}
export function many(names: string[], n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    for (const [k, name] of names.entries()) {
      sum += name.localeCompare(names[(k + 1) % names.length] ?? "");
    }
  }
  return sum;
}
export function kept(): void {
  const names = ["Zo\u00eb", "\u00c9mile", "emil"];
  later((more) => [...names, more].toSorted((a, b) => a.localeCompare(b)).join());
}
declare function later(f: (more: string) => string): void;
"#;
const MEMORY: usize = 2 << 20;

type Later = Vec<Kept<(String,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(String,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn names_are_sorted_as_people_expect() {
    let names = "Zoë|zebra|Émile|emil|Eve|나|가나|김|résumé|resume|Resume|a10|a2|_x|-y| z|李|Łódź|Lodz|ÅB|ab";
    let want = " z|_x|-y|a10|a2|ab|ÅB|emil|Émile|Eve|Lodz|Łódź|resume|Resume|résumé|zebra|Zoë|가나|김|나|李";
    for e in Engine::ALL {
        let mut p = program(*e);
        let names: Vec<String> = names.split('|').map(str::to_owned).collect();
        let got: Vec<String> = p.call("sorted", (names,)).expect("it runs");
        assert_eq!(got.join("|"), want, "{e:?}");
    }
}

#[test]
fn a_kept_function_sorts_too() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("kept", ()).expect("it runs");
        let f = p.data_mut().remove(0);
        let got: String = p.run(&f, ("\u{c9}ric".to_owned(),)).expect("it runs");
        assert_eq!(got, "emil,Émile,Éric,Zoë", "{e:?}");
    }
}

#[test]
fn marks_are_compared_in_place_and_leave_no_memory_behind() {
    let names = [
        "Nguye\u{302}\u{303}n",
        "Nguy\u{1ec5}n",
        "Đặng",
        "เกาะ",
        "เก่า",
        "แม่น้ำ",
        "हिन्दी",
        "क्षेत्र",
        "தமிழ்",
        "مُحَمَّد",
        "محمد",
        "שָׁלוֹם",
        "שלום",
        "\u{1100}\u{1161}\u{11a8}",
        "각",
        "Ångström",
        "l·l",
    ];
    for e in Engine::ALL {
        let mut p = program(*e);
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        p.set_budget(Some(100_000));
        p.call::<_, i64>("many", (names, 4_000_i64))
            .expect("it stays within the limit");
    }
}

#[test]
fn marks_in_any_order_are_one_text() {
    let same = [
        ("a\u{301}\u{323}", "a\u{323}\u{301}"),
        ("\u{1ec7}", "e\u{302}\u{323}"),
        ("\u{f73}\u{327}", "\u{327}\u{f71}\u{f72}"),
        (
            "\u{fb3}\u{1dd5}\u{11100}\u{f72}",
            "\u{fb3}\u{f72}\u{1dd5}\u{11100}",
        ),
        ("\u{16d67}\u{16d68}", "\u{16d68}\u{16d67}"),
    ];
    for e in Engine::ALL {
        let mut p = program(*e);
        for (a, b) in same {
            for (more, want) in [("", 0_i64), ("a", 1), ("é", -1)] {
                let a = format!("{a}{more}{}", if want > 0 { "b" } else { "" });
                let b = format!("{b}{more}{}", if want < 0 { "z" } else { "" });
                let got: i64 = p.call("order", (a.clone(), b.clone())).expect("it runs");
                assert_eq!(
                    got,
                    want,
                    "{e:?}: {} {}",
                    a.escape_unicode(),
                    b.escape_unicode()
                );
            }
        }
    }
}
