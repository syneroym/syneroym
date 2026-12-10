//! The native half of the parity harness: one `Native*` service per Roym
//! service, built over the shared `NativeHostFactory` handles.
//!
//! This lives apart from `helpers.rs` so that adding a service adds its
//! wiring here and does not grow the harness builder.

use std::sync::Arc;

use syneroym_app_host_native::{NativeAppHost, NativeHostFactory};
use syneroym_roym_catalog::native::NativeCatalog;
use syneroym_roym_conversation::native::NativeConversation;
use syneroym_roym_directory::native::NativeDirectory;
use syneroym_roym_obligation::native::NativeObligation;
use syneroym_roym_profile::native::NativeProfile;
use syneroym_roym_scheduling::native::NativeScheduling;
use syneroym_roym_transaction::native::NativeTransaction;
use syneroym_roym_web::native::NativeWeb;
use syneroym_rpc::NativeService;

use super::did_for_service;

/// One factory per service instance, made by the harness builder.
pub(crate) struct Factories {
    pub(crate) web: Arc<NativeHostFactory>,
    pub(crate) profile: Arc<NativeHostFactory>,
    pub(crate) conversation: Arc<NativeHostFactory>,
    pub(crate) catalog: Arc<NativeHostFactory>,
    pub(crate) transaction: Arc<NativeHostFactory>,
    pub(crate) scheduling: Arc<NativeHostFactory>,
    pub(crate) obligation: Arc<NativeHostFactory>,
    pub(crate) directory: Arc<NativeHostFactory>,
    pub(crate) directory2: Arc<NativeHostFactory>,
}

/// Every native service the harness can dispatch to.
pub(crate) struct NativeServices {
    pub(crate) web: Arc<NativeWeb<NativeAppHost>>,
    pub(crate) profile: Arc<NativeProfile<NativeAppHost>>,
    pub(crate) conversation: Arc<NativeConversation<NativeAppHost>>,
    pub(crate) catalog: Arc<NativeCatalog<NativeAppHost>>,
    pub(crate) transaction: Arc<NativeTransaction<NativeAppHost>>,
    pub(crate) scheduling: Arc<NativeScheduling<NativeAppHost>>,
    pub(crate) obligation: Arc<NativeObligation<NativeAppHost>>,
    pub(crate) directory: Arc<NativeDirectory<NativeAppHost>>,
    /// The second directory instance. Its local build serves test setup; the
    /// fan-out path reaches it through a `host_for_wire` build held below.
    pub(crate) directory2: Arc<NativeDirectory<NativeAppHost>>,
    pub(crate) directory_wire: Arc<dyn NativeService>,
    pub(crate) directory2_wire: Arc<dyn NativeService>,
    pub(crate) catalog_wire: Arc<dyn NativeService>,
}

pub(crate) fn build(f: Factories) -> NativeServices {
    let f_web_cl = f.web.clone();
    let f_web_http = f.web.clone();
    let web = Arc::new(NativeWeb::new(
        did_for_service("web"),
        move |caller| f_web_cl.host_for(caller),
        move |caller| f_web_http.host_for_wire(caller),
    ));

    let f_prof_cl = f.profile.clone();
    let profile = Arc::new(NativeProfile::new(did_for_service("profile"), move |caller| {
        f_prof_cl.host_for(caller)
    }));

    let f_conv_cl = f.conversation.clone();
    let conversation =
        Arc::new(NativeConversation::new(did_for_service("conversation"), move |caller| {
            f_conv_cl.host_for(caller)
        }));

    let f_cat_cl = f.catalog.clone();
    let catalog = Arc::new(NativeCatalog::new(did_for_service("catalog"), move |caller| {
        f_cat_cl.host_for(caller)
    }));

    let f_sched_cl = f.scheduling.clone();
    let scheduling =
        Arc::new(NativeScheduling::new(did_for_service("scheduling"), move |caller| {
            f_sched_cl.host_for(caller)
        }));

    let f_tx_cl = f.transaction.clone();
    let transaction =
        Arc::new(NativeTransaction::new(did_for_service("transaction"), move |caller| {
            f_tx_cl.host_for(caller)
        }));

    let f_obl_cl = f.obligation.clone();
    let obligation =
        Arc::new(NativeObligation::new(did_for_service("obligation"), move |caller| {
            f_obl_cl.host_for(caller)
        }));

    let f_dir_cl = f.directory.clone();
    let directory = Arc::new(NativeDirectory::new(did_for_service("directory"), move |caller| {
        f_dir_cl.host_for(caller)
    }));

    let f_dir2_cl = f.directory2.clone();
    let directory2 = Arc::new(NativeDirectory::new(did_for_service("directory2"), move |caller| {
        f_dir2_cl.host_for(caller)
    }));

    let f_dir2_wire = f.directory2.clone();
    let directory2_wire: Arc<dyn NativeService> =
        Arc::new(NativeDirectory::new(did_for_service("directory2"), move |caller| {
            f_dir2_wire.host_for_wire(caller)
        }));
    let f_dir_wire = f.directory.clone();
    let directory_wire: Arc<dyn NativeService> =
        Arc::new(NativeDirectory::new(did_for_service("directory"), move |caller| {
            f_dir_wire.host_for_wire(caller)
        }));
    let f_catalog_wire = f.catalog.clone();
    let catalog_wire: Arc<dyn NativeService> =
        Arc::new(NativeCatalog::new(did_for_service("catalog"), move |caller| {
            f_catalog_wire.host_for_wire(caller)
        }));

    NativeServices {
        web,
        profile,
        conversation,
        catalog,
        transaction,
        scheduling,
        obligation,
        directory,
        directory2,
        directory_wire,
        directory2_wire,
        catalog_wire,
    }
}
