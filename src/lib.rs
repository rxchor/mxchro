//! Native Mxchro application: framework-independent domain, platform input and
//! a GPUI-KIT frontend connected by ordered Rust commands.

pub mod adapters;
pub mod bootstrap;
pub mod core;
pub mod infrastructure;
pub mod view;

rust_i18n::i18n!("locales", fallback = "en");
