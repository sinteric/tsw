use oxc_ast::ast::{
    ArrayAssignmentTargetElement, ArrayPattern, ArrayPatternElement, AssignmentTarget,
    AssignmentTargetMaybeDefault, AssignmentTargetProperty, BindingPattern, Expression,
    ObjectAssignmentTarget, ObjectPattern, PropertyKey, SimpleAssignmentTarget,
};

use super::{Printer, R};

impl Printer<'_> {
    pub(super) fn pattern(&mut self, p: &BindingPattern) -> R {
        match p {
            BindingPattern::BindingIdentifier(b) => self.w(&b.name),
            BindingPattern::ObjectPattern(o) => self.object_pattern(o)?,
            BindingPattern::ArrayPattern(a) => self.array_pattern(a)?,
            BindingPattern::AssignmentPattern(a) => {
                self.pattern(&a.left)?;
                self.or(Some(&a.right))?;
            }
        }
        Ok(())
    }

    fn or(&mut self, or: Option<&Expression>) -> R {
        self.w(" = ");
        match or {
            Some(e) => self.expr(e),
            None => {
                self.w("null");
                Ok(())
            }
        }
    }

    fn key(&mut self, k: &PropertyKey) -> R {
        if let PropertyKey::StaticStringLiteral(k) = k {
            self.w(&super::json_string(k.value.as_str().unwrap_or("")));
            self.w(": ");
            return Ok(());
        }
        if let Some(n) = super::number_key(k) {
            self.w(&format!("[{n}]: "));
            return Ok(());
        }
        let PropertyKey::StaticIdentifier(k) = k else {
            return Err("a key in a pattern is not a plain name".into());
        };
        self.field(&k.name)
    }

    fn field(&mut self, name: &str) -> R {
        if name == "length" {
            return Err("`length` in a pattern is not printed".into());
        }
        self.w(name);
        self.w(": ");
        Ok(())
    }

    fn object_pattern(&mut self, o: &ObjectPattern) -> R {
        self.w("{ ");
        for p in &o.properties {
            self.key(&p.key)?;
            self.pattern(&p.value)?;
            self.w(", ");
        }
        if let Some(r) = &o.rest {
            self.w("...");
            self.pattern(&r.argument)?;
        }
        self.w("}");
        Ok(())
    }

    fn array_pattern(&mut self, a: &ArrayPattern) -> R {
        self.w("[");
        for el in &a.elements {
            match el {
                ArrayPatternElement::Elision(_) => {}
                ArrayPatternElement::AssignmentPattern(a) => {
                    self.pattern(&a.left)?;
                    self.or(Some(&a.right))?;
                }
                el => {
                    self.pattern(el.to_binding_pattern())?;
                    self.or(None)?;
                }
            }
            self.w(", ");
        }
        if let Some(r) = &a.rest {
            self.w("...");
            self.pattern(&r.argument)?;
        }
        self.w("]");
        Ok(())
    }

    pub(super) fn target(&mut self, t: &AssignmentTarget) -> R {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(a) => {
                self.w("[");
                for el in &a.elements {
                    self.element_target(el)?;
                    self.w(", ");
                }
                if let Some(r) = &a.rest {
                    self.w("...");
                    self.target(&r.target)?;
                }
                self.w("]");
                Ok(())
            }
            AssignmentTarget::ObjectAssignmentTarget(o) => self.object_target(o),
            AssignmentTarget::ComputedMemberExpression(c) => {
                self.w("__at(");
                self.expr(&c.object)?;
                self.w(", ");
                self.expr(&c.expression)?;
                self.w(").v");
                Ok(())
            }
            t => {
                let simple: &SimpleAssignmentTarget = t.to_simple_assignment_target();
                self.simple_target(simple)
            }
        }
    }

    fn element_target(&mut self, el: &ArrayAssignmentTargetElement) -> R {
        match el {
            ArrayAssignmentTargetElement::Elision(_) => Ok(()),
            ArrayAssignmentTargetElement::AssignmentTargetWithDefault(d) => {
                self.target(&d.binding)?;
                self.or(Some(&d.init))
            }
            el => {
                self.target(el.to_assignment_target())?;
                self.or(None)
            }
        }
    }

    fn object_target(&mut self, o: &ObjectAssignmentTarget) -> R {
        self.w("{ ");
        for p in &o.properties {
            match p {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                    self.field(&p.binding.name)?;
                    self.w(&p.binding.name);
                }
                AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                    self.key(&p.name)?;
                    match &p.binding {
                        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(_) => {
                            return Err("a default for a field is not printed".into());
                        }
                        t => self.target(t.to_assignment_target())?,
                    }
                }
            }
            self.w(", ");
        }
        if let Some(r) = &o.rest {
            self.w("...");
            self.target(&r.target)?;
        }
        self.w("}");
        Ok(())
    }
}
