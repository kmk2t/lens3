//! What the C code of ufbx takes from a C library. WebAssembly without an operating system has
//! none, so scripts/build-wasm.mjs builds it with `UFBX_NO_LIBC`, and these take its place.

use std::alloc::{Layout, alloc, dealloc, realloc};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::slice::from_raw_parts;

macro_rules! math {
    ($($name:ident($($arg:ident),*) = $value:expr;)*) => {
        $(#[unsafe(no_mangle)]
        extern "C" fn $name($($arg: f64),*) -> f64 {
            $value
        })*
    };
}
math! {
    ufbx_sqrt(x) = x.sqrt();
    ufbx_sin(x) = x.sin();
    ufbx_cos(x) = x.cos();
    ufbx_tan(x) = x.tan();
    ufbx_asin(x) = x.asin();
    ufbx_acos(x) = x.acos();
    ufbx_atan(x) = x.atan();
    ufbx_atan2(y, x) = y.atan2(x);
    ufbx_pow(x, y) = x.powf(y);
    ufbx_fmin(a, b) = a.min(b);
    ufbx_fmax(a, b) = a.max(b);
    ufbx_fabs(x) = x.abs();
    ufbx_copysign(x, y) = x.copysign(y);
    ufbx_nextafter(x, y) = if y > x { x.next_up() } else if y < x { x.next_down() } else { y };
    ufbx_rint(x) = x.round_ties_even();
    ufbx_floor(x) = x.floor();
    ufbx_ceil(x) = x.ceil();
}

#[unsafe(no_mangle)]
extern "C" fn ufbx_isnan(x: f64) -> c_int {
    x.is_nan().into()
}

fn layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size.max(1), 16).ok()
}

/// Null when there is no more memory, which ufbx reports as an error.
#[unsafe(no_mangle)]
extern "C" fn ufbx_malloc(size: usize) -> *mut u8 {
    layout(size).map_or(std::ptr::null_mut(), |l| unsafe { alloc(l) })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_realloc(ptr: *mut u8, old: usize, new: usize) -> *mut u8 {
    if ptr.is_null() {
        return ufbx_malloc(new);
    }
    match (layout(old), layout(new)) {
        (Some(l), Some(_)) => unsafe { realloc(ptr, l, new.max(1)) },
        _ => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_free(ptr: *mut u8, old: usize) {
    if let (false, Some(l)) = (ptr.is_null(), layout(old)) {
        unsafe { dealloc(ptr, l) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_memcpy(to: *mut c_void, from: *const c_void, n: usize) -> *mut c_void {
    unsafe { std::ptr::copy_nonoverlapping(from.cast::<u8>(), to.cast::<u8>(), n) };
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_memmove(to: *mut c_void, from: *const c_void, n: usize) -> *mut c_void {
    unsafe { std::ptr::copy(from.cast::<u8>(), to.cast::<u8>(), n) };
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_memset(to: *mut c_void, value: c_int, n: usize) -> *mut c_void {
    unsafe { std::ptr::write_bytes(to.cast::<u8>(), value as u8, n) };
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_memchr(at: *const c_void, value: c_int, n: usize) -> *const c_void {
    let at = at.cast::<u8>();
    for i in 0..n {
        let here = unsafe { at.add(i) };
        if unsafe { *here } == value as u8 {
            return here.cast();
        }
    }
    std::ptr::null()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    if n == 0 {
        return 0;
    }
    let (a, b) = unsafe {
        (
            from_raw_parts(a.cast::<u8>(), n),
            from_raw_parts(b.cast(), n),
        )
    };
    a.cmp(b) as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_strlen(s: *const c_char) -> usize {
    unsafe { CStr::from_ptr(s) }.count_bytes()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_strcmp(a: *const c_char, b: *const c_char) -> c_int {
    let (a, b) = unsafe { (CStr::from_ptr(a), CStr::from_ptr(b)) };
    a.to_bytes().cmp(b.to_bytes()) as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ufbx_strncmp(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    for i in 0..n {
        let (x, y) = unsafe { (*a.add(i) as u8, *b.add(i) as u8) };
        if x != y || x == 0 {
            return x.cmp(&y) as c_int;
        }
    }
    0
}
