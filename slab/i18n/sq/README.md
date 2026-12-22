# hio_slab

Shtresa bazë me memorie të ulët e runtime-it hio, e cila për loop-in e ngjarjeve me një bërthamë ofron një zinxhir pritjeje intruziv, slot-e në tranzit të menaxhuara me faqe, çelësa gatishmërie të përbashkët të skajeve të backend-it dhe një tabelë slot-e për abonimin ndaj sinjaleve.

Thirrjet e sistemit të përfunduara i mbajnë tamponin dhe strukturat e platformës deri para kthimit, por detyra mund të anulohet më parë; ndarësi duhet gjithashtu t'i zbrazë zgjuesit sipas rendit të ardhjes së parë dhe t'i lë në anën e përdoruesit ngjarjet e skajit që bërthama i raportoi vetëm një herë. Të gjitha këto struktura i përkasin vetëm një bërthame dhe nuk ndahen ndërmjet fijeve.

## Vlerësimi i performancës

${ ./bench.md }

## Karakteristikat kryesore

- Zinxhiri intrusiv i pritjes: `LinkNode` zë 16 bajt dhe pozicionohet nga treguesit përpara/prapa plus një offset fiks; lista nuk i zotëron elementet, `DrainGuard` përdor një sentinel për të realizuar zbrazje FIFO të sigurt ndaj rihyrjes, dhe callback-at mund të vazhdojnë të futen në radhë pas sentinelit.
- Slotet në fluturim: `InFlightSlot` është saktësisht 64 bajt, `SlotCtx` ndodhet në offset 0, dhe struktura e mbivendosjes së platformës mund t'i dorëzojë kernelit drejtpërdrejt adresën e slotit.
- Ngarkesat jetime: me rastin e anulimit, ngarkesat me madhësi deri në 24 bajt dhe rreshtim deri në 8 bajt ruhen inline, ndërsa ngarkesat e tjera vendosen në box; të dyja lirohen vetëm kur arrin përfundimi, ndërsa shkatërrimi mbetet në bërthamën pronare.
- Tabela me faqe: çdo faqe ka 4 KB dhe mban 64 slot-e; `hio_trait::BitDir` e integron në linjë fjalën e parë të hartës bitore dhe përdor një herë `trailing_zeros` për të gjetur faqet dhe slot-et e lira.
- Rikuperim adaptiv: `PagedSlab::reclaim_idle` përdor `hio_trait::EwmaWatermark` për të vlerësuar numrin e slot-eve aktive dhe çinstaloi vetëm faqet ku maska është plotësisht e mbushur.
- Parandalimi i ABA-së: gjatë rikuperimit të faqeve, `gen_floor` përparon sipas rregullit të mbështjelljes; faqet e reja fillojnë nga kodi i përditësuar, ndaj përfundimet e vonuara nuk bien me slot-et e ripërdorura.
- Tabela slot-e e dendur me brezra: `GenSlab<T>` përdor `entry_li` për të ruajtur vlerat në mënyrë të dendur; indekset e lira lidhen me vetë slot-et e lira si një listë e lidhur, ndërsa me ngarkesë prej `u64` çdo slot zë vetëm 16 baitë; çelësat analizohen në O(1). `iter` / `iter_mut` bëjnë iteracion me çelësa; pasi kodi arrin maksimumin, mbështillet përsëri në 1, slot-et mund të ripërdoren përgjithmonë, ndërsa `reset` / `drain` ruajnë brezën e ardhshëm të pavarur për çdo indeks dhe çelësat e vjetër bëhen të pavlefshëm gjatë rindërtimit.
- Tabela slot-e e sheshtë: `Slab<T>` përdor indekse `u32` për adresim, vlerat ruhen vazhdimisht dhe indekset e lira lidhen me vetë slot-et e lira; futjet ripërdorin boshllëkun më të afërt; dorezat nuk mbajnë kod dhe i dorëzohen pronarit të mbrojtur tashmë nga numërimi i referencave; në gjendje të qëndrueshme nuk bëhen alokime.
- Tabela me kllapa të dobëta: `WeakHookList<T>` i përditëson kllapat e dobëta në një tampon të ripërdorur me doreza të forta, pa bërë alokime gjatë ciklit normal; `take_live` / `give_back` lejojnë që funksionet e kthimit të ekzekutohen jashtë huazimit, ndërsa `has_reclaim` lejon që cikli i lirë të përcaktojë nëse duhet të zgjohet ende.
- Mbrojtës për rikuperimin e tamponit: `RawGuard` dhe mbrojtësit e tipizuar ndodhen në `hio_trait` dhe rindërtojnë tokenin gjatë shkatërrimit ose rikuperimit të qartë; vetë tabela e slot-eve nuk varet nga implementimi i kontratës së tamponit.
- Radha e shtyrë e punës: `DeferQueue<O, T>` përdor `RefCell` për të ruajtur elementet që duhen ekzekutuar në këtë bërthamë; kur doreza shkatërrohet gjatë huazimit në loop, puna e çinstalimit shtyhet për ciklin e ardhshëm; zbrazja fillimisht e nxjerr të gjithë radhën dhe funksionet e kthimit mund ta fusin sërish në radhë në mënyrë të brendshme.
- Çelësi i gatishmërisë: `ReadyKey` ngjesh indeksin e slot-it dhe kodin në një fjalë 64-bitëshe; `encode` / `decode` përbëjnë ABI-në e përbashkët me `udata` të epoll-it, `udata` të kqueue-it dhe çelësat e përfundimit; `GEN_MAX` dhe `READY_PER_SEG` përcaktojnë kufirin e sipërm të kodeve dhe numrin e slot-eve për çdo segment.
- Tabela e slot-eve të sinjaleve: `SignalTable` ripërdor slot-et me `ReadyKey` prej 8 baitësh, mban numërimin e arm-ëve për llojin e sinjalit në këtë bërthamë dhe i mbajt në keshë sinjalet, gabimet dhe zgjuesit që duhen dorëzuar; çinstalimi kërkon vetëm një kërkim.
- Bazë e portueshme: kompilohet me `#![no_std]` + `alloc` dhe, përveç `hio_trait`, nuk sjell asnjë lloj kyçjeje, atomike ose të përbashkët ndërbërthamore; vetëm Unix dhe Windows përdorin alokimin e platformës dhe rezervimin e memorisë virtuale, ndërsa objektivat pa sistem operativ kthehen te alokuesi global.
- Tabela slot-e me faqe dhe brezra për objekte: `PagedGenSlab<T>` mban çdo vlerë `T` me `[MaybeUninit<T>; 64]`, një hartë bitore 64-bitëshe të zënies `occ` dhe një hartë bitore shtresore të boshllëqeve `hole` (`BitDir`), duke shmangur koston e diskriminuesit `Option<T>`; `reclaim_idle` përdor të njëjtën nivel ujë EWMA si `PagedSlab` dhe, pas ngarkesave të papritura, i mban faqet në vend që t'i ndezë e të i fikë vazhdimisht.
- Layout në kohën e përpilimit: strukturat kyçe fiksohen për madhësi në bajt dhe rreshtim nga `assert_size!` dhe `assert_align!`.

## Kontrolli i veçorive

- `std` (parazgjedhur): vetëm e përcjell `hio_trait/std`; sjellja e ndërtimit të host-it mbetet e pandryshuar.
- Pasi veçoria parazgjedhure çaktivizohet, kargoja kompilohet me `#![no_std]` + `alloc` dhe mund të ripërdoret në `target_os = "none"`; rezervimi i memorisë virtuale të platformës kthehet te alokuesi global.

## Organizimi i skedarëve

- `src/lib.rs`: eksportet e modulit; të gjitha tipet publike importohen nga rrënja e crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` dhe `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64-bajtësh, çelësi i gjeneratës dhe konteksti i ngarkesës jetime.
- `src/paged.rs`: faqe 4KB, bitmep dykahësh dhe rikuperim në nivel faqeje.
- `src/paged_gen.rs`: tabelë slot-esh me faqe dhe brezë me 64 slot-e `[MaybeUninit<T>; 64]` `PagedGenSlab<T>` dhe `SlabKey`.
- `src/gen_slab.rs`: tabela e dendur me brezra `GenSlab<T>`.
- `src/slab.rs`: tabela e sheshtë me adresim me indeks `u32` `Slab<T>`.
- `src/defer.rs`: radha e shtyrë e punës në këtë bërthamë `DeferQueue` dhe përcaktuesi i pronarit `DeferOwner`.
- `src/weak_hook.rs`: tabela me kllapa të dobëta `WeakHookList` dhe pragu i kapacitetit të lirë `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` dhe `READY_PER_SEG`.
- `src/signal.rs`: tabela e slot-eve për abonimin ndaj sinjaleve `SignalTable` dhe rezultati i kontrollit `SignalPoll`.
- `src/waker.rs`: zgjuesi me një slot `WakerSlot`, i cili përdor `Cell<Option<Waker>>` plotësisht të sigurt që nyjat pritëse në stivë të zëvendësojnë dhe të rimarrin zgjuesin jashtë huazimit.
- `src/weak_hook.rs`: regjistri i kllapave të dobëta `WeakHookList<T>`, i cili mbështet heqjen, zbrazjen dhe rikuperimin e kapacitetit të lirë.
- `examples/slab_basic.rs`: demonstrim i plotë i ekzekutueshëm.

## Përdorimi dhe ndërfaqja

```rust
//! Demonstrim i komponentëve bazë të `hio_slab`: zinxhiri intruziv i pritjes dhe slot-et në tranzit të faqezuara.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Kufiri i sipërm i fëmijëve të integruar me ngarkesë mbi 24 baitë, i bërë `!Send` përmes `Rc`.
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

/// Pritësi që përmban nyjën lidhëse është integruar në një zhvendosje të fiksuar.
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

// SIGURIA: gjatë gjithë ciklit të jetës së `Waiter`, `node` mbetet në atë zhvendosje baitësh,
// dhe çdo pritës i lidhur vendoset në një `Box` të fiksuar, pa u zhvendosur.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Zinxhir intruziv: pritësit e fiksuar futen nga fundi, mbrojtësi i zbraz sipas rendit të ardhjes së parë,
  // dhe gjatë shkatërrimit e heq sentinelin nga zinxhiri.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SIGURIA
    // dhe lidhet vetëm një herë në këtë zinxhir.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SIGURIA: Sentinelja mbetet e fiksuar gjatë jetës së rojtarit, në fillim nuk është e lidhur,
  // dhe kur rojtarët shkatërrohen, lista nuk huazohet.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SIGURIA: Prisësi i nxirrur mbahet ende nga `waiter_li`, jeta e të cilit është më e gjatë se cikli,
    // dhe e mban atë të fiksuar.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Slot-i në vazhdim: sloti i pavarur demonstron `arm`; tabela slot-esh me faqe lëshon çelës me mbrojtje brezash,
  // dhe rikthen faqet plotësisht të lira.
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

  // Future-i i hedhur dorëzon një ngarkesë më të madhe se buferi inline. Sloti e bokson atë,
  // Lëshohet vetëm kur arrihet përfundimi i kernelit.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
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
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

Demoja e plotë shih [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Ndërfaqja

### Lista intrusive e lidhur

`LinkTarget` specifikon offset-in në bajt `NODE_OFFSET` të `LinkNode`-it të inkorporuar; pasi një vlerë futet në listë, ajo duhet të mbajë një adresë fikse; demonstrimi e arrin këtë me `Box` plus pin.

`IntrusiveList<T>` nuk i zotëron elementet, por vetëm rishkruan treguesit e nyjeve.

- `new` / `is_empty`: krijon një listë bosh dhe kontrollon nëse është bosh.
- `push_back` / `push_front`: futen në listë në fund ose në krye; thirrësi garanton që objektivi është i fiksuar dhe nuk është futur në asnjë listë tjetër.
- `peek_front`: lexon objektivin në krye të zinxhirit pa e hequr nga zinxhiri.
- `pop_front` / `pop_back`: heqin objektivin nga lista dhe e kthejnë atë.
- `remove`: heq objektivin e specifikuar në kohë konstante; kthen `false` nëse nuk është në listë.
- `detach_all`: merr të gjithë listën në kohë konstante dhe e zbraz listën origjinale.

`DrainGuard::new` var një sentinel në fund të listës dhe `pop_next` kthen me radhë elementet përpara sentinelit; kur guard-i shkatërrohet, sentineli hiqet. Gjatë zbrazjes, callback-at mund të bëjnë vetëm `push_back` ose `remove`, elementet e reja bien pas sentinelit dhe nuk e zgjasin këtë raund.

### Slotet në fluturim

`SlotState` është `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` dhe `OrphanNotif`.

`InFlightSlot` është fiks 64 bajt, dhe gjendja me shenjën e jetimit janë të paketuara në të njëjtin bajt.

- `new`: krijon një slot të lirë me gjeneratën e specifikuar.
- `arm`: sloti kalon nga i lirë në `Submitted`, duke regjistruar llojin e operacionit dhe shenjat ndihmëse.
- `register_waker` / `complete` / `complete_notif`: regjistrojnë zgjuesin dhe aplikojnë përfundimin; operacionet dypjesëshe kalojnë fillimisht në `PendingNotif` dhe zgjimi bëhet vetëm pasi përfundon pjesa e dytë.
- `take_result`: pas përfundimit merr kodin e rezultatit dhe shenjën e përfundimit.
- `abandon`: dorëzon ngarkesën kur detyra hidhet poshtë; ngarkesat me madhësi jo më shumë se 24 bajt dhe align jo më shumë se 8 bajt ruhen inline, të tjerat boksohen dhe shkatërrohen vetëm kur arrihet përfundimi. Kthen `(mund të lëshohet menjëherë, waker i parkuar)`, waker-i i kthehet thirrësit për t'u shkatërruar jashtë huazimit.
- `abandon_keep_ctx`: kur kernelit ende mban strukturën e mbivendosjes së kontekstit, ndryshon vetëm gjendjen, pa shkruar ngarkesën; kthen gjithashtu `(mund të lëshohet menjëherë, waker i parkuar)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lexojnë gjendjen, shenjat dhe gjeneratën.
- `ctx_raw_ptr` / `raw_ctx_ptr`: merr adresën e papërpunuar të kontekstit; `gen_raw` lexon gjeneratën pa krijuar referencë.

`SlotCtx` është një bashkim 32-bajtësh, me offset 0 që përputhet me adresën e slotit. Shkrimi i ngarkesës, shkatërrimi dhe pamja e mbivendosjes së platformës kryhen të gjitha brenda `InFlightSlot`.

- `is_inline`: përcakton nëse ngarkesa mund të ruhet inline.

`SlotKey` përbëhet nga `idx` dhe `r#gen`; `encode` / `decode` konvertojnë midis fjalës 64-bitëshe dhe çelësit. `CompleteAction` është `None`, `Wake` dhe `ReleaseSlot`.

### Pllaka faqore

`PagedSlab` menaxhon 64 slote në fluturim me faqe 4KB; `SLOT_PER_PAGE` është numri i sloteve për faqe; `Page` është lloji i layout-it të faqes, me pretendim në kohën e përpilimit për 4096 bajt dhe rreshtim 4096.

- `new` / `with_min_keep_page`: krijojnë tabelën dhe përcaktojnë numrin minimal të faqeve që mbahen.
- `alloc` / `free` / `free_take_waker`: alokon një slot të ngarkuar dhe kthen çelësin, ose lëshon sipas çelësit; rruga e anulimit përdor `free_take_waker` për të marrë waker-in e parkuar dhe e shkatërron jashtë huazimit. Pas lëshimit gjenerata përparon me rrotullim dhe sloti kthehet gjithmonë në bitmapin e lirë.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: marrin treguesin e papërpunuar, pamjen e ndarë ose pamjen ekskluzive sipas çelësit; çelësat e skaduar kthejnë `None`.
- `reclaim_idle`: pranon një orë monotonike në nanosekonda, liron faqet plotësisht bosh sipas objektivit EWMA dhe kthen numrin e faqeve.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: numri i sloteve aktive, numri i faqeve aktive dhe pika fillestare e gjeneratës për faqet e reja.

### Tabelë slotesh objektesh me gjenerata të faqëzuara

`PagedGenSlab<T>` me `[MaybeUninit<T>; 64]` së bashku me bitmapsin `occ`, rojën e shkatërrimit `Page::drop` dhe bitmapsin hierarkik `hole` (`BitDir`) menaxhon objekte arbitrare `T` dhe lëshon automatikisht faqet plotësisht bosh gjatë rikuperimit në nivel faqeje.

- `new`: krijon një tabelë bosh.
- `insert` / `try_insert_with`: alokon një slot dhe gjeneron çelësin mbrojtës të gjeneratës `SlabKey`; ky i fundit mundëson lidhjen e burimeve të jashtme me një çelës të paracaktuar gjatë ndërtimit dhe rrotullim pa rrjedhje në rast dështimi.
- `remove` / `get` / `get_mut`: pas verifikimit të gjeneratës sipas çelësit, heq ose huazon vlerën; çelësat e gjeneratave të vjetra kthejnë `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: lëshon faqet plotësisht bosh që tejkalojnë kërkesën e lëmuar sipas nivelit EWMA, përparon `gen_floor` sipas rregullit të rrotullimit për të parandaluar ABA; i dyti njofton gjithashtu thirrësin për indeksin e faqes së kthyer.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: përshkon vlerat aktive, pyet madhësinë dhe numrin e faqeve bazë.

### Tabelë slotesh të dendura me gjenerata

`GenSlab<T>` ruan vlera dendur sipas indeksit, indekset e lira lidhen brenda vetë slotit bosh, dhe kërkimi kryen vetëm një kontroll të kufirit të gjeneratës dhe një krahasim gjendjeje.

- `new` / `with_gen` / `with_gen_max`: krijon tabelën, mund të caktojë kufirin e poshtëm të gjeneratës ose kufirin e rrotullimit për slotet e reja; nëse kufiri i poshtëm ose i sipërm nuk është brenda `1..=GEN_MAX`, ose kufiri i poshtëm është më i lartë se i sipërmi, panikon në pikën e thirrjes, dhe thirrjet konstante raportojnë gabim në kohën e kompilimit.
- `insert` / `remove`: fut vlerën dhe kthen çelësin, ose merr vlerën sipas çelësit; kur gjenerata e çelësit nuk përputhet, `remove` kthen `None`.
- `get` / `get_mut` / `contains`: zgjidh në vlerë aktive sipas çelësit; çelësat e skaduar dhe indekset jashtë tabelës kthejnë `None`.
- `iter` / `iter_mut`: përshkon vlerat aktive me çelësa.
- `len` / `is_empty` / `slot_cnt`: numri i vlerave aktive, kontrolli i boshësisë dhe numri i sloteve të alokuara.
- `reset` / `drain`: zbraz dhe lëshon grupin e sloteve, ndërkohë që regjistron gjeneratën e ardhshme të pavarur për çdo indeks (merret sipas indeksit, pjesa e pasme e pandërtuar ruhet deri në rindërtimin e atij indeksi); çelësat ende të vlefshëm para rivendosjes skadojnë kur indeksi përkatës rindërtohet për herë të parë.

Gjenerata rrotullohet në 1 pas `GEN_MAX`, sloti është gjithmonë i ripërdorshëm dhe nuk rrjedh për shkak të shterrimit të gjeneratave.

### Tabelë slotesh e sheshtë

`Slab<T>` ruan vlera dendur sipas indeksit `u32`, indekset e lira lidhen brenda vetë slotit bosh; doreza nuk mban gjeneratë dhe siguria e ripërdorimit garantohet nga numërimi i referencave të vetë pronarit.

- `new`: krijon një tabelë bosh.
- `insert` / `remove`: lidh vlerën dhe kthen indeksin, ose merr vlerën sipas indeksit; indekset e pavlefshme kthejnë `None`.
- `get` / `get_mut`: zgjidh në vlerë aktive sipas indeksit.
- `clear`: lëshon të gjitha vlerat dhe kthen slotet në tabelën e lirë.
- `len` / `is_empty` / `slot_cnt`: numri i vlerave aktive, kontrolli i boshësisë dhe numri i sloteve të alokuara.

### Radhë pune e shtyrë

`DeferOwner` përcakton pronarin të cilit i përket elementi i radhës: `Weak<T>` skadon pasi numri i fortë bëhet zero, `Rc<T>` është gjithmonë i gjallë, `()` tregon se pronari nuk dallohet; `is_alive` / `same_owner` përdoren për prerje dhe zbrazje.

`DeferQueue<O, T>` ruan `(pronar, element)`, pasqyron gjendjen jo-bosh me `Cell<bool>`, dhe kontrolli i boshësisë nuk huazon radhën.

- `new`: krijon një radhë bosh pa alokim.
- `push`: shton një element për pronarin e specifikuar.
- `is_empty` / `len`: nëse radha është bosh dhe numri aktual i elementeve.
- `retain_other`: hedh poshtë elementet e pronarit të specifikuar, mban elementet e cikleve të tjera në të njëjtin thread, për t'u përdorur kur mbyllet cikli.
- `drain_with`: nxjerr të gjithë radhën dhe ekzekuton kthimin për çdo element të pronarëve të gjallë; brenda kthimit mund të `push` përsëri, elementet e reja mbeten për raundin tjetër.
- `take_all`: merr të gjitha elementet (përfshirë ata me pronar të skaduar).

### Tabelë grepa të dobët

`WeakHookList<T: ?Sized>` regjistron grepa me `Weak`, mbështet `Weak<dyn Trait>` dhe nuk zgjat jetën e pronarit; buferi i dorezave të forta ripërdoret ndër raunde dhe lëshohet vetëm kur lista është bosh dhe kapaciteti tejkalon `IDLE_CAP` (8).

- `new`: krijon një tabelë bosh pa alokim.
- `register` / `register_rc`: regjistrojnë përkatësisht nga `Weak<T>` ose `&Rc<T>`.
- `is_empty` / `len`: numri i regjistrimeve, përfshirë elementet e skaduar.
- `take_live` / `give_back`: Ngrit krokun aktiv në tamponin përkohës dhe e kthen atë pas përfundimit të huazimit; kthimi mund të rimbyhet në cikël në mënyrë të sigurt ndërmjet këtyre dy hapave.
- `drain_with`: E kryen ngritjen, ekzekutimin dhe kthimin brenda; gjatë kthimit nuk lejohet rimbyrja në cikël.
- `has_reclaim` (kërkon `T: ReclaimHook`): Ndonjë krok aktiv ende mban memorie të rikuperueshme, e cila i jep cikut të pushimit bazë për të vendosur nëse do të vazhdojë planifikimin e rikuperimit.
- `has_idle_capacity` / `reclaim_idle`: Raporton dhe çliron tamponët e tepërt sipas `IDLE_CAP`; `has_idle_capacity_with` dhe `reclaim_idle_with` pranojnë pragje të personalizuara.
- `clear`: Hidh poshtë të gjithë krokët dhe tamponët.

### Çelësat e gatishmërisë

`ReadyKey` përbëhet nga `idx` dhe `r#gen`; `encode` / `decode` i shndërrojnë ato ndërmjet një fjale 64-bitëshe dhe çelësit, duke përbërë ABI-në e përbashkët për `udata`-n e epoll-it, `udata`-n e kqueue-it dhe çelësin e përfundimit.

- `new`: Paketon indeksin e vendit dhe kodin.
- `encode` / `decode`: I shndërrojnë ato ndërmjet `u64`-së dhe çelësit; kodi vendoset në 32 bitët e sipërm.
- `GEN_MAX`: Kufiri i sipërm i kodit (2³¹ − 1); pasi arrihet, ai rikthehet në 1 dhe vazhdon dorëzimin, ndërsa vendi nuk tërhiqet.
- `READY_PER_SEG`: 64 vende gati për çdo segment, të përdorura kur pjesa e pasme i ndan vetë tabelat e vendeve.

`SignalTable` ruan vendet e abonimit ndaj sinjaleve; `open` / `release` / `poll_next` / `clear_waker` përdorin të gjitha një `ReadyKey` prej 8 bajtësh; `release` kryen verifikimin dhe çlirimin me një kërkim të vetëm, ndërsa `poll_next` dorëzon fillimisht sinjalet e ruajtura, pastaj gabimin, dhe në fund regjistron zgjuesin duke kthyer `Pending`.

## Hollësitë e vlerësimit të performancës

${ ./bench/detail.md }
