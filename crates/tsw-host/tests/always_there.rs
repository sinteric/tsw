use tsw::TrapKind;
use tsw_host::{Engine, Error, Host, Program, Stop};

const SRC: &str = r#"
export function sums(at: i64): string {
  const rows = [[1, 2], [3, 4]];
  const last = rows[at];
  const next = rows[at + 1];
  const out = [`${last!.join()} ${rows[0]![at]! + 1}`];
  if (at < 1) out.push(`${next!.join("+")}`);
  return out.join(" ");
}
"#;

fn program(e: Engine) -> Program<()> {
    let mut host = Host::<()>::new(e);
    host.export::<(i64,), String>("sums");
    let out = tsw::compile_for(SRC, &host.world().expect("a world")).expect("compiles");
    host.instantiate(&out, ()).expect("starts")
}

#[test]
fn a_missing_element_stops_only_where_it_is_needed() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut sums = |at: i64| p.call::<_, String>("sums", (at,));
        assert_eq!(sums(0).expect("runs"), "1,2 2 3+4", "{e:?}");
        assert_eq!(sums(1).expect("`next` is not used"), "3,4 3", "{e:?}");
        let Err(Error::Trap(trap)) = sums(2) else {
            panic!("a row that is not there stops the program");
        };
        let site = trap.site.expect("it has a place");
        assert_eq!(&SRC[site.start..site.end], "last!", "{e:?}");
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
    }
}
