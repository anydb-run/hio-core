[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio saskares zemas atmiņas pamatnodoļa, kas vienkodola notikumu ciklam nodrošina trīs strukturālus blokus: intruzīvo gaidīšanas sarakstu, lappušu pārvaldības darba gaitas slots un tabulu, kas kešoskēma deskriptoru gatavības stāvokli.

Pabeigšanas sistēmas izsaukumi līdz atgriešanai turpina turēt buferi un platformas struktūras, taču uzdevums var tikt atcelts; plānotājam jāiztukšo modinātāji FIFO secībā un jāatstāj lietotājpusē kodola reizi ziņotos malu notikumus. Visi trīs bloki pieder tikai vienam kodolam un netiek koplietoti starp stiepeliem.

## Galvenās īpašības

- Intruzīvais gaidīšanas saraksts: `LinkNode` ieņem 16 baitus, to lokalizē priekšējās un aizmugurējās rādītāji un fiksēta nobīde; saraksts neiztur elementus, `DrainGuard` ar sentineli nodrošina atkārtotas ienākšanas drošu FIFO iztukšošanu, atgriezta funkcija var turpināt ierindoties aiz sentinela.
- Darba gaitas slots: `InFlightSlot` ir precīzi 64 baiti, `SlotCtx` atrodas nobīdē 0; platformas pārklājuma struktūra var tieši nodot slots adresi kodolam.
- Vainīgo slodze: atceļot, slodzes, kuru izmērs nepārsniedz 24 baitus un līmenošana nepārsniedz 8 baitus, tiek uzglabātas vietai, pārējās tiek iepakotas; abas tiek atlaistas tikai tad, kad iestājas pabeigšana, destruktors paliek piešanas kodolā.
- Lappušu slēdne: katra lappuse ir 4 KB un satur 64 slots, divu līmeņu `u64` bitu kartes katra ar vienu `trailing_zeros` izsaukumu atrod tukšu lappusi un tukšo slots.
- Adaptīvā atgūšana: `PagedSlab::reclaim_idle` ar veselo skaitļu EWMA novērtē aktīvo slotu skaitu un atlaiž tikai pilnībā maskētās lappuses.
- ABA novēršana: atgūto lapu lielākā paaudzes numura pacēl monotono `gen_floor`, jaunas lapas sākas no augstāka paaudzes numura, novēlotas pabeigšanas netiks izmantota atkārtoti izmantotā slots.
- Gatavības kešatmiņa: `ReadySlot` nepārsniedz 48 baitus, saglabā `ReadyMask`, lasāmo bajtu skaitu un modinātājus gan lasīšanas, gan rakstīšanas pusē; segmenta atgūšanai tāpat jābūt visiem slotiem tukšiem.
- Vienas salīdzināšanas dzīvotspējas noteikšana: slots ievieto paaudzes numuru nemainītu 64-bitu vārda apakšējos 32 bitos, augšējo bitu rezervē tukšuma marķierim; atslēgas, kas pārsniedz `GEN_MAX`, tiek iepriekš noraidītas, viena salīdzināšana nosaka, vai slots ir dzīvs, tukšie, atceltie slots un tukšie direktorijas ieraksti nekādai atslēgai neatbilst, novēloti notikumi un viltotās atslēgas neiekļūst.
- Pēdējā slots kešatmiņa: pēdēji nodotais vai atlaistais slots kopā ar adresi un atslēgu paliek tabulā, tā reģistrēšana un atreģistrēšana neizlasa katalogu un neskar bitu karti; savienojuma aizvērtā brīdī trāpās tieši savienojuma pieņemšanas laikā uzsildītā kešatmiņas rinda.
- Ārējās atkarības nav: tiek izmantota tikai standarta biblioteka un `hio_trait` izkārtojuma apgalvojumi, netiek ieviestas slēdzenes, atomi vai starpkodolu koplietošanas tipi.
- Kompilācijas laika izkārtojums: galvenās struktūras bajtu izmēru un līmeņošanu fiksē `assert_size!` un `assert_align!`.

## Datņu izkārtojums

- `src/lib.rs`: moduļu eksports, visi publiskie tipi tiek importēti no krates saknes.
- `src/list.rs`: `LinkNode`, `IntrusiveList` un `DrainGuard`.
- `src/slot.rs`: 64-baitu `InFlightSlot`, paaudzes atslēgas un bezsaimes slodzes konteksts.
- `src/paged.rs`: 4 KB lapas, divu līmeņu bitu kartes un lappušu līmeņa atgūšana.
- `src/ready.rs`: gatavības slots līdz 48 baitiem, segmenta katalogs un gatavības kešatmiņa.
- `examples/slab_basic.rs`: pilnībā izpildāma demonstrācija.

## Lietošana un interfeiss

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

Pilnu demonstrāciju skatīt [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfeiss

### Intruzīvais saraksts

`LinkTarget` norāda iegultā `LinkNode` bajtu nobīdi `NODE_OFFSET`; vērtībai, iekļuvušai sarakstā, ir jānotur fiksēta adrese, demonstrācijā tas panākts ar `Box` un pin.

`IntrusiveList<T>` neiztur elementus, tikai pārraksta mezgla rādītājus.

- `new` / `is_empty`: izveido tukšu sarakstu un pārbauda tukšumu.
- `push_back` / `push_front`: iekļauj saraksta galā vai sākumā; izsauces pusei jāgarantē, ka mērķis ir fiksēts un neietilpst citā sarakstā.
- `peek_front` / `peek_back`: izlasa pirmo vai pēdējo mērķi, neatdalot no saraksta.
- `pop_front` / `pop_back`: atdala un atgriež mērķi.
- `remove`: konstantā laikā noņem norādīto mērķi, ja tas nav iekļauts sarakstā, atgriež `false`.
- `detach_all`: konstantā laikā paņem visu sarakstu, sākotnējais saraksts kļūst tukšs.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinels saraksta galā norāda šīs iztukšošanas robežu, atdala tikai elementus pirms sentinela.

`DrainGuard::new` pievieno sentinelu saraksta galā, `pop_next` secīgi atgriež elementus pirms sentinela; sargs destruējot, sentinels tiek noņemts. Iz tukšošanas laikā atgrieztās funkcijas var tikai `push_back` vai `remove`, jauni elementi nonāk aiz sentinela un nepagarina šo kārtu.

### Darba gaitas slots

`SlotState` ir `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` un `OrphanNotif`.

`InFlightSlot` ir fiksēts 64 baiti, stāvoklis un bezsaimes marķieris ir ievietoti vienā baitā.

- `new`: izveido brīvu slots ar norādīto paaudzes numuru.
- `arm`: slots pāriet no brīvā stāvokļa uz `Submitted`, fiksējot darbības tipu un palīgmarkieri.
- `register_waker` / `complete` / `complete_notif`: reģistrē modinātāju un piemēro pabeigšanu; divu posmu darbība vispirms iet `PendingNotif`, otrā posma pabeigšana izsauc modināšanu.
- `take_result`: pēc pabeigšanas izņem rezultātu kodu un pabeigšanas karogu.
- `abandon`: uzdevuma izmetšanas gadījumā pārsūta slodzi; bezsaimes slodzes, kuru izmērs nepārsniedz 24 baitus un līmeņošana nepārsniedz 8 baitus, tiek uzglabātas vietai, pārējās tiek iepakotas; abas tiek destruētas tikai, kad iestājas pabeigšana, atgriež `true`, kas norāda, ka slots var tikt uzreiz atlaists.
- `abandon_keep_ctx`: ja kodols joprojām tur konteksta pārklājuma struktūru, tiek mainīts tikai stāvoklis, slodze netiek rakstīta.
- `reset_free`: notīra slots un pacel paaudzes numuru; paaudzes numura izsīkšanas gadījumā ziņo, ka slots nav atkārtoti izmantojams.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lasa stāvokli, marķierus un paaudzes numuru.
- `ctx_raw_ptr` / `raw_ctx_ptr`: iegūst konteksta izejas adresi; `gen_raw` / `is_free_raw` izlasa paaudzes numuru un brīvības stāvokli, neveidojot atsauci.

`SlotCtx` ir 32-baitu vienskops, tā nobīde 0 sakrīt ar slots adresi.

- `empty` / `is_inline`: izveido tukšu kontekstu, nosaka, vai slodzi var uzglabāt vietai.
- `raw_ptr`: izejas 32-baitu skats, kas nodots platformai.
- `store_orphan` / `drop_orphan`: ieraksta bezsaimes slodzi un uzstata destrukturu, vai atlaiž īpašnieka kodolā.

`SlotKey` sastāv no `idx` un `r#gen`, `encode` / `decode` pārveido starp 64-bitu vārdiem un atslēgu. `CompleteAction` ir `None`, `Wake` un `ReleaseSlot`.

### Lappušu slēdne

`PagedSlab` 4 KB lapās pārvalda 64 darba gaitas slots, `SLOT_PER_PAGE` ir slotu skaits katrā lapā, `Page` ir lapas izkārtojuma tips, kompilācijas laikā apgalvots kā 4096 baiti ar 4096 līmeņošanu.

- `new` / `with_min_keep_page`: izveido tabulu un nosaka minimālo saglabāto lapu skaitu.
- `alloc` / `free`: piešķir ielādētu slots un atgriež atslēgu, vai atbrīvo pēc atslēgas; sloti ar izsīkušiem paaudzes numuriem tiek atcelti un vairāk neienāk brīvo bitu kartē.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: pēc atslēgas iegūst izejas rādītāju, kopīgo skatu vai izslēgujošo skatu; novecojušas atslēgas atgriež `None`.
- `reclaim_idle`: pieņem monotono nanosekunžu pulksteni, atbrīvo pilnīgi tukšās lapas saskaņā ar EWMA mērķi un atgriež lapu skaitu.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktīvo slotu skaits, aktīvo lapu skaits, aizņemtie baiti un jauno lapu paaudzes numura sākumpunkts.

### Gatavības tabula

`ReadyTable` deskriptoru stāvokli saglabā 64 slotu segmentos, `READY_PER_SEG` ir slotu skaits katrā segmentā.

- `new` / `with_min_keep_seg`: izveido tabulu un nosaka minimālo saglabāto segmentu skaitu.
- `register` / `unregister`: reģistrē deskriptoru un atgriež `ReadyKey`, vai atreģistrē pēc atslēgas un pacel paaudzes numuru; pēdēji atlaistais slots tiek prioritāri nodots, pārējie ņem zemāko brīvo slots.
- `mark_ready`: apvieno gatavības bitus ar lasāmo bajtu norādi un atgriež modinātājus, kas modināti gan lasīšanas, gan rakstīšanas pusē.
- `take_rd_hint` / `peek_rd_hint`: paņem vai izlasa lasāmo bajtu norādi, novecojušas atslēgas atgriež `None`.
- `poll_read` / `poll_write`: ja jau gatavs, atgriež kešatmiņas masku, citādi reģistrē pašreizējo modinātāju un atgriež `Pending`; novecojušas atslēgas atgriež `Ready(None)`.
- `clear_ready`: noņem norādītos gatavības bitus; izdzēšot lasāmos bitus, vienlaicīgi tiek atmetota bajtu norāde.
- `reclaim_idle`: atbrīvo pilnīgi tukšos segmentus un atgriež segmentu skaitu; segmenti ar atceltiem slotiem saglabājas.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: izejas rādītājs un aktīvo statistika.

`ReadyMask` ir slēgta 4-bitu kopa (uzglabāta kā `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` un `ERR` ir fiksēti biti; `from_raw` izmet nezināmos bitus, `raw`, `is_empty`, `has`, `has_any`, `union` un `without` nodrošina bitu darbības, turklāt realizēti `BitOr`, `BitOrAssign` un `BitAnd`.

`ReadyKey` sastāv no `idx` un `r#gen`, `encode` / `decode` pārveido starp 64-bitu vārdiem un atslēgu. Paaudzes numurs nepārsniedz `GEN_MAX` (2³¹ − 1), sasniedzot griestus, slots tiek atcelts un vairs netiek dots. `ReadySlot` nodrošina `new`, `r#gen`, `rd_hint` un `ready_mask`.
