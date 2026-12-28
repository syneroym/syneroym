//! What a node does as the party to a deal: it sends its signed records to the
//! deal's home exchange and keeps each one until the exchange signs for it.
//! The other exchange's answers are never trusted without a check.

pub mod read;
pub mod sends;
