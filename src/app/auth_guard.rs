//! Process-wide single-flight guards for Microsoft authentication.
//!
//! Device-code sign-in and refresh-token rotation must not run twice at once. A
//! second device-code flow opens a duplicate browser tab and code, while two
//! refresh flows race on the same rotating refresh token and invalidate each
//! other. Both guards are acquired before a worker thread is spawned and are
//! released by `Drop`, which covers success, error, timeout and unwinding-panic
//! exits alike.
//!
//! The primitives are instance based so they can be unit tested without
//! touching the process-wide slots, the network or secure storage.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// One-slot, non-blocking single-flight latch.
pub struct SingleFlight {
    held: AtomicBool,
}

impl SingleFlight {
    pub const fn new() -> Self {
        Self {
            held: AtomicBool::new(false),
        }
    }

    /// Take the slot, or return `None` while another holder owns it.
    pub fn try_acquire(&self) -> Option<Permit<'_>> {
        self.held
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Permit { slot: self })
    }
}

impl Default for SingleFlight {
    fn default() -> Self {
        Self::new()
    }
}

/// Exclusive ownership of a [`SingleFlight`] slot; dropping it releases the slot.
pub struct Permit<'a> {
    slot: &'a SingleFlight,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.slot.held.store(false, Ordering::Release);
    }
}

/// Non-blocking single-flight registry keyed by account ID.
pub struct KeyedSingleFlight {
    active: Mutex<HashSet<String>>,
}

impl KeyedSingleFlight {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(HashSet::new()),
        }
    }

    /// Take the slot for `key`, or return `None` if it is already held.
    pub fn try_acquire(self: &Arc<Self>, key: &str) -> Option<KeyedPermit> {
        let key = key.to_string();
        if !self.active().insert(key.clone()) {
            return None;
        }
        Some(KeyedPermit {
            owner: Arc::clone(self),
            key,
        })
    }

    fn active(&self) -> MutexGuard<'_, HashSet<String>> {
        // Only short set operations run under this lock. Recovering from a
        // poisoned mutex keeps one panicking worker from disabling refreshes
        // for the rest of the process.
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for KeyedSingleFlight {
    fn default() -> Self {
        Self::new()
    }
}

/// Exclusive ownership of one key in a [`KeyedSingleFlight`].
pub struct KeyedPermit {
    owner: Arc<KeyedSingleFlight>,
    key: String,
}

impl Drop for KeyedPermit {
    fn drop(&mut self) {
        self.owner.active().remove(&self.key);
    }
}

static INTERACTIVE_SIGN_IN: SingleFlight = SingleFlight::new();
static INTERACTIVE_CANCEL: AtomicBool = AtomicBool::new(false);
static SESSION_REFRESHES: OnceLock<Arc<KeyedSingleFlight>> = OnceLock::new();

fn session_refreshes() -> &'static Arc<KeyedSingleFlight> {
    SESSION_REFRESHES.get_or_init(|| Arc::new(KeyedSingleFlight::new()))
}

/// Become the one interactive Microsoft device-code sign-in in this process.
pub fn try_begin_interactive_sign_in() -> Option<Permit<'static>> {
    let permit = INTERACTIVE_SIGN_IN.try_acquire()?;
    // A fresh attempt starts uncancelled; the flag only belongs to the flow
    // that is currently holding the slot.
    INTERACTIVE_CANCEL.store(false, Ordering::Release);
    Some(permit)
}

/// True while a device-code sign-in loop is running.
pub fn interactive_sign_in_active() -> bool {
    INTERACTIVE_SIGN_IN.held.load(Ordering::Acquire)
}

/// Ask the running sign-in loop to stop before its next poll. The loop can be
/// sleeping for the device-code interval, so cancellation is not instant.
pub fn cancel_interactive_sign_in() {
    INTERACTIVE_CANCEL.store(true, Ordering::Release);
}

/// Consume the cancellation request for the running flow.
pub fn take_interactive_sign_in_cancel() -> bool {
    INTERACTIVE_CANCEL.swap(false, Ordering::AcqRel)
}

/// Become the one refresh owner for `account_id` in this process.
pub fn try_begin_session_refresh(account_id: &str) -> Option<KeyedPermit> {
    session_refreshes().try_acquire(account_id)
}

#[cfg(test)]
mod tests {
    use super::{KeyedSingleFlight, SingleFlight};
    use std::sync::Arc;

    #[test]
    fn single_flight_holds_one_permit_at_a_time() {
        let slot = SingleFlight::new();
        let first = slot.try_acquire().expect("first acquire succeeds");
        assert!(
            slot.try_acquire().is_none(),
            "second acquire must fail while the slot is held"
        );
        drop(first);
        let again = slot.try_acquire().expect("slot is reusable after release");
        drop(again);
        assert!(
            slot.try_acquire().is_some(),
            "slot remains reusable after repeated acquire/release"
        );
    }

    #[test]
    fn single_flight_permit_is_released_during_unwind() {
        let slot = SingleFlight::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _permit = slot.try_acquire().expect("first acquire succeeds");
            panic!("worker panicked");
        }));
        assert!(result.is_err());
        assert!(
            slot.try_acquire().is_some(),
            "drop guard must release the slot while unwinding"
        );
    }

    #[test]
    fn interactive_cancel_is_scoped_to_the_active_flow() {
        let permit = super::try_begin_interactive_sign_in().expect("test owns the global slot");
        assert!(super::interactive_sign_in_active());
        super::cancel_interactive_sign_in();
        assert!(super::take_interactive_sign_in_cancel());
        assert!(
            !super::take_interactive_sign_in_cancel(),
            "a cancellation is consumed once"
        );
        drop(permit);
        assert!(!super::interactive_sign_in_active());
        let next = super::try_begin_interactive_sign_in().expect("slot is reusable");
        assert!(
            !super::take_interactive_sign_in_cancel(),
            "a new flow must not inherit the previous cancellation"
        );
        drop(next);
    }

    #[test]
    fn keyed_flight_is_per_account() {
        let slots = Arc::new(KeyedSingleFlight::new());
        let a = slots.try_acquire("acct-a").expect("acquire acct-a");
        assert!(
            slots.try_acquire("acct-a").is_none(),
            "second refresh of the same account must fail"
        );
        let b = slots
            .try_acquire("acct-b")
            .expect("a different account is independent");
        drop(a);
        let a2 = slots
            .try_acquire("acct-a")
            .expect("acct-a is reusable after release");
        drop((b, a2));
    }

    #[test]
    fn keyed_flight_permit_is_released_during_unwind() {
        let slots = Arc::new(KeyedSingleFlight::new());
        let worker_slots = Arc::clone(&slots);
        let result = std::panic::catch_unwind(move || {
            let _permit = worker_slots.try_acquire("acct-a").expect("acquire");
            panic!("worker panicked");
        });
        assert!(result.is_err());
        assert!(
            slots.try_acquire("acct-a").is_some(),
            "drop guard must release the account during unwinding"
        );
    }

    #[test]
    fn poisoned_keyed_registry_stays_usable() {
        let slots = Arc::new(KeyedSingleFlight::new());
        let poisoner = Arc::clone(&slots);
        let result = std::panic::catch_unwind(move || {
            let _held = poisoner.active.lock().expect("lock");
            panic!("poison the registry mutex");
        });
        assert!(result.is_err());
        assert!(
            slots.try_acquire("acct-a").is_some(),
            "a poisoned registry mutex must not disable refreshes"
        );
    }
}
