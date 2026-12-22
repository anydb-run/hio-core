//! 1 Hz reclaim-hook registry.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};
use core::{
  cell::{Cell, RefCell},
  marker::PhantomData,
  mem::take,
};

use hio_slab::{GenSlab, ReadyKey};
use hio_trait::ReclaimHook;

use super::entry::{try_register_reclaim, unregister_reclaim};
use crate::{ExecError, portable::guard_unwind};

/// Period of the idle-memory reclaim tick, in nanoseconds.
pub const RECLAIM_INTERVAL_NS: u64 = 1_000_000_000;

/// Handle of one registered reclaim hook.
///
/// The value records the context that accepted the registration together with
/// the encoded [`ReadyKey`] of the hook in that context's generation-tagged slot
/// table. An unregister therefore finds the entry in O(1), a stale handle can
/// never name a hook that reused the slot, and a slot that drops while another
/// context is entered still resolves its own owner.
///
/// The value is `!Send`: `ctx_id` is unique only within the owning thread, so a
/// handle moved to another thread would either miss the owner in that thread's
/// context map or collide with a local context of the same identifier.
///
/// ```compile_fail
/// fn need_send<T: Send>() {}
/// need_send::<hio_exec::ReclaimId>();
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReclaimId {
  /// Context that accepted the registration.
  pub(crate) ctx_id: u32,
  /// Encoded slot key inside that context's hook table.
  pub(crate) key: ReadyKey,
  /// `ctx_id` is unique only within the owning thread.
  _marker: PhantomData<*mut ()>,
}

/// One executor registration owned by the value that needs the reclaim tick.
///
/// The slot keeps registration idempotent, records the handle a hook needs for
/// self-removal, and unregisters on drop. An owner that learns its target is
/// gone while the hook itself is still held by the executor calls
/// [`ReclaimSlot::disarm`], because the hook cannot be dropped while the
/// registry owns it.
///
/// # Thread affinity
///
/// A slot is `!Send + !Sync`: a [`ReclaimId`] only names a hook in the core
/// context that registered it, so moving the slot to another core is a compile
/// error.
///
/// ```compile_fail
/// fn need_send<T: Send>() {}
/// need_send::<hio_exec::ReclaimSlot>();
/// ```
pub struct ReclaimSlot {
  /// Handle of the successful registration.
  id: Cell<Option<ReclaimId>>,
  /// Keeps the slot on the core whose context owns the registration.
  _marker: PhantomData<*mut ()>,
}

impl ReclaimSlot {
  /// Builds an unarmed slot.
  #[inline]
  pub const fn new() -> Self {
    Self {
      id: Cell::new(None),
      _marker: PhantomData,
    }
  }

  /// Whether a hook is already registered.
  #[inline]
  pub fn is_armed(&self) -> bool {
    self.id.get().is_some()
  }

  /// Handle of the registered hook, when armed.
  #[inline]
  pub fn id(&self) -> Option<ReclaimId> {
    self.id.get()
  }

  /// Registers `hook` once on the entered core context.
  ///
  /// Later calls return the existing handle without touching the registry, so
  /// a request path can repeat the call on every lookup. The registration
  /// failure is returned unchanged; nothing is cached, so the next call retries
  /// it once a context is entered.
  pub fn arm(&self, hook: Rc<dyn ReclaimHook>) -> Result<ReclaimId, ExecError> {
    if let Some(id) = self.id.get() {
      return Ok(id);
    }
    let id = try_register_reclaim(hook)?;
    self.id.set(Some(id));
    Ok(id)
  }

  /// Records a handle registered through an [`Executor`](crate::Executor).
  ///
  /// An executor-owned registration does not pass through the context helper,
  /// so the caller hands the handle here to keep drop and self-removal working.
  #[inline]
  pub fn track(&self, id: ReclaimId) -> ReclaimId {
    self.id.set(Some(id));
    id
  }

  /// Removes the hook from its executor and returns whether one was armed.
  ///
  /// The hook is resolved through the owning context recorded in the handle, so
  /// no context needs to be entered. Once the owner is gone its `clear` already
  /// released every hook, so there is nothing left to remove.
  pub fn disarm(&self) -> bool {
    self.id.take().is_some_and(unregister_reclaim)
  }
}

impl Default for ReclaimSlot {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for ReclaimSlot {
  fn drop(&mut self) {
    // The handle names its owner, so dropping outside the drive loop still
    // removes the hook; a destroyed owner already released it in `clear`.
    if let Some(id) = self.id.take() {
      unregister_reclaim(id);
    }
  }
}

/// One hook snapshot element: the key still stored and the handle it names.
type HookSnap<H> = (ReadyKey, Rc<H>);

/// Shared snapshot-and-clear hook registry keyed by generation-guarded `ReadyKey`.
pub(crate) struct CoreHookTbl<H: ?Sized> {
  hook_tbl: RefCell<GenSlab<Rc<H>>>,
  snap_li: RefCell<Vec<HookSnap<H>>>,
}

impl<H: ?Sized> CoreHookTbl<H> {
  #[inline]
  fn new() -> Self {
    Self {
      hook_tbl: RefCell::new(GenSlab::new()),
      snap_li: RefCell::new(Vec::new()),
    }
  }

  #[inline]
  fn insert(&self, hook: Rc<H>) -> ReadyKey {
    self.hook_tbl.borrow_mut().insert(hook)
  }

  #[inline]
  fn remove(&self, key: ReadyKey) -> bool {
    let removed = self.hook_tbl.borrow_mut().remove(key);
    removed.is_some()
  }

  #[inline]
  fn is_empty(&self) -> bool {
    self.hook_tbl.borrow().is_empty()
  }

  /// Visits every still-live hook in a reused snapshot buffer outside the table borrow.
  fn for_each_live(&self, mut invoke: impl FnMut(&H)) -> usize {
    let mut snap_li = take(&mut *self.snap_li.borrow_mut());
    snap_li.clear();
    {
      let hook_tbl = self.hook_tbl.borrow();
      if hook_tbl.is_empty() {
        *self.snap_li.borrow_mut() = snap_li;
        return 0;
      }
      snap_li.extend(hook_tbl.iter().map(|(key, hook)| (key, Rc::clone(hook))));
    }
    let mut ran_cnt = 0;
    for (key, hook) in &snap_li {
      if !self.hook_tbl.borrow().contains(*key) {
        continue;
      }
      let _ = guard_unwind(|| invoke(hook));
      ran_cnt += 1;
    }
    snap_li.clear();
    *self.snap_li.borrow_mut() = snap_li;
    ran_cnt
  }

  /// Removes every hook and releases `Rc` handles outside table borrows.
  fn clear(&self) {
    let mut snap_li = take(&mut *self.snap_li.borrow_mut());
    loop {
      {
        let hook_tbl = self.hook_tbl.borrow();
        snap_li.extend(hook_tbl.iter().map(|(key, hook)| (key, Rc::clone(hook))));
      }
      {
        let mut hook_tbl = self.hook_tbl.borrow_mut();
        for (key, _) in &snap_li {
          let _ = hook_tbl.remove(*key);
        }
      }
      snap_li.clear();
      if self.hook_tbl.borrow().is_empty() {
        break;
      }
    }
    *self.snap_li.borrow_mut() = snap_li;
  }
}

/// Handle of one registered post-park wake hook.
///
/// The handle records the owning context id and slot key on this thread, so it
/// is `!Send`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WakeHookId {
  pub(crate) ctx_id: u32,
  pub(crate) key: ReadyKey,
  _marker: PhantomData<*mut ()>,
}

/// Hooks invoked immediately after a blocking reactor wait returns.
///
/// Unlike reclaim hooks, wake hooks never arm timers or wake intervals, so an
/// idle executor continues to park unbounded.
pub(crate) struct WakeHookList {
  ctx_id: u32,
  tbl: CoreHookTbl<dyn Fn()>,
  _marker: PhantomData<*mut ()>,
}

impl WakeHookList {
  #[inline]
  pub(crate) fn new(ctx_id: u32) -> Self {
    Self {
      ctx_id,
      tbl: CoreHookTbl::new(),
      _marker: PhantomData,
    }
  }

  pub(crate) fn register(&self, hook: Rc<dyn Fn()>) -> WakeHookId {
    WakeHookId {
      ctx_id: self.ctx_id,
      key: self.tbl.insert(hook),
      _marker: PhantomData,
    }
  }

  pub(crate) fn unregister(&self, key: ReadyKey) -> bool {
    self.tbl.remove(key)
  }

  pub(crate) fn fire(&self) -> usize {
    if self.tbl.is_empty() {
      return 0;
    }
    self.tbl.for_each_live(|hook| hook())
  }

  pub(crate) fn clear(&self) {
    self.tbl.clear();
  }
}

/// Hooks that run on the 1 Hz reclaim tick of one core.
pub(crate) struct ReclaimHookList {
  /// Context that owns every handle this list hands out.
  ctx_id: u32,
  /// Shared snapshot hook table.
  tbl: CoreHookTbl<dyn ReclaimHook>,
  /// Clock reading of the last reclaim tick.
  last_reclaim_ns: Cell<u64>,
  /// Cached hint indicating whether at least one registered hook was alive
  /// at the latest register/unregister/clear/1 Hz tick.
  has_active_cache: Cell<bool>,
  /// Keeps the list `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl ReclaimHookList {
  /// Creates the list of `ctx_id` whose first tick is due one interval after `origin_ns`.
  #[inline]
  pub(crate) fn new(origin_ns: u64, ctx_id: u32) -> Self {
    Self {
      ctx_id,
      tbl: CoreHookTbl::new(),
      last_reclaim_ns: Cell::new(origin_ns),
      has_active_cache: Cell::new(false),
      _marker: PhantomData,
    }
  }

  /// Computes whether at least one registered hook is still alive.
  #[inline]
  fn compute_has_active(&self) -> bool {
    !self.is_empty()
      && self
        .tbl
        .hook_tbl
        .borrow()
        .iter()
        .any(|(_, hook)| hook.is_alive())
  }

  /// Refreshes [`Self::has_active_cache`] from the underlying table.
  #[inline]
  fn refresh_active_cache(&self) {
    self.has_active_cache.set(self.compute_has_active());
  }

  /// Registers `hook` and returns its handle.
  pub(crate) fn register(&self, hook: Rc<dyn ReclaimHook>, now_ns: u64) -> ReclaimId {
    if self.tbl.is_empty() {
      self.last_reclaim_ns.set(now_ns);
    }
    if hook.is_alive() {
      self.has_active_cache.set(true);
    }
    ReclaimId {
      ctx_id: self.ctx_id,
      key: self.tbl.insert(hook),
      _marker: PhantomData,
    }
  }

  /// Removes the hook named by `key`.
  pub(crate) fn unregister(&self, key: ReadyKey) -> bool {
    let removed = self.tbl.remove(key);
    if removed {
      self.refresh_active_cache();
    }
    removed
  }

  /// Whether no reclaim hooks are registered.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.tbl.is_empty()
  }

  /// O(1) cached check of whether any registered hook may still be alive.
  #[inline]
  pub(crate) fn has_active_cached(&self) -> bool {
    self.has_active_cache.get()
  }

  /// Whether at least one registered hook is still alive.
  #[inline]
  pub(crate) fn has_active(&self) -> bool {
    if !self.has_active_cache.get() {
      return false;
    }
    let alive = self.compute_has_active();
    if !alive {
      self.has_active_cache.set(false);
    }
    alive
  }

  /// O(1) cached nanosecond deadline of the next reclaim tick for `next_wakeup_ns`.
  #[inline]
  pub(crate) fn next_reclaim_ns_cached(&self) -> Option<u64> {
    if !self.has_active_cache.get() {
      return None;
    }
    self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS)
  }

  /// Nanosecond deadline of the next reclaim tick, or `None` when no
  /// registered hook is still alive or the interval overflows the clock.
  pub(crate) fn next_reclaim_ns(&self) -> Option<u64> {
    if !self.has_active() {
      return None;
    }
    self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS)
  }

  /// Runs every hook when a full interval passed since the last tick.
  ///
  /// A clock at `u64::MAX` has no next interval, so an overflow reports no due
  /// tick instead of firing the hooks on every turn.
  pub(crate) fn run_due(&self, now_ns: u64) -> usize {
    let Some(due) = self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS) else {
      return 0;
    };
    if now_ns < due {
      return 0;
    }
    self.last_reclaim_ns.set(now_ns);
    let ran = self.tbl.for_each_live(|hook| hook.on_reclaim(now_ns));
    self.refresh_active_cache();
    ran
  }

  /// Removes every hook, releasing them after the borrow ended.
  pub(crate) fn clear(&self) {
    self.tbl.clear();
    self.has_active_cache.set(false);
  }
}

/// [`ReclaimHook`] that only keeps its owner alive weakly.
///
/// Downstream pools and caches register this wrapper instead of a strong `Rc`
/// clone, so the executor's 1 Hz tick never extends the lifetime of an owner a
/// caller already dropped. An upgrade per tick is the whole cost; once the owner
/// is gone the tick becomes a no-op, [`ReclaimHook::is_alive`] reports `false`
/// and [`ReclaimHook::has_reclaim`] reports `false` too, which lets an
/// otherwise idle loop park unbounded.
///
/// The wrapper is `!Send + !Sync` like the hook list it belongs to, because the
/// owner is an `Rc` bound to one core.
pub struct WeakReclaim<T: ?Sized> {
  /// Owner upgraded for every reclaim tick.
  target: Weak<T>,
}

impl<T: ?Sized> WeakReclaim<T> {
  /// Wraps `target` without keeping it alive.
  #[inline]
  pub fn new(target: &Rc<T>) -> Self {
    Self {
      target: Rc::downgrade(target),
    }
  }

  /// Whether the owner is still alive.
  #[inline]
  pub fn is_alive(&self) -> bool {
    self.target.strong_count() > 0
  }
}

impl<T: ReclaimHook + ?Sized> ReclaimHook for WeakReclaim<T> {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    if let Some(target) = self.target.upgrade() {
      target.on_reclaim(now_ns);
    }
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self
      .target
      .upgrade()
      .is_some_and(|target| target.has_reclaim())
  }

  #[inline]
  fn is_alive(&self) -> bool {
    WeakReclaim::is_alive(self)
  }
}

#[cfg(test)]
#[path = "../../tests/unit/reclaim.rs"]
mod test;
