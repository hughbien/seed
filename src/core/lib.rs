//! Pure project logic. The shell supplies inputs and performs I/O.

#![forbid(unsafe_code)]
#![deny(
    clippy::disallowed_macros,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod names;
mod plan;

pub use names::{NameError, ProjectName, TemplateName};
pub use plan::{Entry, PlanError, ProjectPlan};
