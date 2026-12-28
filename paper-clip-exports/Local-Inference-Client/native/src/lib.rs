//! Native session authority and opt-in HTTP sharing.
pub mod api;
pub mod acquisition;
#[cfg(unix)]
pub mod backend;
pub mod capacity;
pub mod engine;
pub mod registry;
pub mod session;
