#[derive(Debug)]
pub enum Error {
    Client(eth::Error),
    StreamEnd,
    /// A user-initiated `Interrupt::Stop` (Ctrl+C / service shutdown) propagated out of a block
    /// fetch. This is **not** a connection failure: the outer `StreamRoots` layer recognizes it
    /// and exits cleanly instead of attempting to reconnect.
    Shutdown,
    /// A block whose parent hash is not the hash of the block delivered before it: the endpoint
    /// served a different fork, or the source chain reorged deeper than the maturity lag.
    ParentMismatch {
        height: u64,
        parent_hash: attestor_primitives::Digest,
        expected: attestor_primitives::Digest,
    },
}

impl Error {
    /// True when this error represents a user-initiated graceful shutdown rather than a
    /// recoverable connection failure. Callers must not reconnect on this.
    pub fn is_shutdown(&self) -> bool {
        matches!(self, Self::Shutdown)
    }

    /// True when the block fetch failed in a way no reconnect can fix; see
    /// [`eth::Error::is_unrecoverable`].
    pub fn is_unrecoverable(&self) -> bool {
        matches!(self, Self::Client(err) if err.is_unrecoverable())
    }

    /// True when the endpoints answered but one block could not be used, as opposed to the
    /// connection failing; see [`eth::Error::is_block_level`].
    pub fn is_block_level(&self) -> bool {
        matches!(self, Self::ParentMismatch { .. })
            || matches!(self, Self::Client(err) if err.is_block_level())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Client(err) => write!(f, "{err}"),
            Self::StreamEnd => write!(f, "Unexpected end of stream"),
            Self::Shutdown => write!(f, "shutdown requested"),
            Self::ParentMismatch {
                height,
                parent_hash,
                expected,
            } => write!(
                f,
                "block {height} has parent hash {parent_hash:?}, expected {expected:?} \
                 (hash of block {})",
                height.saturating_sub(1)
            ),
        }
    }
}
impl std::error::Error for Error {}
