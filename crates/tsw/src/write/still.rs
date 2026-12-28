use crate::check::{Checked, PATTERN};
use crate::ir::{Func, Shape, Src};
use crate::library::DATES;
use crate::types::{Ro, Ty};

pub(crate) fn keeps_what_changes(checked: &Checked, f: &Func) -> bool {
    let Shape::Value { caps, changes, .. } = &f.shape else {
        return false;
    };
    caps.iter().any(|c| match c.src {
        Src::Me => false,
        Src::Cell(_) => *changes,
        Src::Value(_) => may_change(checked, &f.locals[c.inner].ty),
    })
}

pub(crate) fn may_change(checked: &Checked, t: &Ty) -> bool {
    changes_in(checked, t, &mut vec![])
}

fn changes_in(checked: &Checked, t: &Ty, seen: &mut Vec<(usize, Ro)>) -> bool {
    let mut any = |t: &Ty| changes_in(checked, t, seen);
    match t {
        Ty::Mix(all) => all.iter().any(any),
        Ty::Null(t, _) => any(t),
        Ty::Array(el, seal, _) => !seal.readonly() || any(el),
        Ty::Struct(st, ro) => object_changes(checked, (*st, *ro), seen),
        Ty::Union(_, ro) | Ty::Cases(_, _, ro) => {
            let all = checked.types.members(t);
            all.iter().any(|st| any(&Ty::Struct(*st, *ro)))
        }
        _ => false,
    }
}

fn object_changes(checked: &Checked, (st, ro): (usize, Ro), seen: &mut Vec<(usize, Ro)>) -> bool {
    if seen.contains(&(st, ro)) {
        return false;
    }
    seen.push((st, ro));
    let t = &checked.types;
    let part = |t: &Ty| if ro == Ro::Mut { t.clone() } else { t.deep() };
    if let Some(own) = &t.structs[st].own {
        if own.kind == PATTERN || DATES.contains(&own.kind) {
            return false;
        }
        let kept = ro == Ro::Deep || own.seal.readonly() || own.kind.starts_with("Readonly");
        let mut args = own.args.iter();
        return !kept || args.any(|t| changes_in(checked, &part(t), seen));
    }
    let mut fields = t.fields(st).iter().enumerate();
    fields.any(|(i, (_, field))| {
        ro != Ro::Deep && !t.field_kept(st, i) || changes_in(checked, &part(field), seen)
    })
}
