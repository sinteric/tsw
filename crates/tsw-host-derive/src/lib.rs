use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitBool, LitStr, parse_macro_input};
use tsw::camel;

fn lower_first(name: &str) -> String {
    let mut cs = name.chars();
    cs.next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(cs).collect())
}

struct Marks {
    name: Option<String>,
    optional: bool,
}

fn marks(attrs: &[Attribute]) -> syn::Result<Marks> {
    let mut out = Marks {
        name: None,
        optional: false,
    };
    for a in attrs.iter().filter(|a| a.path().is_ident("tsw")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("name") {
                out.name = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("optional") {
                out.optional = true;
            } else {
                return Err(m.error("expected `name = \"...\"` or `optional`"));
            }
            Ok(())
        })?;
    }
    Ok(out)
}

struct FieldOf {
    ident: syn::Ident,
    name: String,
    ty: syn::Type,
    optional: bool,
}

impl FieldOf {
    fn new(f: &syn::Field, ident: &syn::Ident) -> syn::Result<FieldOf> {
        let marks = marks(&f.attrs)?;
        Ok(FieldOf {
            ident: ident.clone(),
            name: marks.name.unwrap_or_else(|| camel(&ident.to_string())),
            ty: f.ty.clone(),
            optional: marks.optional,
        })
    }

    fn wit(&self) -> Tokens {
        let (name, ty) = (&self.name, &self.ty);
        if self.optional {
            quote! { ::tsw_host::optional_field::<#ty>(#name) }
        } else {
            quote! { ::tsw_host::Field::new(#name, <#ty as ::tsw_host::Value>::wit()) }
        }
    }
}

fn renamed(attrs: &[Attribute]) -> syn::Result<Option<String>> {
    let mut out = None;
    for a in attrs.iter().filter(|a| a.path().is_ident("tsw")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("name") {
                out = Some(m.value()?.parse::<LitStr>()?.value());
                Ok(())
            } else {
                Err(m.error("expected `name = \"...\"`"))
            }
        })?;
    }
    Ok(out)
}

fn stand_ins(input: &DeriveInput) -> syn::Result<Option<Tokens>> {
    if input.generics.params.is_empty() {
        return Ok(None);
    }
    let mut args = Vec::new();
    for (i, p) in input.generics.params.iter().enumerate() {
        if !matches!(p, syn::GenericParam::Type(_)) {
            return Err(syn::Error::new_spanned(
                p,
                "a generic world type takes type parameters only",
            ));
        }
        args.push(quote! { ::tsw_host::Generic<#i> });
    }
    let ty = &input.ident;
    Ok(Some(quote! { #ty<#(#args),*> }))
}

fn full_name(input: &DeriveInput, tyname: &str) -> Tokens {
    let params: Vec<_> = input.generics.type_params().map(|p| &p.ident).collect();
    if params.is_empty() {
        return quote! { ::std::string::String::from(#tyname) };
    }
    quote! {
        ::std::format!(
            "{}<{}>",
            #tyname,
            [#(::tsw_host::ts_name::<#params>()),*].join(", ")
        )
    }
}

fn naming(input: &DeriveInput, tyname: &str, held: &[&syn::Type]) -> syn::Result<Tokens> {
    let template = stand_ins(input)?.unwrap_or_else(|| quote! { Self });
    Ok(quote! {
        fn named(__out: &mut ::std::vec::Vec<(::std::string::String, ::tsw_host::Wit)>) {
            ::tsw_host::own_name::<Self>(__out, |__out| {
                #(<#held as ::tsw_host::Value>::named(__out);)*
                ::tsw_host::name_type(__out, #tyname, <#template as ::tsw_host::Value>::wit());
            });
        }
    })
}

#[proc_macro_derive(Record, attributes(tsw))]
pub fn record(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    record_impl(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn record_impl(input: &DeriveInput) -> syn::Result<Tokens> {
    let Data::Struct(s) = &input.data else {
        return Err(syn::Error::new_spanned(input, "Record needs a struct"));
    };
    let Fields::Named(fields) = &s.fields else {
        return Err(syn::Error::new_spanned(input, "Record needs named fields"));
    };
    let mut own = Vec::new();
    for f in &fields.named {
        let Some(id) = &f.ident else {
            return Err(syn::Error::new_spanned(f, "Record needs named fields"));
        };
        own.push(FieldOf::new(f, id)?);
    }
    let idents: Vec<_> = own.iter().map(|f| &f.ident).collect();
    let names: Vec<_> = own.iter().map(|f| &f.name).collect();
    let tys: Vec<_> = own.iter().map(|f| &f.ty).collect();
    let wits = own.iter().map(FieldOf::wit);
    let vars: Vec<_> = idents.iter().map(|i| format_ident!("__f_{}", i)).collect();
    let ty = &input.ident;
    let tyname = renamed(&input.attrs)?.unwrap_or_else(|| ty.to_string());
    let own = naming(input, &tyname, &tys)?;
    let name = full_name(input, &tyname);
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::own_wit::<Self>(
                    || #name,
                    || ::tsw_host::Wit::Record(::std::vec![#(#wits),*]),
                )
            }

            fn takes(__kind: &::tsw_host::Kind<'_>) -> bool {
                __kind.is_record(&[#(#names),*])
            }

            #own

            fn lift(
                __r: &mut ::tsw_host::abi::Reader<'_, '_>,
                __w: &::tsw_host::Wit,
            ) -> ::std::result::Result<Self, ::tsw_host::Error> {
                #(let mut #vars: ::std::option::Option<#tys> = ::std::option::Option::None;)*
                __r.record(__w, |__name, __fw, __fr| {
                    match __name {
                        #(#names => #vars = ::std::option::Option::Some(<#tys as ::tsw_host::Value>::lift(__fr, __fw)?),)*
                        _ => {
                            return ::std::result::Result::Err(::tsw_host::Error::Type(
                                ::std::format!("no field `{}` in {}", __name, ::std::stringify!(#ty)),
                            ));
                        }
                    }
                    ::std::result::Result::Ok(())
                })?;
                ::std::result::Result::Ok(#ty {
                    #(#idents: #vars.ok_or_else(|| {
                        ::tsw_host::Error::Type(::std::format!("no field `{}`", #names))
                    })?,)*
                })
            }

            fn lower(
                &self,
                __w: &::tsw_host::Wit,
                __wr: &mut ::tsw_host::abi::Writer<'_>,
            ) -> ::std::result::Result<(), ::tsw_host::Error> {
                __wr.record(__w, |__name, __fw, __fwr| match __name {
                    #(#names => <#tys as ::tsw_host::Value>::lower(&self.#idents, __fw, __fwr),)*
                    _ => ::std::result::Result::Err(::tsw_host::Error::Type(
                        ::std::format!("no field `{}` in {}", __name, ::std::stringify!(#ty)),
                    )),
                })
            }
        }
    })
}

#[proc_macro_derive(Enum, attributes(tsw))]
pub fn enumeration(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    enum_impl(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn enum_impl(input: &DeriveInput) -> syn::Result<Tokens> {
    let Data::Enum(e) = &input.data else {
        return Err(syn::Error::new_spanned(input, "Enum needs an enum"));
    };
    let mut idents = Vec::new();
    let mut names = Vec::new();
    for v in &e.variants {
        if !matches!(v.fields, Fields::Unit) {
            return Err(syn::Error::new_spanned(v, "Enum cases carry no data"));
        }
        names.push(renamed(&v.attrs)?.unwrap_or_else(|| lower_first(&v.ident.to_string())));
        idents.push(v.ident.clone());
    }
    let ty = &input.ident;
    let tyname = renamed(&input.attrs)?.unwrap_or_else(|| ty.to_string());
    Ok(quote! {
        impl ::tsw_host::Value for #ty {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::Wit::Enum(
                    ::std::option::Option::Some(::std::string::String::from(#tyname)),
                    ::std::vec![#(::std::string::String::from(#names)),*],
                )
            }

            fn takes(__kind: &::tsw_host::Kind<'_>) -> bool {
                __kind.class() == ::tsw_host::Class::Text
            }

            fn named(__out: &mut ::std::vec::Vec<(::std::string::String, ::tsw_host::Wit)>) {
                ::tsw_host::name_type(__out, #tyname, <Self as ::tsw_host::Value>::wit());
            }

            fn lift(
                __r: &mut ::tsw_host::abi::Reader<'_, '_>,
                __w: &::tsw_host::Wit,
            ) -> ::std::result::Result<Self, ::tsw_host::Error> {
                match __r.case(__w)? {
                    #(#names => ::std::result::Result::Ok(#ty::#idents),)*
                    __c => ::std::result::Result::Err(::tsw_host::Error::Type(
                        ::std::format!("no case `{}` in {}", __c, #tyname),
                    )),
                }
            }

            fn lower(
                &self,
                __w: &::tsw_host::Wit,
                __wr: &mut ::tsw_host::abi::Writer<'_>,
            ) -> ::std::result::Result<(), ::tsw_host::Error> {
                __wr.case(__w, match self {
                    #(#ty::#idents => #names,)*
                })
            }
        }
    })
}

fn tag_and_name(attrs: &[Attribute]) -> syn::Result<(String, Option<String>)> {
    let (mut tag, mut name) = ("kind".to_owned(), None);
    for a in attrs.iter().filter(|a| a.path().is_ident("tsw")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("name") {
                name = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("tag") {
                tag = m.value()?.parse::<LitStr>()?.value();
            } else {
                return Err(m.error("expected `name = \"...\"` or `tag = \"...\"`"));
            }
            Ok(())
        })?;
    }
    Ok((tag, name))
}

fn kind_of(v: &syn::Variant) -> syn::Result<(String, bool)> {
    let mut out = (lower_first(&v.ident.to_string()), false);
    for a in v.attrs.iter().filter(|a| a.path().is_ident("tsw")) {
        a.parse_nested_meta(|m| {
            if !m.path.is_ident("name") {
                return Err(m.error("expected `name = \"...\"`, `name = true` or `name = false`"));
            }
            let value = m.value()?;
            out = if value.peek(LitBool) {
                (value.parse::<LitBool>()?.value.to_string(), true)
            } else {
                (value.parse::<LitStr>()?.value(), false)
            };
            Ok(())
        })?;
    }
    Ok(out)
}

#[proc_macro_derive(Tagged, attributes(tsw))]
pub fn tagged(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    tagged_impl(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

struct Case {
    ident: syn::Ident,
    kind: String,
    flag: bool,
    named: bool,
    fields: Vec<FieldOf>,
}

fn tagged_case(v: &syn::Variant, tag: &str) -> syn::Result<Case> {
    let (kind, flag) = kind_of(v)?;
    let mut fields = Vec::new();
    let named = match &v.fields {
        Fields::Unit => false,
        Fields::Named(fs) => {
            for f in &fs.named {
                let Some(id) = &f.ident else {
                    return Err(syn::Error::new_spanned(f, "a Tagged case names its fields"));
                };
                let own = FieldOf::new(f, id)?;
                if own.name == tag {
                    return Err(syn::Error::new_spanned(
                        f,
                        format!(
                            "`{tag}` tells the cases apart, so no field of a case is named `{tag}`"
                        ),
                    ));
                }
                fields.push(own);
            }
            true
        }
        Fields::Unnamed(_) => {
            return Err(syn::Error::new_spanned(
                v,
                "a Tagged case has no fields or named fields, as the script's `{ kind: \"...\"; x: T }` names them",
            ));
        }
    };
    Ok(Case {
        ident: v.ident.clone(),
        kind,
        flag,
        named,
        fields,
    })
}

fn tagged_lift(ty: &syn::Ident, c: &Case) -> Tokens {
    let ident = &c.ident;
    let kind = &c.kind;
    if !c.named {
        return quote! { #kind => ::std::result::Result::Ok(#ty::#ident), };
    }
    let idents: Vec<_> = c.fields.iter().map(|f| &f.ident).collect();
    let names: Vec<_> = c.fields.iter().map(|f| &f.name).collect();
    let tys: Vec<_> = c.fields.iter().map(|f| &f.ty).collect();
    let vars: Vec<_> = idents.iter().map(|i| format_ident!("__f_{}", i)).collect();
    quote! {
        #kind => {
            #(let mut #vars: ::std::option::Option<#tys> = ::std::option::Option::None;)*
            __cr.fields(__cw, |__name, __fw, __fr| {
                match __name {
                    #(#names => #vars = ::std::option::Option::Some(<#tys as ::tsw_host::Value>::lift(__fr, __fw)?),)*
                    _ => {
                        return ::std::result::Result::Err(::tsw_host::Error::Type(
                            ::std::format!("no field `{}` in case `{}`", __name, #kind),
                        ));
                    }
                }
                ::std::result::Result::Ok(())
            })?;
            ::std::result::Result::Ok(#ty::#ident {
                #(#idents: #vars.ok_or_else(|| {
                    ::tsw_host::Error::Type(::std::format!("no field `{}` in case `{}`", #names, #kind))
                })?,)*
            })
        }
    }
}

fn tagged_lower(ty: &syn::Ident, c: &Case) -> Tokens {
    let ident = &c.ident;
    let kind = &c.kind;
    let idents: Vec<_> = c.fields.iter().map(|f| &f.ident).collect();
    let names: Vec<_> = c.fields.iter().map(|f| &f.name).collect();
    let tys: Vec<_> = c.fields.iter().map(|f| &f.ty).collect();
    let pat = if c.named {
        quote! { #ty::#ident { #(#idents),* } }
    } else {
        quote! { #ty::#ident }
    };
    quote! {
        #pat => __wr.tagged(__w, #kind, |__cw, __cwr| {
            __cwr.fields(__cw, |__name, __fw, __fwr| match __name {
                #(#names => <#tys as ::tsw_host::Value>::lower(#idents, __fw, __fwr),)*
                _ => ::std::result::Result::Err(::tsw_host::Error::Type(
                    ::std::format!("no field `{}` in case `{}`", __name, #kind),
                )),
            })
        }),
    }
}

fn tagged_impl(input: &DeriveInput) -> syn::Result<Tokens> {
    let Data::Enum(e) = &input.data else {
        return Err(syn::Error::new_spanned(input, "Tagged needs an enum"));
    };
    let (tag, name) = tag_and_name(&input.attrs)?;
    let cases = e
        .variants
        .iter()
        .map(|v| tagged_case(v, &tag))
        .collect::<syn::Result<Vec<_>>>()?;
    let bools = cases.iter().any(|c| c.flag);
    if bools && !cases.iter().all(|c| c.flag) {
        return Err(syn::Error::new_spanned(
            input,
            "the kinds of a Tagged enum are all text or all `true` and `false`",
        ));
    }
    let ty = &input.ident;
    let tyname = name.unwrap_or_else(|| ty.to_string());
    let wits = cases.iter().map(|c| {
        let kind = &c.kind;
        let fields = c.fields.iter().map(FieldOf::wit);
        quote! {
            (
                ::std::string::String::from(#kind),
                ::std::vec![#(#fields),*],
            )
        }
    });
    let all_tys: Vec<_> = cases
        .iter()
        .flat_map(|c| c.fields.iter().map(|f| &f.ty))
        .collect();
    let lifts = cases.iter().map(|c| tagged_lift(ty, c));
    let lowers = cases.iter().map(|c| tagged_lower(ty, c));
    let name = full_name(input, &tyname);
    let own = naming(input, &tyname, &all_tys)?;
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::own_wit::<Self>(
                    || #name,
                    || ::tsw_host::Wit::Tagged(
                        ::std::option::Option::Some(#name),
                        ::tsw_host::Tag {
                            field: ::std::string::String::from(#tag),
                            bools: #bools,
                        },
                        ::std::vec![#(#wits),*],
                    ),
                )
            }

            fn takes(__kind: &::tsw_host::Kind<'_>) -> bool {
                __kind.class() == ::tsw_host::Class::Shape
            }

            #own

            fn lift(
                __r: &mut ::tsw_host::abi::Reader<'_, '_>,
                __w: &::tsw_host::Wit,
            ) -> ::std::result::Result<Self, ::tsw_host::Error> {
                __r.tagged(__w, |__k, __cw, __cr| match __k {
                    #(#lifts)*
                    __k => ::std::result::Result::Err(::tsw_host::Error::Type(
                        ::std::format!("\"{}\" is not a kind of {}", __k, #tyname),
                    )),
                })
            }

            fn lower(
                &self,
                __w: &::tsw_host::Wit,
                __wr: &mut ::tsw_host::abi::Writer<'_>,
            ) -> ::std::result::Result<(), ::tsw_host::Error> {
                match self {
                    #(#lowers)*
                }
            }
        }
    })
}

#[proc_macro_derive(Union, attributes(tsw))]
pub fn union(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    union_impl(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn union_kinds(input: &DeriveInput) -> syn::Result<Vec<(&syn::Ident, &syn::Type)>> {
    let Data::Enum(e) = &input.data else {
        return Err(syn::Error::new_spanned(input, "Union needs an enum"));
    };
    let kinds = e.variants.iter().map(|v| match &v.fields {
        Fields::Unnamed(fs) if fs.unnamed.len() == 1 => Ok((&v.ident, &fs.unnamed[0].ty)),
        _ => Err(syn::Error::new_spanned(
            v,
            "a Union case holds one value, as `Text(String)` does",
        )),
    });
    kinds.collect()
}

fn union_impl(input: &DeriveInput) -> syn::Result<Tokens> {
    let kinds = union_kinds(input)?;
    if kinds.len() < 2 {
        return Err(syn::Error::new_spanned(
            input,
            "a Union has two cases or more",
        ));
    }
    let ty = &input.ident;
    let tyname = renamed(&input.attrs)?.unwrap_or_else(|| ty.to_string());
    let (idents, tys): (Vec<_>, Vec<_>) = kinds.into_iter().unzip();
    let own = naming(input, &tyname, &tys)?;
    let name = full_name(input, &tyname);
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            const ANY_KIND: bool = #(<#tys as ::tsw_host::Value>::ANY_KIND)||*;

            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::own_wit::<Self>(
                    || #name,
                    || ::tsw_host::Wit::Union(::tsw_host::Kinds::new([
                        #(<#tys as ::tsw_host::Value>::wit()),*
                    ])),
                )
            }

            fn takes(__kind: &::tsw_host::Kind<'_>) -> bool {
                #(<#tys as ::tsw_host::Value>::takes(__kind))||*
            }

            #own

            fn lift(
                __r: &mut ::tsw_host::abi::Reader<'_, '_>,
                __w: &::tsw_host::Wit,
            ) -> ::std::result::Result<Self, ::tsw_host::Error> {
                __r.union(__w, |__kind, __w, __r| {
                    #(if !<#tys as ::tsw_host::Value>::ANY_KIND
                        && <#tys as ::tsw_host::Value>::takes(__kind)
                    {
                        return <#tys as ::tsw_host::Value>::lift(__r, __w).map(#ty::#idents);
                    })*
                    #(if <#tys as ::tsw_host::Value>::ANY_KIND {
                        return <#tys as ::tsw_host::Value>::lift(__r, __w).map(#ty::#idents);
                    })*
                    ::std::result::Result::Err(::tsw_host::Error::Type(
                        ::std::format!("no case of {} takes {:?}", #tyname, __w),
                    ))
                })
            }

            fn lower(
                &self,
                __w: &::tsw_host::Wit,
                __wr: &mut ::tsw_host::abi::Writer<'_>,
            ) -> ::std::result::Result<(), ::tsw_host::Error> {
                match self {
                    #(#ty::#idents(__x) => __wr.union(
                        __w,
                        &<#tys as ::tsw_host::Value>::takes,
                        |__w, __wr| <#tys as ::tsw_host::Value>::lower(__x, __w, __wr),
                    ),)*
                }
            }
        }
    })
}
