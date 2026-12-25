//! WebAssembly interface for the web page version, with no JS tooling needed.
//!
//! Strings cross the boundary as UTF-8 bytes in wasm memory:
//! JS calls `alloc(len)`, writes the bytes there, and passes `(ptr, len)`.
//! Results are JSON, left in an output buffer that JS reads with `out_ptr()` / `out_len()`.
//! Functions return 0 on success; on failure the output buffer holds the error message.

use crate::analysis::AllergenDb;
use std::cell::RefCell;

thread_local! {
    static DB: RefCell<Option<AllergenDb>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_out(bytes: Vec<u8>) {
    OUT.with(|o| *o.borrow_mut() = bytes);
}

/// Reads a string JS wrote with `alloc`, and frees that buffer.
///
/// # Safety
/// `ptr`/`len` must come from `alloc(len)`, used once.
unsafe fn take_str(ptr: *mut u8, len: usize) -> String {
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    String::from_utf8_lossy(&bytes).into_owned()
}

fn finish(result: Result<Vec<u8>, String>) -> i32 {
    match result {
        Ok(json) => {
            set_out(json);
            0
        }
        Err(e) => {
            set_out(e.into_bytes());
            1
        }
    }
}

fn with_db(f: impl FnOnce(&AllergenDb) -> Vec<u8>) -> i32 {
    DB.with(|db| match db.borrow().as_ref() {
        Some(db) => finish(Ok(f(db))),
        None => finish(Err("allergen data not loaded".into())),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

/// Load the allergen list compiled into the module.
#[unsafe(no_mangle)]
pub extern "C" fn load_builtin() -> i32 {
    DB.with(|db| *db.borrow_mut() = Some(AllergenDb::builtin()));
    finish(Ok(Vec::new()))
}

/// Load the allergen list from the text of `terms.csv` and `primary.csv`.
///
/// # Safety
/// Both buffers must come from `alloc`; this frees them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load_csv(terms: *mut u8, terms_len: usize, primary: *mut u8, primary_len: usize) -> i32 {
    let (terms, primary) = unsafe { (take_str(terms, terms_len), take_str(primary, primary_len)) };
    match AllergenDb::from_csv(&terms, &primary) {
        Ok(new_db) => {
            DB.with(|db| *db.borrow_mut() = Some(new_db));
            finish(Ok(Vec::new()))
        }
        Err(e) => finish(Err(e.to_string())),
    }
}

/// Analyze an ingredient list; the report JSON is left in the output buffer.
///
/// # Safety
/// The buffer must come from `alloc`; this frees it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn analyze(text: *mut u8, len: usize) -> i32 {
    let text = unsafe { take_str(text, len) };
    with_db(|db| serde_json::to_vec(&db.analyze(&text)).expect("report serializes"))
}

/// The loaded allergen list as JSON, the same shape as the desktop app's `/api/allergens`.
#[unsafe(no_mangle)]
pub extern "C" fn allergens() -> i32 {
    with_db(|db| serde_json::to_vec(db).expect("db serializes"))
}
