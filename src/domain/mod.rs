//! Domain layer — pure models and operations. No I/O, no framework deps.

#[cfg(feature = "git")]
pub mod git;
pub mod models;
pub mod operations;
#[cfg(test)]
mod tests;
