//! Adapters — concrete implementations of the application ports.

pub mod filesystem;
#[cfg(feature = "native")]
pub mod formatter;
#[cfg(feature = "git")]
pub mod git;
#[cfg(feature = "native")]
pub mod lsp;
#[cfg(feature = "native")]
pub mod lsp_proto;
#[cfg(feature = "native")]
pub mod lsp_spawn;
pub mod preview;
pub mod settings;
#[cfg(feature = "native")]
pub mod system;
#[cfg(feature = "native")]
pub mod watcher;
