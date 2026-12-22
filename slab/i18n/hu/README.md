[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

A hio futtató alacsony memóriaigényű alaprétege, amely a mag-egyetemes eseményciklusnak három szerkezetet kínál: behatoló váróláncot, lapozott folyamatban lévő slotokat és a leírók kész állapotát tároló táblát.

A befejező rendszerhívások visszatérésükig fogják a puffereket és a platform-szerkezeteket, miközben a feladat még előbb megszakadhat; az ütemezőnek sorrendben (FIFO) kell kiürítenie az ébresztőket, és a kernel által csak egyszer jelentett szél-eseményeket a felhasználói oldalon kell megőriznie. Mindegyik szerkezet egyetlen maghoz tartozik, szálközi megosztás nincs.

## Főbb jellemzők

- Behatoló várólánc: a `LinkNode` 16 bájt, előző- és következőmutatóval valamint rögzített eltolással azonosítható; a lánc nem birtokol elemeket, a `DrainGuard` sentinel-lel valósítja meg a beágyazásbiztos FIFO-kiürítést, a visszahívások a sentinel mögött is rendezhetnek.
- Folyamatban lévő slot: az `InFlightSlot` pontosan 64 bájt, a `SlotCtx` a 0. eltoláson helyezkedik el, a platform-fedett szerkezetek a slot címét közvetlenül a kernelnek adhatják át.
- Szülotlen teher: megszakítás esetén a 24 bájtnál nem nagyobb méretű és 8 bájtnál nem nagyobb egyeztességgel rendelkező terhek inline tárolódnak, a többit dobozba helyezik; mindkettőt csak a befejezés érkezésekor szabadítják fel, a destruktort a tulajdonos magon hagyják.
- Lapozott tábla: oldalanként 4 KB, 64 slotot tartalmaz; a kétszintű `u64` bitmaszk mindkét szinten egyetlen `trailing_zeros` hívással találja meg az üres oldalt és az üres slotot.
- Adaptív szabadítás: a `PagedSlab::reclaim_idle` egész számas EWMA-val becsli az aktív slotok számát, és csak a maszkja teljesen bekapcsolt oldalakat adja fel.
- ABA-megelőzés: a szabadítás legnagyobb generációs kódja monoton módon emeli a `gen_floor`-t, az új oldalak magasabb kóddal indulnak, a késve érkező befejezések nem érik el az újrahasznált slotokat.
- Készenléti gyorsítótár: a `ReadySlot` 48 bájtnál nem nagyobb, tárolja a `ReadyMask`-t, az olvasható bájt számát és az olvasó- valamint íróoldali ébresztőket; a szegmens-szabadítás szintén üres slotokat követel.
- Egyetlen összehasonlításos életbenléti ellenőrzés: a slot a generációs kódot változatlanul a 64 bites szó alsó 32 bitjébe helyezi, a legfelső bitet szabad-jelzőként tartja fenn; a `GEN_MAX`-ot meghaladó kulcsokat előre elutasítják, egyetlen összehasonlítás eldönti, életben van-e; a szabad slotok, a visszavonott slotok és az üres könyvtárbejegyzések egyetlen kulccsal sem egyeznek, a késve érkező események és a hamisított kulcsok sem jutnak be.
- Legutóbbi slot gyorsítótára: a legutóbb kiadott vagy felszabadított slot címe és kulcsa a táblában marad; regisztrációja és bejegyzés törlése nem olvas a könyvtárból és nem érinti a bitmaszkot; a kapcsolat bezárásakor pont azt a gyorsítótárcsort éri el, amelyet a fogadás során előmelegítettek.
- Külső függőség nélkül: csak a standardkönyvtárat és a `hio_trait` elrendezési assertjeit használ, zár-, atomi- vagy magközi megosztott típusokat nem vezet be.
- Fordítási idejű elrendezés: a kulcsszerkezetek bájtméretét és egyeztességet az `assert_size!` és `assert_align!` rögzíti.

## Fájl-elrendezés

- `src/lib.rs`: modul-exportok, a nyilvános típusokat mind a crate gyökérjéből importálják.
- `src/list.rs`: `LinkNode`, `IntrusiveList` és `DrainGuard`.
- `src/slot.rs`: 64 bájtos `InFlightSlot`, generációs kulcs és szülotlen teher-kontextus.
- `src/paged.rs`: 4 KB-os oldalak, kétszintű bitmaszkok és oldalszintű szabadítás.
- `src/ready.rs`: 48 bájton belüli készenléti slotok, szegmenskönyvtár és készenléti gyorsítótár.
- `examples/slab_basic.rs`: teljes, futtatható demó.

## Használat és interfész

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

A teljes demót lásd: [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfész

### Behatoló lánc

A `LinkTarget` megadja a beágyazott `LinkNode` bájtelvágású `NODE_OFFSET`-t; egy érték, miután a láncba kerül, rögzített címet tart fenn, a demó `Box` és pin segítségével éri el ezt.

Az `IntrusiveList<T>` nem birtokol elemeket, csak a csomópontmutatókat írja át.

- `new` / `is_empty`: üres lánc létrehozása és üresség-ellenőrzés.
- `push_back` / `push_front`: a lánc végére vagy elejére illesztés, a hívó biztosítja, hogy a cél rögzített és nem szerezik más láncban.
- `peek_front` / `peek_back`: az első- vagy végcél elolvasása a láncból való eltávolítás nélkül.
- `pop_front` / `pop_back`: kivételezés a láncból és a cél visszaadása.
- `remove`: állandó idejű eltávolítás a megadott célról, ha nem szerezik a láncban, `false`-t ad vissza.
- `detach_all`: állandó idejű egész lánc átvétele, az eredeti lánc üresedik.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: a sentinel a lánc végén jelöli a kiürítés határát, csak a sentinel előtti elemeket veszi ki.

A `DrainGuard::new` a lánc végére szúrja a sentintelt, a `pop_next` sorrendben adja vissza a sentinel előtti elemeket; a őr törlésekor a sentinel eltávolításra kerül. A kiürítés során a visszahívások csak `push_back`-ot vagy `remove`-t hívhatnak; az új elemek a sentinel mögé kerülnek, és nem terjesztik ki a jelenlegi kört.

### Folyamatban lévő slot

A `SlotState` értékei: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` és `OrphanNotif`.

Az `InFlightSlot` rögzített 64 bájt, az állapot és a szülotlen jelzés ugyanabba a bájtra kerül.

- `new`: megadott generációval ellátott szabad slot létrehozása.
- `arm`: a slot a szabadból `Submitted` állapotba lép, rögzíti a művelettípust és a segédjelölőt.
- `register_waker` / `complete` / `complete_notif`: ébresztő regisztrálása, befejezés alkalmazása; a kétfázisú műveletek először `PendingNotif` állapotba lépnek, a második fázis befejezése ébreszti.
- `take_result`: a befejezés után az eredménykód és a befejezési jelzés kiolvasása.
- `abandon`: amikor a feladatot eldobják, a terhet áthelyezik; a 24 bájtnál nem nagyobb méretű és 8 bájtnál nem nagyobb egyeztességgel rendelkező terhek inline tárolódnak, a többi dobozba kerül, csak a befejezés érkezésekor szabadítják fel; `true`-t ad vissza, ha a slot azonnal felszabadítható.
- `abandon_keep_ctx`: ha a kernel még tartja a kontextus-fedett szerkezetet, csak az állapot módosul, a teher nem íródik.
- `reset_free`: slot törlése és generáció növelése; ha a generációk kimerültek, nem újrahasznosíthatóként jelenti.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: állapot, jelzések és generáció elolvasása.
- `ctx_raw_ptr` / `raw_ctx_ptr`: a kontextus nyers címének megkapása; a `gen_raw` / `is_free_raw` generációt és szabadállapotot olvas, referenciát nem hoz létre.

A `SlotCtx` 32 bájtos unió, a 0. eltolás egyezik a slot címével.

- `empty` / `is_inline`: üres kontextus létrehozása, eldöntés, hogy a teher inline tárolható-e.
- `raw_ptr`: a platformnak átadott nyers 32 bájtos nézet.
- `store_orphan` / `drop_orphan`: szülotlen teher beírása és destruktor telepítése, vagy felszabadítás a tulajdonos magon.

A `SlotKey` az `idx` és a `r#gen` együttese, az `encode` / `decode` 64 bites szó és kulcs között konvertál. A `CompleteAction` értékei: `None`, `Wake` és `ReleaseSlot`.

### Lapozott tábla

A `PagedSlab` 4 KB-os oldalakon kezeli a 64 folyamatban lévő slotot, a `SLOT_PER_PAGE` oldalankénti slotok száma, a `Page` oldalelrendezési típus, fordítási idejű assert 4096 bájt és 4096-os egyeztességgel.

- `new` / `with_min_keep_page`: tábla létrehozása és minimális megtartandó oldalszám megadása.
- `alloc` / `free`: betöltött slot kiállítása és kulcs visszaadása, vagy kulcs szerinti felszabadítás; a generációk kimerült slotok visszavonásra kerülnek, és nem kerülnek vissza a szabad bitmaszkba.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: nyers mutató, megosztott nézet vagy kizáró nézet kulcs szerinti megkapása; lejárt kulcsok `None`-t adnak vissza.
- `reclaim_idle`: monoton nanoszekundumos órát fogad el, EWMA-cél szerinti teljesen üres oldalak felszabadítása, oldalszám visszaadása.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktív slotok száma, aktív oldalak száma, foglalt bájtok és az új oldalak generációs kiindulási pontja.

### Készenléti tábla

A `ReadyTable` 64 slotos szegmensekben tárolja a leírók állapotát, a `READY_PER_SEG` szegmensenkénti slotok száma.

- `new` / `with_min_keep_seg`: tábla létrehozása és minimális megtartandó szegmensszám megadása.
- `register` / `unregister`: leíró regisztrálása és `ReadyKey` visszaadása, vagy kulcs szerinti bejegyzés törlése és generáció növelése; a legutóbb felszabadított slot prioritást élvez, a többi a legalacsonyabb szabad slotot kapja.
- `mark_ready`: kész bitek és olvasható bájt utalás összefüggése, visszaadja az olvasó- és íróoldalon ébredt ébresztőket.
- `take_rd_hint` / `peek_rd_hint`: olvasható bájt utalás átvétele vagy elolvasása, lejárt kulcsok `None`-t adnak vissza.
- `poll_read` / `poll_write`: ha kész, a gyorsítótárban lévő maszkot adja vissza, egyébként a jelenlegi ébresztőt regisztrálja és `Pending`-et ad vissza; lejárt kulcsok `Ready(None)`-t adnak vissza.
- `clear_ready`: megadott kész bit eltávolítása; az olvasó bit törlése egyben a bájt utalást is elveti.
- `reclaim_idle`: teljesen üres szegensek felszabadítása és szegmensszám visszaadása, a visszavonott slotokat tartalmazó szegensek megtartásra kerülnek.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: nyers mutató és aktív statisztikák.

A `ReadyMask` zárt 4 bittes halmaz (`u8`-ként tárolva), az `EMPTY`, `READ`, `WRITE`, `EOF` és `ERR` rögzített bitek; a `from_raw` az ismeretlen biteket elveti, a `raw`, `is_empty`, `has`, `has_any`, `union` és `without` bitműveleteket biztosít, emellett `BitOr`, `BitOrAssign` és `BitAnd` implementáció is megvan.

A `ReadyKey` az `idx` és a `r#gen` együttese, az `encode` / `decode` 64 bites szó és kulcs között konvertál. A generáció nem haladja meg a `GEN_MAX`-t (2³¹ − 1); a csúchoz ért slotok visszavonása után már nem adják ki őket. A `ReadySlot` `new`, `r#gen`, `rd_hint` és `ready_mask` szolgáltatást biztosít.
