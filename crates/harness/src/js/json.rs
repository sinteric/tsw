use std::fmt::Write as _;

use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, PropertyKey, TSAsExpression,
    TSInterfaceDeclaration, TSLiteral, TSSignature, TSTupleElement, TSType, TSTypeAliasDeclaration,
    TSTypeAnnotation, TSTypeName, TSTypeOperatorOperator, TSTypeParameterDeclaration,
    TSTypeReference,
};
use oxc_span::GetSpan;

use super::{Printer, R, json_string};

type Shape = Result<String, String>;

const WHOLE: [&str; 8] = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"];

fn listed<'a>(shapes: impl Iterator<Item = &'a TSType<'a>>) -> Shape {
    let shapes: Result<Vec<String>, String> = shapes.map(shape).collect();
    Ok(shapes?.join(", "))
}

fn fields(members: &[TSSignature]) -> Shape {
    let mut out = String::from("[\"object\", [");
    for m in members {
        match m {
            TSSignature::TSPropertySignature(p) => {
                let name = match &p.key {
                    PropertyKey::StaticIdentifier(k) => k.name.to_string(),
                    PropertyKey::StaticStringLiteral(k) => {
                        k.value.as_str().unwrap_or("").to_owned()
                    }
                    _ => return Err("a field of a type is not a plain name".into()),
                };
                let Some(ty) = &p.type_annotation else {
                    return Err("a field without a type".into());
                };
                let shape = shape(&ty.type_annotation)?;
                let name = json_string(&name);
                let _ = write!(out, "[{name}, {}, () => {shape}], ", p.optional);
            }
            TSSignature::TSIndexSignature(s) => {
                let shape = shape(&s.type_annotation.type_annotation)?;
                return Ok(format!("[\"record\", null, true, () => {shape}]"));
            }
            other => return Err(format!("cannot describe the member at {:?}", other.span())),
        }
    }
    out.push_str("]]");
    Ok(out)
}

fn reference(r: &TSTypeReference) -> Shape {
    let args: Vec<&TSType> = r
        .type_arguments
        .iter()
        .flat_map(|a| a.params.iter())
        .collect();
    let name = match &r.type_name {
        TSTypeName::IdentifierReference(id) => id.name.as_str(),
        TSTypeName::QualifiedName(q) => {
            let file = q.left.to_string();
            if file == "Temporal" {
                return Ok(format!("[\"date\", Temporal.{}]", q.right.name));
            }
            let args = listed(args.iter().copied())?;
            return Ok(format!("() => {file}.__j_{}({args})", q.right.name));
        }
        TSTypeName::ThisExpression(_) => return Err("`this` as a type is not described".into()),
    };
    match (name, args.as_slice()) {
        ("f64" | "f32" | "decimal", []) => Ok(format!("[\"{name}\"]")),
        (name, []) if WHOLE.contains(&name) => Ok(format!("[\"whole\", \"{name}\"]")),
        ("Array" | "ReadonlyArray", [of]) => Ok(format!("[\"list\", () => {}]", shape(of)?)),
        ("Readonly", [of]) => shape(of),
        ("Record", [keys, of]) => {
            let of = shape(of)?;
            Ok(format!("[\"record\", {}, false, () => {of}]", shape(keys)?))
        }
        ("Map" | "ReadonlyMap", _) => Ok("[\"class\", Map]".into()),
        ("Set" | "ReadonlySet", _) => Ok("[\"class\", Set]".into()),
        ("Error", []) => Ok("[\"class\", __Error]".into()),
        ("Partial", [of]) => Ok(format!("__part({})", shape(of)?)),
        (name, args) => Ok(format!(
            "() => __j_{name}({})",
            listed(args.iter().copied())?
        )),
    }
}

fn number(ty: &TSType) -> Option<f64> {
    let TSType::TSLiteralType(t) = ty else {
        return None;
    };
    match &t.literal {
        TSLiteral::NumericLiteral(n) => Some(n.value),
        TSLiteral::UnaryExpression(u) => match &u.argument {
            Expression::NumericLiteral(n) => Some(-n.value),
            _ => None,
        },
        _ => None,
    }
}

fn among(all: &[&TSType]) -> Option<String> {
    let all: Vec<f64> = all.iter().filter_map(|t| number(t)).collect();
    if all.is_empty() {
        return None;
    }
    let whole = all.iter().all(|v| v.fract() == 0.0);
    let (after, base) = if whole {
        ("n", "\"whole\", \"i64\"")
    } else {
        ("", "\"f64\"")
    };
    let shown: Vec<String> = all.iter().map(|v| format!("{v}{after}")).collect();
    Some(format!("[\"among\", [{}], [{base}]]", shown.join(", ")))
}

fn shape(ty: &TSType) -> Shape {
    Ok(match ty {
        TSType::TSStringKeyword(_) => "[\"text\"]".into(),
        TSType::TSBooleanKeyword(_) => "[\"flag\"]".into(),
        TSType::TSNumberKeyword(_) => "[\"f64\"]".into(),
        TSType::TSNullKeyword(_) => "[\"null\"]".into(),
        TSType::TSUnknownKeyword(_) => "[\"unknown\"]".into(),
        TSType::TSParenthesizedType(t) => shape(&t.type_annotation)?,
        TSType::TSArrayType(t) => format!("[\"list\", () => {}]", shape(&t.element_type)?),
        TSType::TSTypeOperatorType(t) if t.operator == TSTypeOperatorOperator::Readonly => {
            shape(&t.type_annotation)?
        }
        TSType::TSTupleType(t) => {
            let parts = t.element_types.iter().map(|e| match e {
                TSTupleElement::TSNamedTupleMember(m) => m.element_type.to_ts_type(),
                e => e.to_ts_type(),
            });
            format!("[\"tuple\", [{}]]", listed(parts)?)
        }
        TSType::TSUnionType(t) => {
            let (numbers, rest): (Vec<_>, Vec<_>) =
                t.types.iter().partition(|t| number(t).is_some());
            match (among(&numbers), rest.is_empty()) {
                (None, _) => format!("[\"either\", [{}]]", listed(rest.into_iter())?),
                (Some(all), true) => all,
                (Some(all), false) => {
                    format!("[\"either\", [{all}, {}]]", listed(rest.into_iter())?)
                }
            }
        }
        TSType::TSLiteralType(_) if number(ty).is_some() => among(&[ty]).expect("it is a number"),
        TSType::TSFunctionType(_) => "[\"fn\"]".into(),
        TSType::TSTypeLiteral(t) => fields(&t.members)?,
        TSType::TSLiteralType(t) => match &t.literal {
            TSLiteral::StringLiteral(s) => {
                format!("[\"is\", {}]", json_string(s.value.as_str().unwrap_or("")))
            }
            TSLiteral::BooleanLiteral(b) => format!("[\"is\", {}]", b.value),
            _ => return Err("this literal as a type is not described".into()),
        },
        TSType::TSTypeReference(r) => reference(r)?,
        TSType::TSTemplateLiteralType(t) => {
            let texts = t.quasis.iter().map(|q| {
                let text = q.value.cooked.as_ref().and_then(|c| c.as_str());
                json_string(text.unwrap_or(""))
            });
            let texts: Vec<String> = texts.collect();
            let parts = listed(t.types.iter())?;
            format!("[\"form\", [{}], [{parts}]]", texts.join(", "))
        }
        other => return Err(format!("cannot describe the type at {:?}", other.span())),
    })
}

fn names(ps: Option<&TSTypeParameterDeclaration>) -> String {
    let names = ps.iter().flat_map(|p| p.params.iter());
    let names: Vec<String> = names.map(|p| format!("__j_{}_", p.name.name)).collect();
    names.join(", ")
}

impl Printer<'_> {
    fn named_shape(&mut self, name: &str, ps: Option<&TSTypeParameterDeclaration>, shape: Shape) {
        let made = shape.map_or_else(
            |why| format!("throw new Error({})", json_string(&why)),
            |shape| format!("return {shape}"),
        );
        let _ = writeln!(self.out, "function __j_{name}({}) {{", names(ps));
        for p in ps.iter().flat_map(|p| p.params.iter()) {
            let _ = writeln!(self.out, "const __j_{0} = () => __j_{0}_;", p.name.name);
        }
        let _ = writeln!(self.out, "{made};\n}}");
    }

    pub(super) fn alias(&mut self, t: &TSTypeAliasDeclaration) {
        let shape = shape(&t.type_annotation);
        self.named_shape(&t.id.name, t.type_parameters.as_deref(), shape);
    }

    pub(super) fn interface(&mut self, t: &TSInterfaceDeclaration) {
        let shape = if t.extends.is_empty() {
            fields(&t.body.body)
        } else {
            Err("an interface that extends another is not described".into())
        };
        self.named_shape(&t.id.name, t.type_parameters.as_deref(), shape);
    }

    pub(super) fn keep_shape(&mut self, name: &BindingPattern, ty: Option<&TSTypeAnnotation>) {
        if let BindingPattern::BindingIdentifier(id) = name {
            let shape = ty.map_or_else(
                || Err(format!("`{}` has no written type", id.name)),
                |t| shape(&t.type_annotation),
            );
            self.shapes.insert(id.name.to_string(), shape);
        }
    }

    pub(super) fn parse_json(&mut self, c: &CallExpression) -> R {
        let Some([ty]) = c.type_arguments.as_ref().map(|a| a.params.as_slice()) else {
            return Err("`parseJson` is printed with its type written".into());
        };
        let shape = shape(ty)?;
        self.w("__read_json(");
        for a in &c.arguments {
            self.arg(a)?;
        }
        let _ = write!(self.out, ", {shape})");
        Ok(())
    }

    pub(super) fn cast(&mut self, a: &TSAsExpression) -> R {
        let made = shape(&a.type_annotation);
        if matches!(&a.type_annotation, TSType::TSTypeReference(r) if r.type_name.to_string() == "const")
        {
            return self.paren(&a.expression);
        }
        self.w("__as(");
        self.expr(&a.expression)?;
        self.w(&format!(", {})", made?));
        Ok(())
    }

    pub(super) fn json_text(&mut self, args: &[Argument]) -> R {
        let Some(Expression::Identifier(id)) = args.first().and_then(|a| a.as_expression()) else {
            return Err("`JSON.stringify` is printed for a variable with a written type".into());
        };
        let known = self.shapes.get(id.name.as_str()).cloned();
        let shape = known.unwrap_or_else(|| Err(format!("`{}` is not known", id.name)))?;
        let _ = write!(self.out, "__json_text({}, {shape}", id.name);
        for a in args.iter().skip(2) {
            self.w(", ");
            self.arg(a)?;
        }
        self.w(")");
        Ok(())
    }
}
