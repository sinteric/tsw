use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitStr, parse_macro_input};
use tsw::camel;

fn lower_first(name: &str) -> String {
    let mut cs = name.chars();
    cs.next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(cs).collect())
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
    let mut idents = Vec::new();
    let mut names = Vec::new();
    let mut tys = Vec::new();
    for f in &fields.named {
        let Some(id) = &f.ident else {
            return Err(syn::Error::new_spanned(f, "Record needs named fields"));
        };
        names.push(renamed(&f.attrs)?.unwrap_or_else(|| camel(&id.to_string())));
        idents.push(id.clone());
        tys.push(f.ty.clone());
    }
    let vars: Vec<_> = idents.iter().map(|i| format_ident!("__f_{}", i)).collect();
    let ty = &input.ident;
    let tyname = renamed(&input.attrs)?.unwrap_or_else(|| ty.to_string());
    let own = match stand_ins(input)? {
        None => {
            quote! { ::tsw_host::name_type(__out, #tyname, <Self as ::tsw_host::Value>::wit()); }
        }
        Some(t) => {
            quote! { ::tsw_host::name_type(__out, #tyname, <#t as ::tsw_host::Value>::wit()); }
        }
    };
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::Wit::Record(::std::vec![
                    #((::std::string::String::from(#names), <#tys as ::tsw_host::Value>::wit())),*
                ])
            }

            fn named(__out: &mut ::std::vec::Vec<(::std::string::String, ::tsw_host::Wit)>) {
                #(<#tys as ::tsw_host::Value>::named(__out);)*
                #own
            }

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
                    ::std::string::String::from(#tyname),
                    ::std::vec![#(::std::string::String::from(#names)),*],
                )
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

#[proc_macro_derive(Variant)]
pub fn variant(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    variant_impl(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn variant_impl(input: &DeriveInput) -> syn::Result<Tokens> {
    let Data::Enum(e) = &input.data else {
        return Err(syn::Error::new_spanned(input, "Variant needs an enum"));
    };
    let mut idents = Vec::new();
    let mut tys = Vec::new();
    for v in &e.variants {
        let Fields::Unnamed(f) = &v.fields else {
            return Err(syn::Error::new_spanned(
                v,
                "each Variant case carries one value",
            ));
        };
        let [one] = f.unnamed.iter().collect::<Vec<_>>()[..] else {
            return Err(syn::Error::new_spanned(
                v,
                "each Variant case carries one value",
            ));
        };
        idents.push(v.ident.clone());
        tys.push(one.ty.clone());
    }
    let tags: Vec<u32> = (0..u32::try_from(idents.len()).unwrap_or(u32::MAX)).collect();
    let ty = &input.ident;
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::Wit::Variant(::std::vec![
                    #(<#tys as ::tsw_host::Value>::wit()),*
                ])
            }

            fn named(__out: &mut ::std::vec::Vec<(::std::string::String, ::tsw_host::Wit)>) {
                #(<#tys as ::tsw_host::Value>::named(__out);)*
            }

            fn lift(
                __r: &mut ::tsw_host::abi::Reader<'_, '_>,
                __w: &::tsw_host::Wit,
            ) -> ::std::result::Result<Self, ::tsw_host::Error> {
                __r.variant(__w, |__i, __cw, __cr| match __i {
                    #(#tags => ::std::result::Result::Ok(
                        #ty::#idents(<#tys as ::tsw_host::Value>::lift(__cr, __cw)?),
                    ),)*
                    __i => ::std::result::Result::Err(::tsw_host::Error::Type(
                        ::std::format!("no case {} in {}", __i, ::std::stringify!(#ty)),
                    )),
                })
            }

            fn lower(
                &self,
                __w: &::tsw_host::Wit,
                __wr: &mut ::tsw_host::abi::Writer<'_>,
            ) -> ::std::result::Result<(), ::tsw_host::Error> {
                match self {
                    #(#ty::#idents(__x) => __wr.variant(__w, #tags, |__cw, __cwr| {
                        <#tys as ::tsw_host::Value>::lower(__x, __cw, __cwr)
                    }),)*
                }
            }
        }
    })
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
    named: bool,
    fields: Vec<(syn::Ident, String, syn::Type)>,
}

fn tagged_case(v: &syn::Variant) -> syn::Result<Case> {
    let kind = renamed(&v.attrs)?.unwrap_or_else(|| lower_first(&v.ident.to_string()));
    let mut fields = Vec::new();
    let named = match &v.fields {
        Fields::Unit => false,
        Fields::Named(fs) => {
            for f in &fs.named {
                let Some(id) = &f.ident else {
                    return Err(syn::Error::new_spanned(f, "a Tagged case names its fields"));
                };
                let name = renamed(&f.attrs)?.unwrap_or_else(|| camel(&id.to_string()));
                if name == "kind" {
                    return Err(syn::Error::new_spanned(
                        f,
                        "`kind` names the case, so no field of a Tagged case is named `kind`",
                    ));
                }
                fields.push((id.clone(), name, f.ty.clone()));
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
    let idents: Vec<_> = c.fields.iter().map(|(i, _, _)| i).collect();
    let names: Vec<_> = c.fields.iter().map(|(_, n, _)| n).collect();
    let tys: Vec<_> = c.fields.iter().map(|(_, _, t)| t).collect();
    let vars: Vec<_> = idents.iter().map(|i| format_ident!("__f_{}", i)).collect();
    quote! {
        #kind => {
            #(let mut #vars: ::std::option::Option<#tys> = ::std::option::Option::None;)*
            __cr.record(__cw, |__name, __fw, __fr| {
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
    let idents: Vec<_> = c.fields.iter().map(|(i, _, _)| i).collect();
    let names: Vec<_> = c.fields.iter().map(|(_, n, _)| n).collect();
    let tys: Vec<_> = c.fields.iter().map(|(_, _, t)| t).collect();
    let pat = if c.named {
        quote! { #ty::#ident { #(#idents),* } }
    } else {
        quote! { #ty::#ident }
    };
    quote! {
        #pat => __wr.tagged(__w, #kind, |__cw, __cwr| {
            __cwr.record(__cw, |__name, __fw, __fwr| match __name {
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
    let template = stand_ins(input)?;
    let cases = e
        .variants
        .iter()
        .map(tagged_case)
        .collect::<syn::Result<Vec<_>>>()?;
    let ty = &input.ident;
    let tyname = renamed(&input.attrs)?.unwrap_or_else(|| ty.to_string());
    let wits = cases.iter().map(|c| {
        let kind = &c.kind;
        let names = c.fields.iter().map(|(_, n, _)| n);
        let tys = c.fields.iter().map(|(_, _, t)| t);
        quote! {
            (
                ::std::string::String::from(#kind),
                ::std::vec![#((::std::string::String::from(#names), <#tys as ::tsw_host::Value>::wit())),*],
            )
        }
    });
    let all_tys: Vec<_> = cases
        .iter()
        .flat_map(|c| c.fields.iter().map(|(_, _, t)| t))
        .collect();
    let lifts = cases.iter().map(|c| tagged_lift(ty, c));
    let lowers = cases.iter().map(|c| tagged_lower(ty, c));
    let params: Vec<_> = input
        .generics
        .type_params()
        .map(|p| p.ident.clone())
        .collect();
    let name = if params.is_empty() {
        quote! { ::std::string::String::from(#tyname) }
    } else {
        quote! {
            ::std::format!(
                "{}<{}>",
                #tyname,
                [#(::tsw_host::ts_name::<#params>()),*].join(", ")
            )
        }
    };
    let own = match &template {
        None => {
            quote! { ::tsw_host::name_type(__out, #tyname, <Self as ::tsw_host::Value>::wit()); }
        }
        Some(t) => {
            quote! { ::tsw_host::name_type(__out, #tyname, <#t as ::tsw_host::Value>::wit()); }
        }
    };
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::Wit::Tagged(
                    #name,
                    ::std::vec![#(#wits),*],
                )
            }

            fn named(__out: &mut ::std::vec::Vec<(::std::string::String, ::tsw_host::Wit)>) {
                #(<#all_tys as ::tsw_host::Value>::named(__out);)*
                #own
            }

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
