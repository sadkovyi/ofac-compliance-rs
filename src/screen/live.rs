use std::{
    sync::{Arc, Mutex, PoisonError, RwLock, TryLockError},
    time::SystemTime,
};

use super::{Indexes, Screener};
use crate::{Error, Result, Snapshot};

/// An in-process screener that publishes all configured lists together.
/// Pin the current screener once per request or batch with [`Self::current`].
/// The application decides when and how to refresh publications.
#[derive(Debug)]
pub struct LiveScreener {
    current: RwLock<Arc<Screener>>,
    refreshing: Mutex<()>,
}

impl LiveScreener {
    /// Start serving a complete screener after checking its freshness policy.
    pub fn new(initial: Screener) -> Result<Self> {
        validate_freshness(&initial)?;
        Ok(Self {
            current: RwLock::new(Arc::new(initial)),
            refreshing: Mutex::new(()),
        })
    }

    /// Pin the active indexes and source metadata. The lock is released before
    /// returning. Queries through this handle continue to evaluate freshness.
    pub fn current(&self) -> Arc<Screener> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Load a replacement for each active list in list order. The callback
    /// receives the previous snapshot so it can perform conditional acquisition.
    /// All acquisition and indexing run on the calling thread, outside the
    /// reader lock. Identical source digests allow reuse of the existing indexes.
    ///
    /// Checks list identity, validation time, and the original freshness policy
    /// before publication. Any error preserves the entire active screener.
    /// An overlapping call returns [`Error::RefreshInProgress`] before loading.
    pub fn refresh(
        &self,
        mut load: impl FnMut(&Snapshot) -> Result<Snapshot>,
    ) -> Result<Arc<Screener>> {
        // This mutex guards admission only. If a loader unwinds, a subsequent
        // refresh can start from the last completely published screener.
        let _writer = match self.refreshing.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::WouldBlock) => return Err(Error::RefreshInProgress),
            Err(TryLockError::Poisoned(err)) => err.into_inner(),
        };
        let previous = self.current();
        let mut snapshots = Vec::with_capacity(previous.snapshots.len());
        let mut changed = false;
        for old in previous.snapshots() {
            let new = load(old)?;
            if new.metadata.list != old.metadata.list {
                return Err(Error::UnexpectedList {
                    expected: old.metadata.list,
                    received: new.metadata.list,
                });
            }
            if new.metadata.validated_at < old.metadata.validated_at {
                return Err(Error::OlderValidation(old.metadata.list));
            }
            changed |= new.metadata.digest != old.metadata.digest;
            snapshots.push(new);
        }
        let indexes = if changed {
            Arc::new(Indexes::build(&snapshots))
        } else {
            Arc::clone(&previous.indexes)
        };
        let next = Arc::new(Screener {
            snapshots,
            policy: previous.policy,
            indexes,
        });
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        validate_freshness(&next)?;
        *current = Arc::clone(&next);
        Ok(next)
    }
}

fn validate_freshness(screener: &Screener) -> Result<()> {
    let now = SystemTime::now();
    for snapshot in screener.snapshots() {
        snapshot.freshness(screener.policy, now)?;
    }
    Ok(())
}
