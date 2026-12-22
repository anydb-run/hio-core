[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio käitusaegne madala mälukasutusega põhikiht, mis pakub ühetuumalisele sündmustsüklile kolme struktuuri: intrusiivne ooteahel, lehekülgedena hallatavad pooleliolevad pesad ja kirjeldajate valmidusoleku vahemälutabel.

Lõpetamispõhine süsteemikõne hoiab kuni naasmiseni puhvrit ja platvormistruktuuri, kuid ülesanne võidakse enne tühistada; plaanur peab äratajad FIFO-järjekorras tühjendama ja jätma kasutajapoolsele küljele servasündmused, mida tuum teatab ainult üks kord. Kõik kolm struktuuri kuuluvad ainult ühele tuumale ega ole lõimede vahel jagatud.

## Põhiomadused

- Intrusiivne ooteahel: `LinkNode` võtab 16 baiti ja paikneb eesmise/tagumise osuti ning fikseeritud nihke abil; ahel ei hoia elemente; `DrainGuard` realiseerib sentineliga reentrantselt turvalise FIFO-tühjenduse, tagasikutsed saavad sentineli järel jätkata järjekorda lisamist.
- Pooleliolev pesa: `InFlightSlot` on täpselt 64 baiti, `SlotCtx` asub nihkel 0 ning platvormi ülekattestruktuur saab pesa aadressi otse tuumale anda.
- Orvkandmik: tühistamisel hoitakse sisemiselt kandmikke, mille suurus ei ületa 24 baiti ja joondus ei ületa 8 baiti; ülejäänud kandmikud boxitakse; mõlemad vabastatakse alles lõpetamise saabumisel ja hävitamine toimub endiselt omaniktuumal.
- Lehekülgelaud: iga 4 KB lehekülg mahutab 64 pesa; kahetasemeline `u64` bitikaart leiab vaba lehekülje ja vaba pesa, kasutades kummagi jaoks ühte `trailing_zeros` kutset.
- Adaptiivne vabastamine: `PagedSlab::reclaim_idle` hindab aktiivsete pesade arvu täisarvulise EWMA-ga ja vabastab ainult leheküljed, mille mask on täielikult täis.
- ABA-kaitse: vabastatud lehekülgede suurim generatsioon tõstab monotoonset `gen_floor`-i; uued leheküljed algavad kõrgemalt generatsioonilt ja hilinenud lõpetamine ei taba taaskasutatud pesa.
- Valmiduse vahemälu: `ReadySlot` ei ületa 48 baiti ja hoiab `ReadyMask`-i, loetavate baitide arvu ning nii lugemis- kui kirjutamispoolseid äratajaid; segmendi vabastamine nõuab samuti, et kõik pesad oleksid tühjad.
- Elulisuse otsustamine ühe võrdlusega: pesa paigutab generatsiooni muutumatult 64-bitise sõna madalamasse 32 bitti ja jätab kõrgeima biti vaba märgiks; `GEN_MAX`-i ületavad võtmed lükatakse eelnevalt tagasi ja üks võrdlus otsustab, kas pesa on elus; vaba pesa, kasutusest kõrvaldatud pesa ja tühi kataloogikirje ei sobi ühegi võtmega, nii et hilinenud sündmused ja võltsitud võtmed ei pääse sisse.
- Hiljutise pesa vahemälu: viimati üle antud või vabastatud pesa jääb koos aadressi ja võtmega tabelisse; selle registreerimine ja registrist kustutamine ei loe kataloogi ega puuduta bitikaarti; ühenduse sulgemisel tabatakse täpselt see vahemälurida, mis soojendati ühenduse vastuvõtmisel.
- Väliseid sõltuvusi pole: kasutatakse ainult standardteeki ja `hio_trait`-i paigutuse kontrolle; ei lisata lukke, aatomtüüpe ega tuumadevahelisi jagatud tüüpe.
- Kompileerimisaegne paigutus: võtmestruktuuride baidisuurus ja joondus fikseeritakse makrodega `assert_size!` ja `assert_align!`.

## Failide paigutus

- `src/lib.rs`: moodulite eksport; avalikud tüübid imporditakse crate'i juurest.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ja `DrainGuard`.
- `src/slot.rs`: 64-baidine `InFlightSlot`, generatsioonivõti ja orvkandmiku kontekst.
- `src/paged.rs`: 4 KB lehekülg, kahetasemeline bitikaart ja lehekülgetasandi vabastamine.
- `src/ready.rs`: kuni 48-baidine valmiduspesa, segmendikataloog ja valmiduse vahemälu.
- `examples/slab_basic.rs`: täielik töötav näidis.

## Kasutamine ja liides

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

Täielik näidis asub failis [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Liides

### Intrusiivne ahel

`LinkTarget` märgib sisseehitatud `LinkNode`'i baidinihet `NODE_OFFSET`; kui väärtus on ahelasse lisatud, peab see jääma fikseeritud aadressile; demo saavutab selle `Box`-i ja pin'imisega.

`IntrusiveList<T>` ei oma elemente, vaid kirjutab ümber ainult sõlme osutid.

- `new` / `is_empty`: tühja ahela loomine ja tühjuse kontroll.
- `push_back` / `push_front`: lisamine ahela lõppu või algusesse; kutsuja tagab, et sihtmärk on fikseeritud ega ole juba teise ahelasse lingitud.
- `peek_front` / `peek_back`: esimese ja viimase sihtmärgi lugemine ahelast eemaldamata.
- `pop_front` / `pop_back`: ahelast eemaldamine ja sihtmärgi tagastamine.
- `remove`: määratud sihtmärgi eemaldamine konstantse aja jooksul; kui see pole ahelas, tagastatakse `false`.
- `detach_all`: kogu ahela eemaldamine konstantse aja jooksul; algne ahel tühjendatakse.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel ahela lõpus märgib selle tühjendusvooru piiri; välja võetakse ainult sentinelile eelnevad elemendid.

`DrainGuard::new` riputab ahela lõppu sentineli ja `pop_next` tagastab järjestikku sentinelile eelnevad elemendid; valvuri hävitamisel eemaldatakse sentinel. Tühjendamise ajal tohivad tagasikutsed teha ainult `push_back` või `remove`; uued elemendid paigutatakse sentinelist tagapoole ega pikenda seda vooru.

### Pooleliolevad pesad

`SlotState` väärtused on `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ja `OrphanNotif`.

`InFlightSlot` on fikseeritud 64 baiti; olek ja orvumärge on pakitud samasse baiti.

- `new`: loob määratud generatsiooniga vaba pesa.
- `arm`: pesa läheb vabast olekust olekusse `Submitted` ning salvestab toimingutüübi ja abimärgised.
- `register_waker` / `complete` / `complete_notif`: ärataja registreerimine, lõpetamise rakendamine; kaheetapiline toiming läheb esmalt olekusse `PendingNotif` ja äratab alles pärast teise etapi lõpetamist.
- `take_result`: pärast lõpetamist võtab välja tulemuskoodi ja lõpetamismärgi.
- `abandon`: kui ülesanne hüljatakse, antakse kandmik üle; kandmikud, mille suurus ei ületa 24 baiti ja joondus ei ületa 8 baiti, hoitakse sisemiselt, ülejäänud boxitakse; need hävitatakse alles lõpetamise saabumisel; `true` tagastamine tähendab, et pesa võib kohe vabastada.
- `abandon_keep_ctx`: kui tuum hoiab endiselt konteksti ülekattestruktuuri, muudetakse ainult olekut, kandmikku ei kirjutata.
- `reset_free`: tühjendab pesa ja suurendab generatsiooni; kui generatsioon saab otsa, teatatakse, et pesa ei saa uuesti kasutada.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: oleku, märgiste ja generatsiooni lugemine.
- `ctx_raw_ptr` / `raw_ctx_ptr`: konteksti tooraadressi hankimine; `gen_raw` / `is_free_raw` loevad generatsiooni ja vaba olekut ilma viidet moodustamata.

`SlotCtx` on 32-baidine unioon; selle nihe 0 kattub pesa aadressiga.

- `empty` / `is_inline`: tühja konteksti loomine; määramine, kas kandmikku saab paigutada sisemiselt.
- `raw_ptr`: platvormile antav toores 32-baidine vaade.
- `store_orphan` / `drop_orphan`: orvkandmiku kirjutamine ja hävitaja paigaldamine või selle vabastamine omaniktuumal.

`SlotKey` koosneb väljadest `idx` ja `r#gen`; `encode` / `decode` teisendavad 64-bitise sõna ja võtme vahel. `CompleteAction` väärtused on `None`, `Wake` ja `ReleaseSlot`.

### Lehekülgelaud

`PagedSlab` haldab 64 pooleliolevat pesa 4 KB lehekülgedega; `SLOT_PER_PAGE` on pesade arv leheküljel; `Page` on lehekülje paigutuse tüüp, mille kompileerimisaegne assert kinnitab 4096-baidist suurust ja 4096-baidist joondust.

- `new` / `with_min_keep_page`: tabeli loomine ja vähemalt alles hoitavate lehekülgede arvu määramine.
- `alloc` / `free`: laaditud pesa eraldamine ja võtme tagastamine või võtme järgi vabastamine; generatsiooni ammendanud pesa läheb kasutusest välja ega naase enam vabade pesade bitikaardile.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: võtme järgi toore osuti, jagatud vaate või ainuõigusliku vaate hankimine; aegunud võtme korral tagastatakse `None`.
- `reclaim_idle`: võtab vastu monotoonse nanosekundilise kella ning vabastab EWMA sihtmärgi järgi täiesti tühjad leheküljed ja tagastab lehekülgede arvu.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktiivsete pesade arv, aktiivsete lehekülgede arv, hõivatud baidid ja uute lehekülgede generatsiooni lähtetase.

### Valmidustabel

`ReadyTable` hoiab kirjeldajate olekut 64 pesaga segmentides; `READY_PER_SEG` on pesade arv segmendi kohta.

- `new` / `with_min_keep_seg`: tabeli loomine ja vähemalt alles hoitavate segmentide arvu määramine.
- `register` / `unregister`: kirjeldaja registreerimine ja `ReadyKey` tagastamine või võtme järgi registrist kustutamine ja generatsiooni suurendamine; hiljuti vabastatud pesa antakse esmajärjekorras, ülejäänud võetakse madalaimast vabast pesast.
- `mark_ready`: ühendab valmidusbitid ja loetavate baitide vihje ning tagastab lugemis- ja kirjutamispoolsed ärgatatud äratajad.
- `take_rd_hint` / `peek_rd_hint`: loetavate baitide vihje äravõtmine või lugemine; aegunud võtme korral tagastatakse `None`.
- `poll_read` / `poll_write`: kui on juba valmis, tagastatakse vahemällu salvestatud mask, muidu registreeritakse praegune ärataja ja tagastatakse `Pending`; aegunud võtme korral tagastatakse `Ready(None)`.
- `clear_ready`: määratud valmidusbiti eemaldamine; loetavuse biti tühjendamisel visatakse kõrvale ka baitide vihje.
- `reclaim_idle`: vabastab täiesti tühjad segmendid ja tagastab segmentide arvu; kasutusest kõrvaldatud pesi sisaldavad segmendid jäetakse alles.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: toore osuti ja aktiivsuse statistika.

`ReadyMask` on suletud 4-bitine hulk (salvestatakse `u8`-na); `EMPTY`, `READ`, `WRITE`, `EOF` ja `ERR` on fikseeritud bitid; `from_raw` jätab tundmatud bitid kõrvale; `raw`, `is_empty`, `has`, `has_any`, `union` ja `without` pakuvad bitioperatsioone; lisaks on realiseeritud `BitOr`, `BitOrAssign` ja `BitAnd`.

`ReadyKey` koosneb väljadest `idx` ja `r#gen`; `encode` / `decode` teisendavad 64-bitise sõna ja võtme vahel. Generatsioon ei ületa `GEN_MAX` (2³¹ − 1); ülempiirini jõudnud pesa läheb kasutusest välja ega anta enam välja. `ReadySlot` pakub `new`, `r#gen`, `rd_hint` ja `ready_mask`.
