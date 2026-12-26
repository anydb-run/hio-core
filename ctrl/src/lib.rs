//! Single-core `!Send` asynchronous control primitives for `hio`.
//!
//! Covers jittered exponential backoff, keyed sliding-window rate limiting,
//! monotonic deadline checks, single-flight request coalescing, and futures
//! raced against an abort signal and a deadline, without atomic
//! synchronization or cross-thread overhead.

mod backoff;
mod deadline;
mod flight;
mod guard;
mod rate;

pub use backoff::{
  AbortableBackoff, BackoffErr, BackoffResult, BackoffState, CAS_BACKOFF_BASE_US,
  CAS_BACKOFF_CAP_US, ExpBackoff, cas_backoff_dur, cas_backoff_wait, equal_jitter_us,
};
pub use deadline::{DeadlineCheck, DeadlineElapsed, min_nonzero_3, min_nonzero_4, smaller_nonzero};
pub use flight::{FlightLead, SingleFlight};
pub use guard::{Guarded, GuardedOut};
pub use rate::{DEFAULT_MAX_KEYS, WindowRateLimiter};
