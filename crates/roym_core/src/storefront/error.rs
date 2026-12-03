//! The refusals a storefront record's shape can give.

use crate::{
    intent::{IntentError, MAX_SHOP_ADDRESS_LEN},
    storefront::{
        MAX_COLLECTION_INTENTS, MAX_COLLECTION_NAME_LEN, MAX_COLLECTIONS, MAX_FEATURED,
        MAX_SHOP_NAME_LEN, MAX_STOREFRONT_ABOUT_LEN,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StorefrontError {
    #[error("the shop name is empty or longer than {MAX_SHOP_NAME_LEN} bytes")]
    Name,
    #[error("shop_address is empty or longer than {MAX_SHOP_ADDRESS_LEN} bytes")]
    ShopAddress,
    #[error("the about text is not valid: {0}")]
    About(String),
    #[error("more than {MAX_COLLECTIONS} collections")]
    CollectionsTooMany,
    #[error("collection {0}: {1}")]
    CollectionShape(usize, String),
    #[error(
        "more than {MAX_FEATURED} featured offerings, an id twice, or an id that is not an \
         offering id"
    )]
    FeaturedShape,
    #[error(transparent)]
    Images(#[from] IntentError),
}

impl StorefrontError {
    /// The stable code a client reads in `error.data.code`.
    #[must_use]
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Name => Some("storefront-name"),
            Self::ShopAddress => Some("shop-address-required"),
            Self::About(_) => Some("storefront-about"),
            Self::CollectionsTooMany => Some("collections-too-many"),
            Self::CollectionShape(_, _) => Some("collection-shape"),
            Self::FeaturedShape => Some("featured-shape"),
            // An image refusal keeps its own code (`images-too-many`) and an
            // image reference's message stays a message.
            Self::Images(error) => error.code(),
        }
    }

    /// The field a refusal names in `error.data.field`.
    #[must_use]
    pub fn field(&self) -> Option<&'static str> {
        match self {
            Self::Name => Some("name"),
            Self::ShopAddress => Some("shop_address"),
            Self::About(_) => Some("about"),
            Self::CollectionsTooMany | Self::CollectionShape(_, _) => Some("collections"),
            Self::FeaturedShape => Some("featured"),
            Self::Images(_) => Some("images"),
        }
    }

    /// The index of the collection a `collection-shape` refusal names.
    #[must_use]
    pub fn data_collection(&self) -> Option<usize> {
        match self {
            Self::CollectionShape(index, _) => Some(*index),
            _ => None,
        }
    }

    /// The message names the collection's own limits, so a client does not
    /// need a second rule for how many offerings a section holds.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::CollectionShape(index, message) => {
                format!(
                    "collection {index}: {message} (at most {MAX_COLLECTION_INTENTS} offerings, \
                     each id once, and a name of at most {MAX_COLLECTION_NAME_LEN} bytes)"
                )
            }
            Self::About(message) => {
                format!(
                    "the about text is not valid: {message} (at most {MAX_STOREFRONT_ABOUT_LEN} \
                     bytes)"
                )
            }
            other => other.to_string(),
        }
    }
}
