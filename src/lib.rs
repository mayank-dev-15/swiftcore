//! Shared core for the swiftcore utility suite.
//!
//! Every binary in this crate follows the same rules: one job, a single large
//! buffered stdout, and parallel work where the filesystem allows it.

pub mod args;
pub mod fastio;
pub mod fmt;
pub mod hash;
pub mod paths;
pub mod platform;
pub mod scan;
pub mod walk;
