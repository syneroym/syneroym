//! What a node does as the party to a deal: it sends its signed records to the
//! deal's home exchange and keeps each one until the exchange signs for it.
//! The other exchange's answers are never trusted without a check.

use syneroym_app_host::AppHost;
use syneroym_roym_core::admit;

pub mod read;
pub mod sends;

/// A deal's home exchange is often this node, which is then asked in process.
pub(in crate::app) async fn is_this_node<H: AppHost>(host: &H, exchange: &str) -> bool {
    admit::service_id(host).await == exchange
}
