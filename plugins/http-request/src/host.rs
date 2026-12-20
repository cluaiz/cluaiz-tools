use serde_json::Value;
#[link(wasm_import_module = "cluaiz")]
extern "C" {
    fn http_fetch(start: *const u8, len: u32) -> u64;
}

pub fn send(request: &Value) -> Value {
    let bytes = request.to_string().into_bytes();
    // SAFETY: the Engine writes the answer through `allocate` and gives back where it is
    let answer = unsafe {
        let result = http_fetch(bytes.as_ptr(), bytes.len() as u32);
        core::slice::from_raw_parts((result >> 32) as *const u8, (result & 0xFFFF_FFFF) as usize)
    };
    serde_json::from_slice(answer)
            .unwrap_or_else(|_| serde_json::json!({ "code": "network", "error": "The Engine gave an unreadable answer" }))
}
