//! Reads a tb file: queries that start with an `@handle` header, and `@handle.key: value` metadata.
//!
//! The core crate is not changed by it: a query is plain text that `timeblocks_core::Schedule` reads.

mod color;
mod finding;
mod keys;
mod level;
mod propertyedit;
mod tbfile;

pub use finding::Finding;
pub use level::Level;
pub use propertyedit::PropertyEdit;
pub use timeblocks_core::{Entry, Meta, Problem};
pub use tbfile::TbFile;
