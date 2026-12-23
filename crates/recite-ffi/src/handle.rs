use std::sync::atomic::{AtomicU64, Ordering};

/// Shared by every kind of handle, so a handle of one kind never names something of another.
static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);

macro_rules! handle_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) struct $name(u64);

        impl $name {
            pub(crate) fn allocate() -> Self {
                Self(NEXT_HANDLE.fetch_add(1, Ordering::Relaxed))
            }

            /// A handle as the host passed it, which may name nothing.
            pub(crate) fn from_abi(raw: u64) -> Self {
                Self(raw)
            }

            pub(crate) fn to_abi(self) -> u64 {
                self.0
            }
        }
    };
}

handle_type!(
    /// A compiled asset the host loaded.
    AssetHandle
);
handle_type!(
    /// A catalogue the host created.
    CatalogHandle
);
handle_type!(
    /// A session the host prepared or started.
    SessionHandle
);
