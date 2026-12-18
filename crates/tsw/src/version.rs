use wasm_encoder::{CustomSection, Section};
use wasmparser::{Parser, Payload};

pub const ABI_VERSION: u32 = 2;

pub(crate) const SECTION: &str = "tsw.abi";

pub(crate) fn append_section(wasm: &mut Vec<u8>) {
    CustomSection {
        name: SECTION.into(),
        data: ABI_VERSION.to_le_bytes().to_vec().into(),
    }
    .append_to(wasm);
}

pub fn abi_version(wasm: &[u8]) -> Option<u32> {
    for p in Parser::new(0).parse_all(wasm) {
        let Ok(p) = p else {
            return None;
        };
        if let Payload::CustomSection(c) = p
            && c.name() == SECTION
        {
            return <[u8; 4]>::try_from(c.data()).ok().map(u32::from_le_bytes);
        }
    }
    None
}
