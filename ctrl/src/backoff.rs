//! Fully jittered exponential backoff for single-core retry loops.
//!
//! Every attempt draws a delay in `1..=ceiling` instead of sleeping for a fixed
//! period, spreading competing callers cleanly. Delays are clamped against an
//! optional monotonic deadline so the final retry never overshoots.

use core::time::Duration;
use std::time::Instant;

use hio_exec::{Either, select, sleep};
use hio_sync::AbortToken;
use thiserror::Error;

use super::deadline::DeadlineCheck;

/// Delay ceiling of attempt zero in microseconds.
pub const CAS_BACKOFF_BASE_US: u64 = 1_000;
/// Largest delay one retry may draw, in microseconds.
pub const CAS_BACKOFF_CAP_US: u64 = 16_000;

/// Failure returned by a bounded backoff wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BackoffErr {
  /// The cooperative abort token triggered before or during the backoff wait.
  #[error("backoff aborted")]
  Aborted,
  /// The monotonic deadline expired before or at the end of the backoff wait.
  #[error("backoff deadline elapsed")]
  TimedOut,
}

/// Result alias for backoff waits.
pub type BackoffResult<T> = Result<T, BackoffErr>;

/// Exponential backoff policy shared by retry loops.
///
/// The ceiling doubles per attempt from `base_us` up to `cap_us`, and the
/// actual delay is drawn uniformly from `1..=ceiling`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpBackoff {
  base_us: u64,
  cap_us: u64,
  max_shift: u32,
}

impl ExpBackoff {
  /// Builds a policy, clamping the cap up to the base and the shift to 63.
  #[inline]
  #[must_use]
  pub const fn new(base_us: u64, cap_us: u64, max_shift: u32) -> Self {
    Self {
      base_us,
      cap_us: if cap_us < base_us { base_us } else { cap_us },
      max_shift: if max_shift > 63 { 63 } else { max_shift },
    }
  }

  /// Policy matching the compare-and-swap retry constants.
  #[inline]
  #[must_use]
  pub const fn cas() -> Self {
    Self::new(CAS_BACKOFF_BASE_US, CAS_BACKOFF_CAP_US, 4)
  }

  /// Delay ceiling of attempt zero.
  #[inline]
  #[must_use]
  pub const fn base_us(self) -> u64 {
    self.base_us
  }

  /// Largest delay this policy ever draws.
  #[inline]
  #[must_use]
  pub const fn cap_us(self) -> u64 {
    self.cap_us
  }

  /// Largest shift applied to the base delay.
  #[inline]
  #[must_use]
  pub const fn max_shift(self) -> u32 {
    self.max_shift
  }

  /// Draws one fully jittered delay for `attempt`.
  #[inline]
  #[must_use]
  pub fn delay(self, attempt: u32) -> Duration {
    Duration::from_micros(1 + jitter_us(self, attempt))
  }

  /// Starts a stateful retry sequence under this policy.
  #[inline]
  #[must_use]
  pub const fn state(self) -> BackoffState {
    BackoffState {
      cfg: self,
      attempt: 0,
    }
  }
}

impl Default for ExpBackoff {
  #[inline]
  fn default() -> Self {
    Self::cas()
  }
}

/// Draws the jittered microsecond delay, excluding the one-microsecond floor.
#[inline]
fn jitter_us(cfg: ExpBackoff, attempt: u32) -> u64 {
  let shift_len = attempt.min(cfg.max_shift);
  let ceiling = cfg
    .base_us
    .checked_shl(shift_len)
    .unwrap_or(cfg.cap_us)
    .min(cfg.cap_us)
    .max(1);
  fastrand::u64(0..ceiling)
}

/// Stateful exponential-backoff sequence with an attempt counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffState {
  cfg: ExpBackoff,
  attempt: u32,
}

impl BackoffState {
  /// Starts a fresh sequence under `cfg`.
  #[inline]
  #[must_use]
  pub const fn new(cfg: ExpBackoff) -> Self {
    Self { cfg, attempt: 0 }
  }

  /// Number of delays already handed out.
  #[inline]
  #[must_use]
  pub const fn attempt(self) -> u32 {
    self.attempt
  }

  /// Policy in force.
  #[inline]
  #[must_use]
  pub const fn cfg(self) -> ExpBackoff {
    self.cfg
  }

  /// Draws the delay for the current attempt and advances the counter.
  #[inline]
  pub fn next_delay(&mut self) -> Duration {
    let delay = self.cfg.delay(self.attempt);
    self.attempt = self.attempt.saturating_add(1);
    delay
  }

  /// Returns to attempt zero after a success.
  #[inline]
  pub const fn reset(&mut self) {
    self.attempt = 0;
  }
}

/// Retry loop that races every delay against a deadline and an abort token.
///
/// The deadline is clamped before sleeping so the last attempt never overshoots
/// the configured limit, and an abort during the sleep returns immediately with
/// [`BackoffErr::Aborted`].
#[derive(Debug)]
pub struct AbortableBackoff<'a> {
  state: BackoffState,
  check: DeadlineCheck,
  abort: &'a AbortToken,
}

impl<'a> AbortableBackoff<'a> {
  /// Binds a policy to an optional monotonic deadline and cooperative abort token.
  #[inline]
  #[must_use]
  pub const fn new(cfg: ExpBackoff, deadline: Option<Instant>, abort: &'a AbortToken) -> Self {
    Self {
      state: cfg.state(),
      check: DeadlineCheck::new(deadline),
      abort,
    }
  }

  /// Binds a policy to an existing [`DeadlineCheck`] and cooperative abort token.
  #[inline]
  #[must_use]
  pub const fn from_check(cfg: ExpBackoff, check: DeadlineCheck, abort: &'a AbortToken) -> Self {
    Self {
      state: cfg.state(),
      check,
      abort,
    }
  }

  /// Configured deadline, if any.
  #[inline]
  #[must_use]
  pub const fn deadline(&self) -> Option<Instant> {
    self.check.deadline()
  }

  /// Number of completed attempts.
  #[inline]
  #[must_use]
  pub const fn attempt(&self) -> u32 {
    self.state.attempt()
  }

  /// Returns to attempt zero after a success.
  #[inline]
  pub const fn reset(&mut self) {
    self.state.reset();
  }

  /// Waits one clamped retry delay and returns the duration actually slept.
  ///
  /// # Errors
  /// Returns [`BackoffErr::Aborted`] if the abort token fired, or
  /// [`BackoffErr::TimedOut`] if the deadline expired before or during sleep.
  pub async fn wait(&mut self) -> BackoffResult<Duration> {
    if self.abort.is_aborted() {
      return Err(BackoffErr::Aborted);
    }
    let now = Instant::now();
    if self.check.is_expired(now) {
      return Err(BackoffErr::TimedOut);
    }
    let raw_delay = self.state.next_delay();
    let (delay, clamped) = self.check.clamp_delay(now, raw_delay);
    if delay.is_zero() {
      return Ok(delay);
    }
    match select(self.abort.aborted(), sleep(delay)).await {
      Either::Left(()) => Err(BackoffErr::Aborted),
      Either::Right(()) => {
        if clamped || self.check.is_expired(Instant::now()) {
          Err(BackoffErr::TimedOut)
        } else {
          Ok(delay)
        }
      }
    }
  }
}

/// Draws one bounded, fully jittered delay for retry `attempt`.
///
/// `attempt` zero already carries sub-millisecond jitter. A zero remaining
/// budget yields a zero delay so the caller can check the deadline and stop.
#[inline]
#[must_use]
pub fn cas_backoff_dur(attempt: u32, remaining: Option<Duration>) -> Duration {
  let mut delay = ExpBackoff::cas().delay(attempt);
  if let Some(remaining) = remaining {
    delay = delay.min(remaining);
  }
  delay
}

/// Sleeps for one bounded retry delay, honouring `deadline`.
///
/// # Errors
/// Returns [`BackoffErr::TimedOut`] when `deadline` already expired before or
/// after sleeping.
pub async fn cas_backoff_wait(attempt: u32, deadline: Option<Instant>) -> BackoffResult<()> {
  let check = DeadlineCheck::new(deadline);
  let now = Instant::now();
  if check.is_expired(now) {
    return Err(BackoffErr::TimedOut);
  }
  let delay = cas_backoff_dur(attempt, check.remaining(now));
  if !delay.is_zero() {
    sleep(delay).await;
  }
  if check.is_expired(Instant::now()) {
    Err(BackoffErr::TimedOut)
  } else {
    Ok(())
  }
}
