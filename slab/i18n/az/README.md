[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime-unun aşağı yaddaşlı əsas təbəqəsi tək nüvəli hadisə dövrü üçün üç struktur blok təqdim edir: intruziv gözləmə zənciri, səhifələrlə idarə olunan icrada olan slotlar və deskriptorların hazır vəziyyətini keşləyən cədvəl.

Tamamlanma əsaslı sistem çağırışları qayıdana qədər buferi və platforma strukturlarını saxlayır, lakin tapşırıq əvvəlcədən ləğv edilə bilər; scheduler həmçinin oyadıcıları FIFO qaydasında boşaltmalı və kernelin yalnız bir dəfə bildirdiyi edge hadisələrini istifadəçi tərəfində saxlamalıdır. Üç strukturun hamısı yalnız bir nüvəyə aiddir, thread-lər arasında paylaşılmır.

## Əsas xüsusiyyətlər

- İntruziv gözləmə zənciri: `LinkNode` 16 bayt tutur və əvvəl/arxa göstəriciləri ilə sabit ofset vasitəsilə yerləşdirilir; siyahı elementlərə sahib deyil, `DrainGuard` sentinel vasitəsilə reentrant-təhlükəsiz FIFO boşaltma həyata keçirir, callback-lər sentinel-dən sonra növbəyə yazmağa davam edə bilər.
- İcrada olan slot: `InFlightSlot` dəqiq 64 baytdır, `SlotCtx` 0 ofsetində yerləşir, platformanın örtük strukturu slot ünvanını birbaşa kernelə verə bilər.
- Yetim yük: ləğv zamanı ölçüsü 24 baytdan çox olmayan və düzülməsi 8 baytdan çox olmayan yüklər inline saxlanılır, qalan yüklər boxing-ə salınır; hər ikisi yalnız tamamlanma gəldikdə buraxılır, destruktor yenə də sahib nüvədə qalır.
- Səhifələnmiş slab: hər səhifə 4KB-dır və 64 slot tutur; iki səviyyəli `u64` bit xəritəsi boş səhifəni və boş slotu tapmaq üçün hər dəfə bir `trailing_zeros` istifadə edir.
- Uyğunlaşan geri qaytarma: `PagedSlab::reclaim_idle` tam ədədli EWMA ilə aktiv slotların sayını təxmin edir və yalnız maskası tam dolu olan səhifələri buraxır.
- ABA-nın qarşısının alınması: geri qaytarılan səhifənin maksimum generasiyası monoton `gen_floor`-u qaldırır; yeni səhifələr daha yüksək generasiyadan başlayır, gecikmiş tamamlanmalar təkrar istifadə olunan slota düşmür.
- Hazır keş: `ReadySlot` 48 baytdan çox deyil, `ReadyMask`, oxuna bilən bayt sayı və oxu, yazma tərəflərinin oyadıcılarını saxlayır; seqmentin geri qaytarılması da slotların tam boş olmasını tələb edir.
- Tək müqayisə ilə canlılıq təyini: slot generasiyanı olduğu kimi 64 bitlik sözün aşağı 32 bitinə yerləşdirir, ən yüksək bit boş işarəsi üçün saxlanılır; `GEN_MAX`-dan böyük açarlar əvvəlcədən rədd edilir, bir müqayisə ilə canlı olub-olmadığı müəyyən edilə bilər; boş slotlar, istifadədən çıxarılmış slotlar və boş kataloq qeydləri heç bir açarla uyğunlaşmır, gecikmiş hadisələr və saxta açarlar içəri keçə bilmirlər.
- Ən son slot keşi: ən son verilən və ya buraxılan slot ünvan və açar ilə birlikdə cədvəldə qalır; onun qeydiyyatı və ləğvi kataloqu oxumur, bit xəritəsinə toxunmur; bağlantı bağlanarkən dəqiq bağlantı qəbul edilərkən istiləşdirilmiş həmin keş sətrinə düşür.
- Xarici asılılıq yoxdur: yalnız standart kitabxana və `hio_trait`-in layout təsdiqlərindən istifadə olunur; kilid, atom və nüvələrarası paylaşılan tiplər daxil edilmir.
- Kompilyasiya zamanı layout: əsas strukturlar `assert_size!` və `assert_align!` ilə bayt ölçüsü və düzülmə baxımından sabitlənir.

## Fayl tərtibi

- `src/lib.rs`: modul ixracı; açıq tiplər crate kökündən import edilir.
- `src/list.rs`: `LinkNode`, `IntrusiveList` və `DrainGuard`.
- `src/slot.rs`: 64 baytlıq `InFlightSlot`, generasiya açarı və yetim yük konteksti.
- `src/paged.rs`: 4KB səhifə, iki səviyyəli bit xəritəsi və səhifə səviyyəsində geri qaytarma.
- `src/ready.rs`: 48 bayta qədər hazır slot, seqment kataloqu və hazır keş.
- `examples/slab_basic.rs`: tam işlək nümunə.

## İstifadə və interfeys

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Tam nümunə üçün [examples/slab_basic.rs](../../examples/slab_basic.rs)-ə baxın.

## İnterfeys

### İntruziv siyahı

`LinkTarget` daxil edilmiş `LinkNode`-un bayt ofseti `NODE_OFFSET`-i göstərir; dəyər bir dəfə zəncirə daxil olduqdan sonra sabit ünvanda qalmalıdır; nümunə bunu `Box` və pin ilə həyata keçirir.

`IntrusiveList<T>` elementlərə sahib deyil, yalnız düyün göstəricilərini dəyişir.

- `new` / `is_empty`: boş siyahı yaratmaq və boş olub-olmadığını yoxlamaq.
- `push_back` / `push_front`: sondan və ya əvvəldən siyahıya daxil etmək; çağıran tərəf hədəfin sabit olduğunu və başqa siyahıya bağlanmadığını təmin edir.
- `peek_front` / `peek_back`: başdakı və ya sondakı hədəfi siyahıdan çıxarmadan oxumaq.
- `pop_front` / `pop_back`: siyahıdan çıxarıb hədəfi qaytarmaq.
- `remove`: göstərilən hədəfi sabit zamanda çıxarır; hədəf siyahıya daxil deyilsə, `false` qaytarır.
- `detach_all`: bütün siyahını sabit zamanda götürür, ilkin siyahı boşaldılır.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel siyahının sonunda bu boşaltma dövrünün sərhədini qeyd edir; yalnız sentinel-dən əvvəlki elementlər pop edilir.

`DrainGuard::new` siyahının sonuna sentinel əlavə edir, `pop_next` sentinel-dən əvvəlki elementləri ardıcıl qaytarır; guard destruktoru sentinel-i çıxarır. Boşaltma zamanı callback-lər yalnız `push_back` və ya `remove` edə bilər; yeni elementlər sentinel-dən sonra düşür və bu dövrü uzatmır.

### İcrada olan slot

`SlotState`: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` və `OrphanNotif`.

`InFlightSlot` sabit 64 baytdır; vəziyyət və yetim işarəsi eyni baytda saxlanılır.

- `new`: göstərilən generasiya ilə boş slot yaradır.
- `arm`: slot boş vəziyyətdən `Submitted` vəziyyətinə keçir, əməliyyat növünü və köməkçi işarəni qeyd edir.
- `register_waker` / `complete` / `complete_notif`: oyadıcını qeydə alır, tamamlanmanı tətbiq edir; iki mərhələli əməliyyat əvvəlcə `PendingNotif` vəziyyətinə keçir, ikinci mərhələ tamamlandıqda oyadır.
- `take_result`: tamamlandıqdan sonra nəticə kodunu və tamamlanma bayrağını götürür.
- `abandon`: tapşırıq atıldıqda yükü təhvil verir; ölçüsü 24 baytdan çox olmayan və düzülməsi 8 baytdan çox olmayan yüklər inline saxlanılır, qalanları boxing-ə salınır, yalnız tamamlanma gəldikdə destruktor çağırılır; `true` qaytarılması slotun dərhal buraxıla biləcəyini bildirir.
- `abandon_keep_ctx`: kernel hələ də kontekst örtük strukturunu saxlayırsa, yalnız vəziyyəti dəyişir, yükü yazmır.
- `reset_free`: slotu təmizləyir və generasiyanı irəlilədir; generasiya tükəndikdə təkrar istifadə oluna bilməz kimi bildirir.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: vəziyyəti, işarələri və generasiyanı oxuyur.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kontekstin xam ünvanını alır; `gen_raw` / `is_free_raw` generasiyanı və boş vəziyyəti referans yaratmadan oxuyur.

`SlotCtx` 32 baytlıq birləşmədir (union), 0 ofsetində slot ünvanı ilə üst-üstə düşür.

- `empty` / `is_inline`: boş kontekst yaradır, yükün inline ola biləcəyini müəyyən edir.
- `raw_ptr`: platformaya verilən xam 32 baytlıq görünüş.
- `store_orphan` / `drop_orphan`: yetim yükü yazır və destruktor quraşdırır və ya sahib nüvədə buraxır.

`SlotKey` `idx` və `r#gen`-dən ibarətdir; `encode` / `decode` 64 bitlik söz ilə açar arasında çevirir. `CompleteAction`: `None`, `Wake` və `ReleaseSlot`.

### Səhifələnmiş slab

`PagedSlab` 4KB səhifələrlə 64 icrada olan slotu idarə edir, `SLOT_PER_PAGE` hər səhifədəki slot sayıdır, `Page` səhifə layout tipidir; kompilyasiya zamanı onun 4096 bayt və 4096 düzülmədə olduğu təsdiqlənir.

- `new` / `with_min_keep_page`: cədvəl yaradır və ən azı saxlanılacaq səhifə sayını təyin edir.
- `alloc` / `free`: yüklənmiş slotu ayırır və açar qaytarır, ya da açarla buraxır; generasiyası tükənmiş slot istifadədən çıxır və boş bit xəritəsinə qayıtmır.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: açarla xam göstərici, paylaşılan görünüş və ya eksklüziv görünüş alır; köhnəlmiş açar `None` qaytarır.
- `reclaim_idle`: monoton nanosaniyə saatını qəbul edir, EWMA hədəfinə uyğun olaraq tam boş səhifələri buraxır və səhifə sayını qaytarır.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktiv slot sayı, aktiv səhifə sayı, tutulan baytlar və yeni səhifənin generasiya başlanğıcı.

### Hazır cədvəli

`ReadyTable` deskriptor vəziyyətlərini 64 slotlu seqmentlərdə saxlayır; `READY_PER_SEG` hər seqmentdəki slot sayıdır.

- `new` / `with_min_keep_seg`: cədvəl yaradır və ən azı saxlanılacaq seqment sayını təyin edir.
- `register` / `unregister`: deskriptoru qeydə alır və `ReadyKey` qaytarır, ya da açarla qeydiyyatdan çıxarır və generasiyanı irəlilədir; ən son buraxılmış slot üstünlüklə verilir, qalanlar üçün ən aşağı boş slot seçilir.
- `mark_ready`: hazır bitlərini və oxuna bilən bayt göstəricisini birləşdirir, oxu və yazma tərəflərində oyadılmış oyadıcıları qaytarır.
- `take_rd_hint` / `peek_rd_hint`: oxuna bilən bayt göstəricisini götürür və ya oxuyur; köhnəlmiş açar `None` qaytarır.
- `poll_read` / `poll_write`: əgər hazırdırsa, keşlənmiş maskanı qaytarır; əks halda cari oyadıcını qeydə alır və `Pending` qaytarır; köhnəlmiş açar `Ready(None)` qaytarır.
- `clear_ready`: göstərilən hazır bitini silir; oxuna bilən biti təmizləyərkən bayt göstəricisini də atır.
- `reclaim_idle`: tam boş seqmentləri buraxır və seqment sayını qaytarır; istifadədən çıxarılmış slotları olan seqmentlər saxlanılır.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: xam göstərici və aktiv statistika.

`ReadyMask` qapalı 4 bitlik çoxluqdur (`u8` kimi saxlanılır); `EMPTY`, `READ`, `WRITE`, `EOF` və `ERR` sabit bitlərdir; `from_raw` naməlum bitləri atır, `raw`, `is_empty`, `has`, `has_any`, `union` və `without` bit əməliyyatlarını təqdim edir; əlavə olaraq `BitOr`, `BitOrAssign` və `BitAnd` həyata keçirilir.

`ReadyKey` `idx` və `r#gen`-dən ibarətdir; `encode` / `decode` 64 bitlik söz ilə açar arasında çevirir. Generasiya `GEN_MAX`-dan (2³¹ − 1) çox deyil; həddə çatmış slot istifadədən çıxarıldıqdan sonra bir daha verilmir. `ReadySlot` `new`, `r#gen`, `rd_hint` və `ready_mask` təqdim edir.
