use std::rc::Rc;

use crate::ir::{Bit, Expr, FuncId, Kind, LocalId, Stmt, StmtKind, Target};
use crate::library::LIST_TEXT;
use crate::mixes::{every_kind, unfolded};
use crate::types::{Ro, Seal, Ty};
use crate::visit::{each_expr, each_stmt};

use super::json::{Body, Coder, Form, Way, again};
use super::{C, Check, RECORD};

const NO_TEXT: &str = "[object Object]";
const READ: [Form; 5] = [
    Form::Text,
    Form::Number,
    Form::Flag,
    Form::List,
    Form::Object,
];

pub(crate) struct Late {
    pub(crate) func: FuncId,
    coder: Coder,
    kinds: Option<Vec<Ty>>,
}

impl Late {
    pub(crate) fn new(func: FuncId, coder: Coder) -> Late {
        Late {
            func,
            coder,
            kinds: None,
        }
    }
}

impl Check<'_> {
    pub(crate) fn holds_unknown(&self, t: &Ty) -> bool {
        match t.there() {
            Ty::Unknown | Ty::Made => true,
            Ty::Mix(parts) => parts.contains(&Ty::Made),
            _ => false,
        }
    }

    pub(crate) fn unknown_text(&mut self, x: Expr) -> Expr {
        let x = self.convert(x, &Ty::Unknown);
        self.coded(Way::Text, &Ty::Unknown, vec![x])
    }

    pub(crate) fn write_late(&mut self) -> bool {
        if self.late.is_empty() {
            return false;
        }
        let kinds = self.kinds_put_in();
        let mut wrote = false;
        for i in 0..self.late.len() {
            let late = &mut self.late[i];
            if late.kinds.as_ref() == Some(&kinds) {
                continue;
            }
            late.kinds = Some(kinds.clone());
            let (func, coder) = (late.func, late.coder.clone());
            let sig = Rc::clone(&self.sigs[func]);
            let made = self.json_code(&coder, &sig);
            if let Some(made) = self.told(made) {
                self.done[func] = Some(made);
            }
            wrote = true;
        }
        wrote
    }

    fn kinds_put_in(&self) -> Vec<Ty> {
        let mut given: Vec<Ty> = vec![];
        let mut give = |t: &Ty| {
            if !given.contains(t) {
                given.push(t.clone());
            }
        };
        let whole = every_kind();
        for f in self.done.iter().flatten() {
            each_expr(f, |x| {
                if let Kind::Fit(from) = &x.kind
                    && (*x.ty.there() == Ty::Made || *unfolded(&x.ty).there() == whole)
                    && *unfolded(&from.ty).there() != whole
                {
                    self.t.parts(from.ty.there()).iter().for_each(&mut give);
                }
            });
            each_stmt(f, |s| {
                if let StmtKind::Catch(c) = &s.kind
                    && c.err.is_some()
                {
                    give(&Ty::Struct(self.t.classes[self.t.error].st, Ro::Mut));
                }
            });
        }
        let mut kinds: Vec<Ty> = vec![];
        for t in given {
            if let Some(kind) = self.kind_found(&t)
                && !kinds.contains(&kind)
            {
                kinds.push(kind);
            }
        }
        kinds.sort_by_key(|t| (self.t.sort(t), self.name(t)));
        kinds
    }

    fn kind_found(&self, t: &Ty) -> Option<Ty> {
        Some(match t {
            Ty::Str | Ty::Lits(_) | Ty::Forms(_) => Ty::Str,
            Ty::Num(_) | Ty::Nums(..) => Ty::F64,
            Ty::Bool | Ty::Is(_) => Ty::Bool,
            Ty::Dec => Ty::Dec,
            Ty::Array(..) => Ty::Array(Box::new(Ty::Unknown), Seal::Read, None),
            t if self.t.error_class(t).is_some() => {
                Ty::Struct(self.t.classes[self.t.error].st, Ro::Mut)
            }
            Ty::Struct(st, _) => Ty::Struct(*st, Ro::Deep),
            _ => return None,
        })
    }

    pub(super) fn unknown_reader(&mut self, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let test = self.json_part("tsw$readNull", vec![again(r)])?;
        b.when_return(test, Expr::new(Kind::Null, Ty::Unknown, r.span));
        let form = self.new_local(Ty::I64);
        let read = self.json_part("tsw$readForm", vec![again(r)])?;
        b.add(StmtKind::Let(form, read));
        for own in READ {
            let ty = match own {
                Form::Text => Ty::Str,
                Form::Number => Ty::F64,
                Form::Flag => Ty::Bool,
                Form::List => Ty::arr(Ty::Unknown),
                Form::Object => self.record_type(Ty::Str, Ty::Unknown, r.span)?,
            };
            let test = b.is_form(form, own);
            let one = self.json_read(&ty, again(r))?;
            b.when_return(test, self.convert(one, &Ty::Unknown));
        }
        let args = vec![again(r), b.text("a value")];
        b.add(StmtKind::Throw(self.json_part("tsw$broken", args)?));
        Ok(b.out)
    }

    pub(super) fn unknown_writer(&mut self, w: &Expr, x: LocalId) -> C<Vec<Stmt>> {
        let mut b = Body::new(w.span);
        let nothing = Kind::IsNull(Box::new(b.local(x, &Ty::Unknown)), true);
        let nothing = Expr::new(nothing, Ty::Bool, w.span);
        let mut then = Body::new(w.span);
        let null = b.text("null");
        then.add(StmtKind::Expr(self.library_made(
            "tsw$writePlain",
            vec![Ty::Str],
            vec![again(w), null],
            w.span,
        )?));
        then.add(StmtKind::Return(None));
        b.when(nothing, then);
        for kind in self.kinds_now() {
            let dated = self.dated(&kind).is_some();
            let record = self.t.record(&kind).is_some_and(|own| own.kind == RECORD);
            if matches!(kind, Ty::Struct(..)) && !dated && !record {
                continue;
            }
            let one = b.found(x, &kind);
            let mut then = Body::new(w.span);
            then.add(StmtKind::Expr(self.json_write(&kind, again(w), one)?));
            then.add(StmtKind::Return(None));
            b.when(b.is(x, &kind), then);
        }
        let error = self.library_made("tsw$writeNoClass", vec![], vec![], w.span)?;
        b.add(StmtKind::Throw(error));
        Ok(b.out)
    }

    pub(super) fn unknown_shown(&mut self, x: LocalId, at: &Expr) -> C<Vec<Stmt>> {
        let span = at.span;
        let mut b = Body::new(span);
        let nothing = Kind::IsNull(Box::new(b.local(x, &Ty::Unknown)), true);
        b.when_return(Expr::new(nothing, Ty::Bool, span), b.text("null"));
        for kind in self.kinds_now() {
            let one = b.found(x, &kind);
            let text = match &kind {
                Ty::Str => one,
                Ty::Array(..) => self.library_made(LIST_TEXT, vec![], vec![one], span)?,
                t if self.t.written(t) => {
                    Expr::new(Kind::Template(vec![Bit::Value(one)]), Ty::Str, span)
                }
                t if self.dated(t).is_some() => self.own_text(one)?,
                t if self.t.error_class(t).is_some() => {
                    self.text_by_class(&self.own_texts(t), &|| b.found(x, &kind))
                }
                t => match self.text_method(t) {
                    Some(func) => Expr::new(Kind::Call(func, vec![one]), Ty::Str, span),
                    None => continue,
                },
            };
            b.when_return(b.is(x, &kind), text);
        }
        b.add(StmtKind::Return(Some(b.text(NO_TEXT))));
        Ok(b.out)
    }

    fn text_method(&self, t: &Ty) -> Option<FuncId> {
        let class = self.t.class_of(t)?;
        let func = self.t.class_method(class, "toString")?.func;
        let sig = self.target_sig(Target::Func(func));
        (sig.params.is_empty() && sig.ret == Ty::Str && !sig.asy).then_some(func)
    }

    fn kinds_now(&self) -> Vec<Ty> {
        let kinds = self.late.iter().find_map(|l| l.kinds.clone());
        kinds.unwrap_or_default()
    }
}
