//! Guest-vocabulary <-> host-vocabulary conversions. Both sides are
//! generated from the same `.wit`, so every one is a field-for-field copy;
//! this module exists so that copy happens in exactly one place.

use syneroym_app_host::types::{
    app_config::ConfigError as GuestConfigError,
    blob_store::BlobError as GuestBlobError,
    conversation::{
        Admission as GuestAdmission, ChangePage as GuestChangePage,
        ConversationError as GuestConversationError, ConversationKind as GuestConversationKind,
        ConversationSummary as GuestConversationSummary, DeliveryState as GuestDeliveryState,
        ExportChunk as GuestExportChunk, GroupInfo as GuestGroupInfo,
        HistoryItem as GuestHistoryItem, HistoryPage as GuestHistoryPage,
        MembershipEvent as GuestMembershipEvent, Message as GuestMessage,
        NameEvent as GuestNameEvent, Transcript as GuestTranscript,
    },
    data_layer::{
        CollectionSchema as GuestCollectionSchema, DataLayerError as GuestDataLayerError,
        IndexDefinition as GuestIndexDefinition, IndexType as GuestIndexType,
        Mutation as GuestMutation, PatchMutation as GuestPatchMutation,
        QueryOptions as GuestQueryOptions, QueryResult as GuestQueryResult,
        RankedOptions as GuestRankedOptions, RankedRecord as GuestRankedRecord,
        RawQueryResult as GuestRawQueryResult, RecordReadValue as GuestRecordReadValue,
        RecordWriteValue as GuestRecordWriteValue, SqlValue as GuestSqlValue,
    },
    messaging::MessagingError as GuestMessagingError,
    proxy::{
        CallOptions as GuestCallOptions, CallRequest as GuestCallRequest,
        CallTarget as GuestCallTarget, CalleeError as GuestCalleeError,
        ProxyError as GuestProxyError,
    },
    queued::{
        CallStatus as GuestCallStatus, QueueOptions as GuestQueueOptions,
        QueuedState as GuestQueuedState, ReceiverMailbox as GuestReceiverMailbox,
        Rejection as GuestRejection,
    },
    signing::{
        Principal as GuestPrincipal, RecordDraft as GuestRecordDraft,
        SigningError as GuestSigningError, SigningIdentity as GuestSigningIdentity,
    },
    vault::VaultError as GuestVaultError,
};
use syneroym_rpc::{
    Admission as RpcAdmission, ConversationDeliveryState as RpcDeliveryState,
    ConversationMessage as RpcMessage, DropAnswer as RpcDropAnswer,
};
use syneroym_wit_interfaces::{
    conversation_host::syneroym::conversation::conversation::{
        ChangePage as HostChangePage, ConversationError as HostConversationError,
        ConversationKind as HostConversationKind, ConversationSummary as HostConversationSummary,
        DeliveryState as HostDeliveryState, ExportChunk as HostExportChunk,
        GroupInfo as HostGroupInfo, HistoryItem as HostHistoryItem, HistoryPage as HostHistoryPage,
        MembershipEvent as HostMembershipEvent, Message as HostMessage, NameEvent as HostNameEvent,
        Transcript as HostTranscript,
    },
    host::syneroym::{
        app_config::app_config::ConfigError as HostConfigError,
        blob_store::blob_store::BlobError as HostBlobError,
        data_layer::store::{
            CollectionSchema as HostCollectionSchema, DataLayerError as HostDataLayerError,
            IndexDefinition as HostIndexDefinition, IndexType as HostIndexType,
            Mutation as HostMutation, PatchMutation as HostPatchMutation,
            QueryOptions as HostQueryOptions, QueryResult as HostQueryResult,
            RankedOptions as HostRankedOptions, RankedRecord as HostRankedRecord,
            RawQueryResult as HostRawQueryResult, RecordReadValue as HostRecordReadValue,
            RecordWriteValue as HostRecordWriteValue, SqlValue as HostSqlValue,
        },
        messaging::host_api::MessagingError as HostMessagingError,
        proxy::{
            proxy::{
                CallOptions as HostCallOptions, CallRequest as HostCallRequest,
                CallTarget as HostCallTarget, CalleeError as HostCalleeError,
                ProxyError as HostProxyError,
            },
            queued::{
                CallStatus as HostCallStatus, QueueOptions as HostQueueOptions,
                QueuedState as HostQueuedState, ReceiverMailbox as HostReceiverMailbox,
            },
        },
        vault::vault::VaultError as HostVaultError,
    },
    signing_host::syneroym::signing::signing::{
        Principal as HostPrincipal, RecordDraft as HostRecordDraft,
        SigningError as HostSigningError, SigningIdentity as HostSigningIdentity,
    },
};

mod conversation;
mod data_layer;
mod deposit_proofs;
mod events;
mod proxy;
mod revocations;
mod signing;
mod simple_errors;
mod translation;

pub(crate) use conversation::*;
pub(crate) use data_layer::*;
pub(crate) use deposit_proofs::*;
pub(crate) use events::*;
pub(crate) use proxy::*;
pub(crate) use revocations::*;
pub(crate) use signing::*;
pub(crate) use simple_errors::*;
pub(crate) use translation::*;
