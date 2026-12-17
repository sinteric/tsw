use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Fields, LitStr, parse_macro_input};

fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in name.chars() {
        if c == '_' {
            up = !out.is_empty();
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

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
    let ty = &input.ident;
    let (imp, tyg, wh) = input.generics.split_for_impl();
    Ok(quote! {
        impl #imp ::tsw_host::Value for #ty #tyg #wh {
            fn wit() -> ::tsw_host::Wit {
                ::tsw_host::Wit::Record(::std::vec![
                    #((::std::string::String::from(#names), <#tys as ::tsw_host::Value>::wit())),*
                ])
            }

            fn into_val(self) -> ::tsw_host::Val {
                ::tsw_host::Val::Record(::std::vec![
                    #((::std::string::String::from(#names), ::tsw_host::Value::into_val(self.#idents))),*
                ])
            }

            fn from_val(v: ::tsw_host::Val) -> ::std::result::Result<Self, ::tsw_host::Error> {
                match v {
                    ::tsw_host::Val::Record(mut fields) => {
                        let _ = &mut fields;
                        ::std::result::Result::Ok(#ty {
                            #(#idents: <#tys as ::tsw_host::Value>::from_val(
                                ::tsw_host::take_field(&mut fields, #names)?
                            )?,)*
                        })
                    }
                    v => ::std::result::Result::Err(::tsw_host::Error::mismatch("record", &v)),
                }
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

            fn into_val(self) -> ::tsw_host::Val {
                ::tsw_host::Val::Enum(::std::string::String::from(match self {
                    #(#ty::#idents => #names,)*
                }))
            }

            fn from_val(v: ::tsw_host::Val) -> ::std::result::Result<Self, ::tsw_host::Error> {
                match v {
                    ::tsw_host::Val::Enum(s) => match s.as_str() {
                        #(#names => ::std::result::Result::Ok(#ty::#idents),)*
                        _ => ::std::result::Result::Err(::tsw_host::Error::mismatch("case", &::tsw_host::Val::Enum(s))),
                    },
                    v => ::std::result::Result::Err(::tsw_host::Error::mismatch("enum", &v)),
                }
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

            fn into_val(self) -> ::tsw_host::Val {
                match self {
                    #(#ty::#idents(x) => ::tsw_host::Val::Variant(
                        #tags,
                        ::std::boxed::Box::new(::tsw_host::Value::into_val(x)),
                    ),)*
                }
            }

            fn from_val(v: ::tsw_host::Val) -> ::std::result::Result<Self, ::tsw_host::Error> {
                match v {
                    #(::tsw_host::Val::Variant(#tags, x) => ::std::result::Result::Ok(
                        #ty::#idents(<#tys as ::tsw_host::Value>::from_val(*x)?),
                    ),)*
                    v => ::std::result::Result::Err(::tsw_host::Error::mismatch("variant", &v)),
                }
            }
        }
    })
}
