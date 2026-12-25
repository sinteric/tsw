macro_rules! engine_glue {
    ($w:ident, $variant:ident, $limits:ident, $other:literal, $other_variant:ident) => {
        const BUF: usize = 20;

        type Realloc = $w::TypedFunc<(i32, i32, i32, i32), i32>;

        pub(crate) struct Handles {
            funcs: Vec<$w::Func>,
            reset: Option<$w::TypedFunc<(), ()>>,
            realloc: Option<Realloc>,
            memory: Option<$w::Memory>,
            globals: Vec<Option<$w::Global>>,
        }

        #[derive(Debug)]
        struct Fail(Error);

        impl std::fmt::Display for Fail {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }

        fn ty(t: RawTy) -> $w::ValType {
            match t {
                RawTy::I32 => $w::ValType::I32,
                RawTy::I64 => $w::ValType::I64,
                RawTy::F32 => $w::ValType::F32,
                RawTy::F64 => $w::ValType::F64,
            }
        }

        #[inline]
        fn handles<T>(s: &State<T>) -> Result<&Handles, Error> {
            match &s.handles {
                AnyHandles::$variant(h) => Ok(h),
                #[cfg(feature = $other)]
                AnyHandles::$other_variant(_) => Err(Error::engine(concat!(
                    "a ",
                    stringify!($w),
                    " call on a ",
                    $other,
                    " program"
                ))),
            }
        }

        #[inline]
        fn global<T: 'static>(s: &State<T>, g: Global) -> Result<$w::Global, Error> {
            handles(s)?
                .globals
                .get(g as usize)
                .copied()
                .flatten()
                .ok_or_else(|| Error::Link(format!("the program exports no `{}`", g.name())))
        }

        macro_rules! guest {
            ($t: ty) => {
                impl<T: 'static> GuestMemory for $t {
                    fn memory(&mut self) -> &mut [u8] {
                        match handles(self.data()).ok().and_then(|h| h.memory) {
                            Some(m) => m.data_mut(self),
                            None => &mut [],
                        }
                    }

                    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, Error> {
                        let f = handles(self.data())?.realloc.clone().ok_or_else(|| {
                            Error::Link("the program exports no `cabi_realloc`".into())
                        })?;
                        f.call(&mut *self, (0, 0, align, size))
                            .map_err(|e| convert(self, e))
                    }

                    fn program(&mut self) -> Option<u64> {
                        Some(self.data().shape.id)
                    }

                    fn call_gen(&mut self) -> u64 {
                        self.data().rt.call_gen
                    }

                    fn host_fn(&mut self, h: u32) -> Option<HostCall> {
                        self.data().rt.resources.host_fn(h)
                    }

                    fn give_fn(&mut self, f: &HostCall) -> Result<u32, Error> {
                        let rt = &mut self.data_mut().rt;
                        let h = rt
                            .resources
                            .insert(FN_NAME.to_owned(), Box::new(Arc::clone(f)))?;
                        rt.given.push(h);
                        Ok(h)
                    }

                    fn lifted_fn(&mut self, ptr: u32) -> Option<HostCall> {
                        if !self.data().rt.keep_lifted {
                            return None;
                        }
                        self.keep_fn(ptr).ok()
                    }

                    fn keep_fn(&mut self, ptr: u32) -> Result<HostCall, Error> {
                        let b = Arc::new(Block::pending());
                        self.data_mut().rt.pending.push((ptr, Arc::clone(&b)));
                        Ok(b)
                    }

                    fn held_given(&mut self, on: bool) {
                        self.data_mut().rt.gave_held = on;
                    }
                }

                impl<T: 'static> Guest<T> for $t {
                    fn state(&mut self) -> &mut State<T> {
                        self.data_mut()
                    }

                    fn has_global(&mut self, g: Global) -> bool {
                        handles(self.data())
                            .is_ok_and(|h| h.globals.get(g as usize).is_some_and(Option::is_some))
                    }

                    fn global(&mut self, g: Global) -> Result<i32, Error> {
                        match global(self.data(), g)?.get(&mut *self) {
                            WVal::I32(x) => Ok(x),
                            v => Err(Error::Link(format!("`{}` is {v:?}, not i32", g.name()))),
                        }
                    }

                    fn set_global(&mut self, g: Global, v: i32) -> Result<(), Error> {
                        global(self.data(), g)?
                            .set(&mut *self, WVal::I32(v))
                            .map_err(Error::engine)
                    }

                    fn global_i64(&mut self, g: Global) -> Result<i64, Error> {
                        match global(self.data(), g)?.get(&mut *self) {
                            WVal::I64(x) => Ok(x),
                            v => Err(Error::Link(format!("`{}` is {v:?}, not i64", g.name()))),
                        }
                    }

                    fn set_global_i64(&mut self, g: Global, v: i64) -> Result<(), Error> {
                        global(self.data(), g)?
                            .set(&mut *self, WVal::I64(v))
                            .map_err(Error::engine)
                    }

                    fn reset(&mut self) -> Result<(), Error> {
                        let f = handles(self.data())?.reset.clone().ok_or_else(|| {
                            Error::Link("the program exports no `__reset`".into())
                        })?;
                        f.call(&mut *self, ()).map_err(|e| convert(self, e))
                    }

                    fn call_raw(
                        &mut self,
                        f: usize,
                        args: &[Raw],
                        out: &mut [Raw],
                    ) -> Result<(), Error> {
                        let func = handles(self.data())?
                            .funcs
                            .get(f)
                            .copied()
                            .ok_or_else(|| Error::engine("no such export"))?;
                        if let Some(fast) = fast_call(&mut *self, func, f, args, out) {
                            return fast.map_err(|e| convert(self, e));
                        }
                        if args.len() > BUF || out.len() > BUF {
                            let a: Vec<WVal> = args.iter().map(|r| to_w(*r)).collect();
                            let mut o: Vec<WVal> = out.iter().map(|r| to_w(*r)).collect();
                            if let Err(e) = func.call(&mut *self, &a, &mut o) {
                                return Err(convert(self, e));
                            }
                            for (d, v) in out.iter_mut().zip(&o) {
                                *d = from_w(v)?;
                            }
                            return Ok(());
                        }
                        let mut a: [WVal; BUF] = std::array::from_fn(|_| WVal::I32(0));
                        let mut o: [WVal; BUF] = std::array::from_fn(|_| WVal::I32(0));
                        for (d, r) in a.iter_mut().zip(args) {
                            *d = to_w(*r);
                        }
                        for (d, r) in o.iter_mut().zip(out.iter()) {
                            *d = to_w(*r);
                        }
                        if let Err(e) = func.call(&mut *self, &a[..args.len()], &mut o[..out.len()])
                        {
                            return Err(convert(self, e));
                        }
                        for (d, v) in out.iter_mut().zip(&o) {
                            *d = from_w(v)?;
                        }
                        Ok(())
                    }
                }
            };
        }

        guest!($w::Caller<'_, State<T>>);
        guest!($w::Store<State<T>>);

        pub(crate) fn instantiate<T: 'static>(
            engine: &$w::Engine,
            wasm: &[u8],
            shape: Arc<Shape>,
            imports: Vec<Import<T>>,
            data: T,
            limits: Limits,
        ) -> Result<$w::Store<State<T>>, Error> {
            let module = $w::Module::new(engine, wasm).map_err(engine_error)?;
            let handles = Handles {
                funcs: Vec::new(),
                reset: None,
                realloc: None,
                memory: None,
                globals: Vec::new(),
            };
            let mut store = $w::Store::new(
                engine,
                State::new(
                    data,
                    Arc::clone(&shape),
                    AnyHandles::$variant(handles),
                    limits,
                ),
            );
            store.limiter(|s| &mut s.$limits);
            let mut externs = Vec::new();
            for imp in imports {
                let fty = func_type(engine, &imp.params, &imp.results);
                let f = imp.f;
                let zeros = imp.results.clone();
                let func = $w::Func::new(
                    &mut store,
                    fty,
                    move |mut c: $w::Caller<'_, State<T>>,
                          params: &[WVal],
                          results: &mut [WVal]| {
                        let mut a = [Raw::I32(0); BUF];
                        let mut o = [Raw::I32(0); BUF];
                        if params.len() > BUF || zeros.len() > BUF {
                            return Err(fail(Error::engine(
                                "a host function with over 20 flat values",
                            )));
                        }
                        for (d, v) in a.iter_mut().zip(params) {
                            *d = from_w(v).map_err(fail)?;
                        }
                        for (d, t) in o.iter_mut().zip(zeros.iter()) {
                            *d = t.zero();
                        }
                        let out = &mut o[..zeros.len()];
                        guarded(&f, &mut c, &a[..params.len()], out).map_err(fail)?;
                        for (d, v) in results.iter_mut().zip(out.iter()) {
                            *d = to_w(*v);
                        }
                        Ok(())
                    },
                );
                externs.push($w::Extern::Func(func));
            }
            let inst = $w::Instance::new(&mut store, &module, &externs).map_err(engine_error)?;
            let funcs = shape
                .funcs
                .iter()
                .map(|f| {
                    inst.get_func(&mut store, &f.name)
                        .ok_or_else(|| Error::Link(format!("no export `{}`", f.name)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let memory = inst.get_memory(&mut store, "memory");
            let globals = Global::ALL
                .iter()
                .map(|g| inst.get_global(&mut store, g.name()))
                .collect();
            let reset = funcs
                .get(shape.reset)
                .map(|f| f.typed::<(), ()>(&mut store))
                .transpose()
                .map_err(|e| Error::Link(format!("`__reset`: {e}")))?;
            let realloc = shape
                .realloc()
                .ok()
                .and_then(|i| funcs.get(i))
                .map(|f| f.typed::<(i32, i32, i32, i32), i32>(&mut store))
                .transpose()
                .map_err(|e| Error::Link(format!("`cabi_realloc`: {e}")))?;
            store.data_mut().handles = AnyHandles::$variant(Handles {
                funcs,
                reset,
                realloc,
                memory,
                globals,
            });
            Ok(store)
        }
    };
}

pub(crate) use engine_glue;
