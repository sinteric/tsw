use std::any::TypeId;
use std::marker::PhantomData;
use std::ptr::NonNull;

pub trait Scope: 'static {
    type Cx<'a>;
}

pub(crate) struct Own<S>(PhantomData<S>);

impl<S: 'static> Scope for Own<S> {
    type Cx<'a> = S;
}

#[derive(Clone, Copy)]
pub(crate) struct Lent {
    ty: TypeId,
    ptr: NonNull<()>,
}

#[expect(
    unsafe_code,
    reason = "a program stays Send while it can hold a lent scope's address"
)]
// SAFETY: A slot holds a `Lent` only while `lend` runs, and `lend` runs only
// inside a `Program` or `Cx` method that runs guest code on the calling
// thread and gives no caller code a `&mut Program` meanwhile, and a `Cx`,
// which holds a `dyn Guest` and is not `Send`, never leaves the host function
// that got it. So the program can move to another thread only while every
// slot is empty, and no other thread reaches the address.
unsafe impl Send for Lent {}

pub(crate) trait Slot {
    fn slot(&mut self) -> &mut Option<Lent>;
}

struct Restore<'c, C: Slot> {
    cx: &'c mut C,
    before: Option<Lent>,
}

impl<C: Slot> Drop for Restore<'_, C> {
    fn drop(&mut self) {
        *self.cx.slot() = self.before;
    }
}

pub(crate) fn lend<C: Slot, S: Scope, X>(
    cx: &mut C,
    v: &mut S::Cx<'_>,
    body: impl FnOnce(&mut C) -> X,
) -> X {
    let lent = Lent {
        ty: TypeId::of::<S>(),
        ptr: NonNull::from(v).cast(),
    };
    let before = cx.slot().replace(lent);
    let r = Restore { cx, before };
    body(r.cx)
}

pub(crate) fn lent<C: Slot, S: Scope, R>(
    cx: &mut C,
    f: impl FnOnce(&mut S::Cx<'_>, &mut C) -> R,
) -> Option<R> {
    let lent = cx.slot().filter(|l| l.ty == TypeId::of::<S>())?;
    *cx.slot() = None;
    let r = Restore {
        cx,
        before: Some(lent),
    };
    Some(f(reach::<S>(lent.ptr), r.cx))
}

pub(crate) fn owned<C: Slot, S: 'static>(cx: &mut C) -> Option<&mut S> {
    let lent = cx.slot().filter(|l| l.ty == TypeId::of::<Own<S>>())?;
    Some(reach::<Own<S>>(lent.ptr))
}

#[expect(
    unsafe_code,
    reason = "a lent scope borrows the caller's value for one call, which a store's data cannot name"
)]
fn reach<'r, 'x, S: Scope>(ptr: NonNull<()>) -> &'r mut S::Cx<'x> {
    // SAFETY: Only `lend` puts a `Lent` in a slot. It takes `ptr` from a
    // `&mut S::Cx<'_>` that stays borrowed until `lend` returns, and its
    // `Restore` takes the `Lent` out of the slot before that, on return and
    // on unwind, so `ptr` points to a live `S::Cx` whenever a slot holds it,
    // and the `TypeId` of `S` that both callers check names its type. No two
    // `&mut` to it are live at once: `lent` empties the slot while its
    // closure holds one, and `owned` ties its `&mut S` to the borrow of the
    // slot's owner, which a nested call needs mutably to run. `lent` gives
    // the value only to a closure that works for every lifetime `'x`, so the
    // closure cannot keep it or store a shorter borrow in it, and `owned`
    // gives an `S: 'static`, whose type holds no borrow.
    unsafe { ptr.cast::<S::Cx<'x>>().as_mut() }
}

#[cfg(test)]
mod tests {
    use super::{Lent, Scope, Slot, lend, lent, owned};

    #[derive(Default)]
    struct Fake {
        slot: Option<Lent>,
    }

    impl Slot for Fake {
        fn slot(&mut self) -> &mut Option<Lent> {
            &mut self.slot
        }
    }

    struct Words;

    impl Scope for Words {
        type Cx<'a> = (&'a mut Vec<String>, &'a mut u32);
    }

    struct Count;

    impl Scope for Count {
        type Cx<'a> = u32;
    }

    fn push(cx: &mut Fake, w: &'static str) -> Option<usize> {
        lent::<_, Words, _>(cx, |(ws, n), _| {
            ws.push(w.to_owned());
            **n += 1;
            ws.len()
        })
    }

    fn times_ten(cx: &mut Fake) -> Option<u32> {
        lent::<_, Count, _>(cx, |c, _| {
            *c *= 10;
            *c
        })
    }

    #[test]
    fn a_lent_borrow_is_reached_for_the_call_and_gone_after() {
        let mut fake = Fake::default();
        let mut words = vec!["a".to_owned()];
        let mut n = 0;
        {
            let mut v = (&mut words, &mut n);
            let got = lend::<_, Words, _>(&mut fake, &mut v, |cx| (push(cx, "b"), push(cx, "c")));
            assert_eq!(got, (Some(2), Some(3)), "both pushes reach the lent words");
        }
        assert!(fake.slot.is_none(), "the slot is empty once the lend ends");
        assert_eq!(push(&mut fake, "d"), None, "no lend, no words");
        assert_eq!(
            words,
            ["a", "b", "c"],
            "the pushes landed in the caller's vec"
        );
        assert_eq!(n, 2, "both pushes counted");
    }

    #[test]
    fn another_type_does_not_reach_the_lent_value() {
        let mut fake = Fake::default();
        let mut c = 7_u32;
        let got = lend::<_, Count, _>(&mut fake, &mut c, |cx| {
            (push(cx, "x"), lent::<_, Count, _>(cx, |c, _| *c))
        });
        assert_eq!(got, (None, Some(7)), "only the lent type reaches it");
    }

    #[test]
    fn the_slot_is_empty_while_a_closure_holds_the_value() {
        let mut fake = Fake::default();
        let mut c = 1_u32;
        let inner = lend::<_, Count, _>(&mut fake, &mut c, |cx| {
            lent::<_, Count, _>(cx, |c, cx| {
                *c += 1;
                lent::<_, Count, _>(cx, |c, _| *c)
            })
        });
        assert_eq!(inner, Some(None), "a nested reach finds nothing");
        assert_eq!(c, 2, "the outer closure changed the value");
    }

    #[test]
    fn a_closure_lends_its_value_again_to_a_nested_call() {
        let mut fake = Fake::default();
        let mut c = 1_u32;
        let got = lend::<_, Count, _>(&mut fake, &mut c, |cx| {
            lent::<_, Count, _>(cx, |c, cx| {
                *c += 1;
                let inner = lend::<_, Count, _>(cx, c, times_ten);
                (inner, *c)
            })
        });
        assert_eq!(
            got,
            Some((Some(20), 20)),
            "the nested call reached the same value"
        );
        assert_eq!(
            lend::<_, Count, _>(&mut fake, &mut c, |cx| lent::<_, Count, _>(cx, |c, _| *c)),
            Some(20),
            "the value is back in the slot after the nested lend"
        );
    }

    #[test]
    fn an_owned_value_is_reached_by_its_type() {
        let mut fake = Fake::default();
        let mut s = String::from("ab");
        let got = lend::<_, super::Own<String>, _>(&mut fake, &mut s, |cx| {
            if let Some(s) = owned::<_, String>(cx) {
                s.push('c');
            }
            (
                owned::<_, u32>(cx).is_none(),
                owned::<_, String>(cx).map(|s| s.len()),
            )
        });
        assert_eq!(got, (true, Some(3)), "a String scope, not a u32 one");
        assert_eq!(s, "abc", "the push landed in the caller's string");
    }

    #[test]
    fn the_slot_is_restored_when_a_call_unwinds() {
        let mut fake = Fake::default();
        let mut c = 3_u32;
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lend::<_, Count, _>(&mut fake, &mut c, |cx| {
                lent::<_, Count, _>(cx, |_, _| panic!("a host function panics"))
            })
        }));
        assert!(caught.is_err(), "the panic came through");
        assert!(fake.slot.is_none(), "no address is left behind");
        let mut d = 4_u32;
        let got = lend::<_, Count, _>(&mut fake, &mut d, |cx| {
            let outer = lent::<_, Count, _>(cx, |c, _| *c);
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                lent::<_, Count, _>(cx, |_, _| panic!("again"))
            }));
            (outer, caught.is_err(), lent::<_, Count, _>(cx, |c, _| *c))
        });
        assert_eq!(
            got,
            (Some(4), true, Some(4)),
            "the value is back after the panic"
        );
    }
}
