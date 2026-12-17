//! Pure project logic. The shell supplies inputs and performs I/O.

#![forbid(unsafe_code)]
#![deny(
    clippy::disallowed_macros,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

/// Returns the greeting for an invocation without arguments.
pub fn greeting() -> &'static str {
    "Hello World"
}
