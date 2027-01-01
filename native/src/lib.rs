//! Native session authority and opt-in HTTP sharing.
pub mod acquisition;
pub mod api;
#[cfg(unix)]
pub mod backend;
pub mod capacity;
pub mod catalog;
pub mod engine;
pub mod preferences;
pub mod registry;
pub mod session;
pub mod telemetry;
