//! Pure project logic. The shell supplies inputs and performs I/O.

#![forbid(unsafe_code)]
#![deny(
    clippy::disallowed_macros,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod config;
mod git;
mod names;
mod plan;
mod render;
mod variables;

pub use config::{TypeDoc, type_docs};
pub use git::{GitConfigError, GitPlan, GitProfile, GitRequest, Visibility};
pub use names::{NameError, ProjectName, TemplateName};
pub use plan::{Action, Entry, PlanError, ProjectPlan};
pub use render::TemplateContext;
pub use variables::{DataError, TemplateVars};
