//! `libm`'s functions as WebAssembly exports, which a comparison puts in place of JavaScript's `Math` so that the
//! reference rounds as the port does (`tools/compare`).
#![allow(unsafe_code, reason = "a WebAssembly export is named by `no_mangle`, which Rust counts as unsafe")]

#[unsafe(no_mangle)]
pub extern "C" fn sin(x: f64) -> f64 {
    libm::sin(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn cos(x: f64) -> f64 {
    libm::cos(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

#[unsafe(no_mangle)]
pub extern "C" fn acos(x: f64) -> f64 {
    libm::acos(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn exp(x: f64) -> f64 {
    libm::exp(x)
}
