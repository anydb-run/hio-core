[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtimearen memoria baxuko oinarrizko geruza, nukleo bakarreko gertaera-begiztari hiru egitura ematen dizkiona: itxaron-kate intrusiboa, orrialdeka kudeatutako hegan dauden erretenak, eta deskribatzaileen prestasun-egoera cacheatzen duen taula.

Osatze-motako sistema-deiek bufferra eta plataforma-egitura eusten dituzte itzuli arte, baina zeregina lehenago bertan behera gera daiteke; planifikatzaileak, gainera, esnatzaileak FIFO ordenan hustu behar ditu, eta kernelak behin bakarrik jakinarazten dituen ertzeko gertaerak erabiltzailearen aldetik utzi. Hiru egiturak nukleo bakarrekoak dira soilik, eta ez dira harien artean partekatzen.

## Ezaugarri nagusiak

- Itxaron-kate intrusiboa: `LinkNode`-ek 16 byte hartzen ditu, aurrera/atzera erakusleek eta desplazamendu finko batek kokatuta; zerrendak ez ditu elementuak jabetzen, `DrainGuard`-ek zentinel bat erabiltzen du berriz sartzeko segurua den FIFO hustuketa egiteko, eta callback-ek zentinelaren ondoren jarrai dezakete ilaran jartzen.
- Hegan dauden erretenak: `InFlightSlot`-ek zehazki 64 byte ditu, `SlotCtx` 0 desplazamenduan dago, eta plataformaren gainjartze-egiturak erretenaren helbidea zuzenean kernelari eman diezaioke.
- Umezurtz karga: ezeztatzean, 24 bytekoa edo txikiagoa eta 8 byteko lerrokatzea edo gutxiagokoa den karga inline gordetzen da; gainerako kargak kutxan. Biak osatzea iristean askatzen dira, eta suntsitzailea jabe-nukleoan geratzen da.
- Orrialde-ohola: orrialde bakoitzak 4KB ditu eta 64 erreten hartzen ditu; bi mailatako `u64` bitmapak `trailing_zeros` dei bana erabiliz aurkitzen dituzte orrialde libreak eta erreten libreak.
- Berreskuratze moldakorra: `PagedSlab::reclaim_idle`-k EWMA oso batekin estimatzen du erreten aktiboen kopurua, eta maskara guztiz beteta duten orrialdeak baino ez ditu askatzen.
- ABAren kontra: berreskuratutako orrialdearen gehieneko belaunaldiak `gen_floor` monotonikoa igotzen du, orrialde berriek belaunaldi handiagoetatik hasten dira, eta berandu iritsitako osatzeak ez du berrerabilitako erretenik jotzen.
- Prestasun-cachea: `ReadySlot`-ek 48 byte baino gehiago ez ditu, `ReadyMask`, irakurgarri diren byte-kopurua eta irakurketa nahiz idazketa aldeetako esnatzaileak gordetzen ditu; segmentuen berreskuratzeak ere erretenak guztiz hutsik egotea eskatzen du.
- Konparazio bakarreko bizitasun-egiaztapena: erretenak belaunaldia 64 biteko hitzaren beheko 32 bitetan sartzen du aldaketarik gabe, eta goiko bita libre-markatzat gordetzen du; `GEN_MAX` gainditzen duten giltzak aldez aurretik baztertzen dira, eta konparazio batekin erabak daiteke bizirik dagoen; erreten libreak, erretiratutako erretenak eta direktorio-sarrera hutsak ez datoz bat inongo giltzarekin, eta berandu iritsitako gertaerak zein faltsututako giltzak ezin dira sartu.
- Azken erretenen cachea: azkenik entregatu edo askatutako erretena helbidearekin eta giltzarekin batera taulan geratzen da; haren erregistroak eta baja-emateak ez dute direktorioa irakurtzen ez eta bitmapa ukitzen; konexioa ixtean, konexioa onartzean berotutako cache-lerroa jotzen da hain zuzen.
- Kanpoko mendekotasunik gabe: liburutegi estandarra eta `hio_trait`-en diseinu-afirmazioak baino ez ditu erabiltzen; ez du sarrailarik, atomikorik ez eta nukleoz haraindiko partekatutako motarik sartzen.
- Konpilazio-garaiko diseinua: funtsezko egiturek `assert_size!` eta `assert_align!` erabiliz finkatzen dituzte byte-tamaina eta lerrokatzea.

## Fitxategi-egitura

- `src/lib.rs`: moduluen esportazioa; mota publikoak cratearen errotik inportatzen dira.
- `src/list.rs`: `LinkNode`, `IntrusiveList` eta `DrainGuard`.
- `src/slot.rs`: 64 byteko `InFlightSlot`, belaunaldi-giltza eta umezurtz kargaren testuingurua.
- `src/paged.rs`: 4KB-ko orrialdeak, bi mailatako bitmapak eta orrialde-mailako berreskuratzea.
- `src/ready.rs`: 48 byte edo gutxiagoko prestasun-erretenak, segmentu-direktorioa eta prestasun-cachea.
- `examples/slab_basic.rs`: exekuta daitekeen demo osoa.

## Erabilera eta interfazea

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

Demo osoa hemen dago: [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfazea

### Zerrenda intrusiboa

`LinkTarget`-ek barnean txertatutako `LinkNode`-ren byte-desplazamendua adierazten du, `NODE_OFFSET`; balio bat katean sartu ondoren helbide finkoa mantendu behar du, eta demoak `Box` gehi pin erabiliz lortzen du.

`IntrusiveList<T>` ez da elementuen jabe; nodoen erakusleak soilik aldatzen ditu.

- `new` / `is_empty`: kate hutsa sortu eta hutsik dagoen egiaztatu.
- `push_back` / `push_front`: buztanean edo buruan katean sartu; deitzaileak bermatzen du helburua finkoa dela eta ez dagoela beste kate batean sartuta.
- `peek_front` / `peek_back`: lehen eta azken helburuak irakurri kateatik atera gabe.
- `pop_front` / `pop_back`: kateatik atera eta helburua itzuli.
- `remove`: denbora konstantean kentzen du adierazitako helburua; katean sartuta ez badago, `false` itzultzen du.
- `detach_all`: denbora konstantean kate osoa hartzen du, eta jatorrizko katea hutsik uzten du.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: zentinelak katearen buztanean markatzen du txanda honetako hustuketaren muga, eta zentinelaren aurreko elementuak baino ez ditu ateratzen.

`DrainGuard::new`-ek zentinel bat zintzilikatzen du katearen buztanean; `pop_next`-ek zentinelaren aurreko elementuak itzultzen ditu hurrenez hurren; guard-a suntsitzean zentinel kenduko du. Hustuketa bitartean callback-ek soilik `push_back` edo `remove` erabil ditzakete; elementu berriak zentinelaren ondoren geratzen dira, eta ez dute txanda hau luzatzen.

### Hegan dauden erretenak

`SlotState` hauek dira: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` eta `OrphanNotif`.

`InFlightSlot`-ek 64 byte finko ditu; egoera eta umezurtz-marka byte berean konprimatzen dira.

- `new`: adierazitako belaunaldiko erreten librea sortzen du.
- `arm`: erretena libre izatetik `Submitted` egoerara pasatzen da, eta eragiketa-mota nahiz laguntza-marka erregistratzen ditu.
- `register_waker` / `complete` / `complete_notif`: esnatzailea erregistratu eta osatzea aplikatzen dute; bi fasetako eragiketak `PendingNotif` egoeran sartzen dira lehenik, eta bigarren fasea osatzean esnatzen dute.
- `take_result`: osatu ondoren, emaitza-kodea eta osatze-marka ateratzen ditu.
- `abandon`: zeregina baztertzean karga ematen du; tamaina 24 byte edo gutxiagokoa eta lerrokatzea 8 byte edo gutxiagokoa duten kargak inline gordetzen dira, gainerakoak kutxan, eta osatzea iritsi arte ez dira suntsitzen; `true` itzuliz gero, erretena berehala aska daitekeela esan nahi du.
- `abandon_keep_ctx`: kernelak testuinguruaren gainjartze-egitura oraindik badarabileenean, egoera soilik aldatzen du, karga idatzi gabe.
- `reset_free`: erretena hustu eta belaunaldia aurreratzen du; belaunaldia agortzen denean, berrerabil ezina dela jakinarazten du.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: egoera, markak eta belaunaldia irakurtzen dituzte.
- `ctx_raw_ptr` / `raw_ctx_ptr`: testuinguruaren helbide gordina lortzen dute; `gen_raw` / `is_free_raw`-ek belaunaldia eta libre-egoera erreferentziarik osatu gabe irakurtzen dituzte.

`SlotCtx` 32 byteko batasuna da, eta 0 desplazamenduan erretenaren helbidearekin bat egiten du.

- `empty` / `is_inline`: testuinguru hutsa sortu, eta karga inline gorde daitekeen erabaki.
- `raw_ptr`: plataformari ematen zaion 32 byteko bista gordina.
- `store_orphan` / `drop_orphan`: umezurtz karga idatzi eta suntsitzailea instalatu, edo jabe-nukleoan askatu.

`SlotKey` `idx`-k eta `r#gen`-ek osatzen dute; `encode` / `decode` 64 biteko hitzaren eta giltzaren artean bihurtzen dute. `CompleteAction` hauek dira: `None`, `Wake` eta `ReleaseSlot`.

### Orrialde-ohola

`PagedSlab`-ek 4KB-ko orrialdeekin kudeatzen ditu 64 hegan dauden erreten; `SLOT_PER_PAGE` orrialde bakoitzeko erreten-kopurua da; `Page` orrialdearen diseinu-mota da, eta konpilazio-garaian egiaztatzen da 4096 byte dituela eta 4096ra lerrokatuta dagoela.

- `new` / `with_min_keep_page`: taula sortu, eta gutxienez mantentzeko orrialde-kopurua ezarri.
- `alloc` / `free`: kargatutako erretena esleitu eta giltza itzuli, edo giltzaren arabera askatu; belaunaldia agortutako erretenak erretiratu egiten dira, eta ez dira berriro libre-bitmapara itzultzen.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: giltzaren arabera lortzen dute erakusle gordina, bista partekatua edo bista esklusiboa; iraungitako giltzek `None` itzultzen dute.
- `reclaim_idle`: nanosegundoko erloju monotonikoa hartzen du, EWMA helburuaren arabera erabat hutsik dauden orrialdeak askatzen ditu, eta orrialde-kopurua itzultzen du.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: erreten aktiboen kopurua, orrialde aktiboen kopurua, okupatutako byteak eta orrialde berrien belaunaldi-hasiera.

### Prestasun-taula

`ReadyTable`-ek 64 erreteneko segmentuetan gordetzen du deskribatzaileen egoera; `READY_PER_SEG` segmentu bakoitzeko erreten-kopurua da.

- `new` / `with_min_keep_seg`: taula sortu, eta gutxienez mantentzeko segmentu-kopurua ezarri.
- `register` / `unregister`: deskribatzailea erregistratu eta `ReadyKey` itzuli, edo giltzaren arabera baja eman eta belaunaldia aurreratu; azkenik askatutako erretenak lehentasunez ematen dira, eta gainerakoetan libre dagoen erreten txikiena hartzen da.
- `mark_ready`: prestasun-bitak eta irakurgarri diren byteen iradokizuna bateratzen ditu, eta irakurketa zein idazketa aldeetan esnatutako esnatzaileak itzultzen ditu.
- `take_rd_hint` / `peek_rd_hint`: irakurgarri diren byteen iradokizuna atera edo irakurtzen dute; iraungitako giltzek `None` itzultzen dute.
- `poll_read` / `poll_write`: prest badago, cache-maskara itzultzen du; bestela, uneko esnatzailea erregistratu eta `Pending` itzultzen du; iraungitako giltzek `Ready(None)` itzultzen dute.
- `clear_ready`: adierazitako prestasun-bita kentzen du; irakurgarritasun-bita garbitzean, byteen iradokizuna ere baztertzen du.
- `reclaim_idle`: erabat hutsik dauden segmentuak askatzen ditu eta segmentu-kopurua itzultzen du; erretiratutako erretenak dituzten segmentuak mantendu egiten dira.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: erakusle gordina eta estatistika aktiboak.

`ReadyMask` 4 biteko multzo itxia da (`u8` gisa gordetzen da); `EMPTY`, `READ`, `WRITE`, `EOF` eta `ERR` bit finkoak dira; `from_raw`-ek bit ezezagunak baztertzen ditu; `raw`, `is_empty`, `has`, `has_any`, `union` eta `without`-ek bit-eragiketak eskaintzen dituzte; gainera `BitOr`, `BitOrAssign` eta `BitAnd` inplementatzen ditu.

`ReadyKey` `idx`-k eta `r#gen`-ek osatzen dute; `encode` / `decode` 64 biteko hitzaren eta giltzaren artean bihurtzen dute. Belaunaldiak ez du `GEN_MAX` gainditzen (2³¹ − 1); muga horretara iritsitako erretenak erretiratu egiten dira, eta ez dira gehiago ematen. `ReadySlot`-ek `new`, `r#gen`, `rd_hint` eta `ready_mask` eskaintzen ditu.
