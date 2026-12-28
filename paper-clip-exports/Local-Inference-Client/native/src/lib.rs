//! Native session authority. No HTTP listener or credentials are exposed here.
pub mod acquisition;
#[cfg(unix)]
pub mod backend;
pub mod capacity;
pub mod engine;
pub mod registry;
pub mod session;
