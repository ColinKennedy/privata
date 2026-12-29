//! Core privacy-analysis logic for privata, independent of the Python bindings.

pub mod ast_utils;
mod bindings;
pub mod checker;
pub mod config;
mod declaration;
pub mod entrypoints;
pub mod exports;
pub mod imports;
pub mod interfaces;
pub mod methods;
pub mod models;
pub mod modules;
mod reads;
pub mod signatures;
pub mod source_roots;
