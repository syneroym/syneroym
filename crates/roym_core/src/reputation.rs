//! The rules that evidence and opinions about a deal rest on.
//!
//! Pure functions over records that the caller has already verified, so that
//! every node that stores or reads them decides the same way.

pub mod check;
pub mod contact;
pub mod eep_records;
pub mod error;
pub mod not_received;
pub mod proof;
pub mod records;
pub mod show;
pub mod windows;

#[cfg(test)]
mod tests;
