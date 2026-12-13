#![cfg(target_arch = "wasm32")]
//! WASM wiring: exports the `api` interface.

use bindings::exports::syneroym_roym::obligation::api::Guest as ApiGuest;
use syneroym_app_host::guest::{GuestHost, block_on};
use syneroym_roym_core::dual_build;

use crate::{api::WIRE_REACHABLE, app};

#[allow(unsafe_code)]
mod bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "obligation",
        with: {
            "syneroym:data-layer/store@0.1.0":
                syneroym_wit_interfaces::data_layer::syneroym::data_layer::store,
            "syneroym:blob-store/blob-store@0.1.0":
                syneroym_wit_interfaces::blob_store::syneroym::blob_store::blob_store,
            "syneroym:messaging/host-api@0.1.0":
                syneroym_wit_interfaces::messaging::syneroym::messaging::host_api,
            "syneroym:conversation/conversation@0.1.0":
                syneroym_wit_interfaces::conversation::syneroym::conversation::conversation,
            "syneroym:proxy/proxy@0.1.0":
                syneroym_wit_interfaces::proxy::syneroym::proxy::proxy,
            "syneroym:app-config/app-config@0.1.0":
                syneroym_wit_interfaces::app_config::syneroym::app_config::app_config,
            "syneroym:vault/vault@0.1.0":
                syneroym_wit_interfaces::vault::syneroym::vault::vault,
            "syneroym:signing/signing@0.1.0":
                syneroym_wit_interfaces::signing::syneroym::signing::signing,
            "syneroym:signing/revocations@0.1.0":
                syneroym_wit_interfaces::signing::syneroym::signing::revocations,
            "syneroym:signing/deposit-proofs@0.1.0":
                syneroym_wit_interfaces::signing::syneroym::signing::deposit_proofs,
            "syneroym:invocation/invocation@0.1.0":
                syneroym_wit_interfaces::invocation::syneroym::invocation::invocation,
            "syneroym:events/events@0.1.0":
                syneroym_wit_interfaces::events::syneroym::events::events,
            "syneroym:translation/translation@0.1.0":
                syneroym_wit_interfaces::translation::syneroym::translation::translation,
            "syneroym:http/websocket@0.1.0":
                syneroym_wit_interfaces::http_guest::syneroym::http::websocket,
            "syneroym:http/websocket-types@0.1.0": generate,
        },
    });
    use super::Obligation;
    export!(Obligation);
}

struct Obligation;

impl ApiGuest for Obligation {
    fn invoke(request: String) -> Result<String, String> {
        block_on(dual_build::handle_wire_invoke(&GuestHost, &request, WIRE_REACHABLE, app::invoke))
    }

    fn status() -> Result<String, String> {
        block_on(crate::app::status(&GuestHost))
    }
}
