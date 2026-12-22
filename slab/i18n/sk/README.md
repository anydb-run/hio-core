# hio_slab

Základná nízkonáročná vrstva runtimeu hio, ktorá jednrojadovému event loopu poskytuje invazívne čakacie reťazce, stránkované sloty v behu, zdieľané ready kľúce hránkových backendov a tabuľku slotov pre predplatiteľov signálov.

Dokončovacie systémové volania držia buffer aj platforomické štruktúry do návratu, avšak úloha môže byť zrušená skôr; plánovač musí tiež vyprázdniť budiče v poradí FIFO a poneať hránkové udalosti, ktoré jadro hlási iba raz, na strane používateľa. Tieto štruktúry patria výlučne k jednému jadrku a nie sú zdieľané medzi vláknami.

## Testovanie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Invazívny čakací reťazec: `LinkNode` má 16 bajtov a umiestňuje sa pomocou predného a zadného ukazovateľa a pevného offsetu; reťazec neobsahuje prvky, `DrainGuard` realizuje reentrabilné bezpečné FIFO drain pomocou sentinelu, spätné volanie môže pokračovať v enqueuingu za sentinelom.
- In-flight slot: `InFlightSlot` má presne 64 bajtov, `SlotCtx` sa nachádza na offsete 0, platformová overlay štruktúra umožňuje odovzdať adresu slotu priamo kernelu.
- Orfanovaná záťaž: pri zrušení sa záťaž veľkosti do 24 bajtov a zarovnania do 8 bajtov ukladá inline, ostatné záťaže sa boxujú; oboje sa uvoľní až po príchode completionu, deštrukcia zostáva na jadierku vlastníka.
- Stránková doska: každá stránka 4 KB a pojme 64 slotov, `hio_trait::BitDir` inlinuje prvé bitmapové slovo, jedno použitie `trailing_zeros` nájde voľnú stránku aj voľný slot.
- Adaptívny recycle: `PagedSlab::reclaim_idle` odhaduje počet aktívnych slotov pomocou `hio_trait::EwmaWatermark` a uvoľní iba stránky s plne zaplnenou maskou.
- Ochrana pred ABA: pri recyclovaní stránok sa `gen_floor` posúva podľa pravidla wraparound, nové stránky začínajú od novšieho generu, oneskorené dokončenie netrafí opakovane použitý slot.
- Generačná hustá tabuľka slotov: `GenSlab<T>` husto ukladá hodnoty cez `entry_li`, voľné indexy sú prepojené do reťazca v samotných prázdnych slotoch, pri `u64` záťaži zaberá každý slot len 16 bajtov; vyhľadávanie podľa kľúča je O(1). `iter` / `iter_mut` prechádzajú s kľúčom; po dosiahnutí vrchu generu sa wrapuje na 1, sloty sú vždy znovupoužiteľné, `reset` / `drain` pre každý index uchováva nezávislú ďalšiu generáciu, pri rekonštrukcii staré kľúče stratia platnosť.
- Plochá tabuľka slotov: `Slab<T>` adresuje cez `u32` index, hodnoty sú uložené nepretržite, voľné indexy sú prepojené do reťazca v samotných prázdnych slotoch, vloženie opäť použije najbližšiu dieru; úchyt neobsahuje gener, je odovzdaný vlastníkovi chránenému referenčným počítaním, v ustálenom stave nedochádza k alokáciám.
- Tabuľka slabých háčikov: `WeakHookList<T>` upgrade slabých háčikov na opakovane používané silné úchytové buffere, v ustálených kolách nedochádza k alokáciám; `take_live` / `give_back` umožňujú vykonať spätné volanie mimo požičania, `has_reclaim` umožňuje voľnému cyklu zistiť, či je ešte potrebné budiť.
- Strážca obnovy bufferu: `RawGuard` a typované strážce sa nachádzajú v `hio_trait`, pri deštrukcii alebo explicitnej obnove rekonštruujú token; samotná tabuľka slotov nezávisí na implementácii zmluvy o bufferoch.
- Odkladaný pracovný zoznam: `DeferQueue<O, T>` ukladá čakajúce položky tohto jadra cez `RefCell`, ak sa úchyt deštruuje, zatiaľ čo cyklus je požičaný, uvoľnenie sa zaradí do ďalšieho kola; vyprázdnenie najprv odobere celý zoznam, spätné volania môžu opätovne vkladať do zoznamu.
- Ready kľúč: `ReadyKey` stlačí index slotu a gener do jedného 64-bitového slova, `encode` / `decode` je zdieľané ABI pre epoll `udata`, kqueue `udata` a dokončovacie kľúče; `GEN_MAX` a `READY_PER_SEG` pevne určujú hornú hranicu generu a počet slotov na segment.
- Tabuľka signálových slotov: `SignalTable` opäť používa 8-bajtový `ReadyKey` pre sloty, udržiava počítadlo arm na toto jadro podľa druhu signálu a uchováva v cache signály na doručenie, chyby a budiče; uvoľnenie vyžaduje iba jedno vyhľadávanie.
- Prenosná základňa: kompilácia s `#![no_std]` + `alloc`, mimo `hio_trait` sa neintrodukuje žiadna uzamykacia, atomická ani medzijadrová zdieľaná štruktúra; iba Unix a Windows používajú platforomickú alokáciu a commit virtuálnej pamäte, cieľ bez operačného systému sa odvoláva na globálny alokátor.
- Stránková generačná tabuľka objektových slotov: `PagedGenSlab<T>` ukladá ľubovoľnú hodnotu `T` pomocou `[MaybeUninit<T>; 64]`, 64-bitovej obsadenostnej bitmapy `occ` a hierarchickej bitmapy `hole` (`BitDir`), čím sa vynecháva diskriminátor `Option<T>`; `reclaim_idle` zdieľa EWMA prah s `PagedSlab`, po špičkovej záťaži sa stránky držia namiesto okamžitého opakovitého prepínania.
- Kompilačný layout: kľúčové štruktúry majú pevnú veľkosť a zarovnanie bajtov prostredníctvom `assert_size!` a `assert_align!`.

## Bránenie vlastností

- `std` (predvolené): iba prepisuje `hio_trait/std`, správanie hostiteľského buildu zostáva nezmenené.
- Po vypnutí predvolených vlastností sa crate kompiluje s `#![no_std]` + `alloc` a dá sa opäť použiť na `target_os = "none"`; platforomický commit virtuálnej pamäte degraduje na globálny alokátor.

## Rozloženie súborov

- `src/lib.rs`: export modulov, všetky verejné typy sa importujú z koreňa crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: 64-bajtový `InFlightSlot`, kľúč generácie a kontext orfanovanej záťaže.
- `src/paged.rs`: 4 KB stránky, dvojúrovňová bitmapa a stránkové reclaiming.
- `src/paged_gen.rs`: 64-slotová `[MaybeUninit<T>; 64]` stránková generačná tabuľka slotov `PagedGenSlab<T>` a `SlabKey`.
- `src/gen_slab.rs`: generačná hustá tabuľka slotov `GenSlab<T>`.
- `src/slab.rs`: plochá tabuľka slotov `Slab<T>` s `u32` indexovaným adresovaním.
- `src/defer.rs`: fronta odloženej práce tohto jadra `DeferQueue` a určenie vlastníka `DeferOwner`.
- `src/weak_hook.rs`: tabuľka slabých háčikov `WeakHookList` a prah voľnej kapacity `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` a `READY_PER_SEG`.
- `src/signal.rs`: tabuľka slotov odberu signálov `SignalTable` a výsledok pollingu `SignalPoll`.
- `src/waker.rs`: jednoslotový prebúdzač `WakerSlot`, ktorý prostredníctvom čisto bezpečného `Cell<Option<Waker>>` umožňuje čakajúcim uzlom na zásobníku mimo výpožičky vymeniť a získať späť prebúdzač.
- `src/weak_hook.rs`: `WeakHookList<T>` registra slabých háčikov, podporuje orezávanie, vyprázdňovanie a znovuzískavanie voľnej kapacity.
- `examples/slab_basic.rs`: kompletný spustiteľný príklad.

## Použitie a rozhranie

```rust
//! Precvičuje základné stavebné prvky `hio_slab`: intruzívny reťazec čakania a stránkované in-flight sloty.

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

/// Horný limit inline orphan pre užitočné zaťaženie presahujúce 24 bajtov a pomocou `Rc` ho robí `!Send`.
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

/// Čakateľ, ktorý na pevnom posune vkladá uzol prepojenia.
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

// SAFETY: Počas celej životnosti `Waiter` si `node` zachováva tento bajtový posun,
// a každý prepojený čakateľ je umiestnený v pevnom `Box` a nepohybuje sa.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intruzívny reťazec: pevne umiestnení čakatelia sa vkladajú od chvosta, guard ich vyprázdňuje v poradí FIFO,
  // pri deštrukcii sa sentinel odpojí z reťazca.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: Čakateľ v boxe zostáva počas celého vyprázdňovania pevný,
    // a je do tohto reťazca prepojený iba raz.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: Sentinel zostáva pevný počas životnosti guardu, na začiatku nie je prepojený,
  // a pri deštrukcii guardu nie je reťazec požičaný.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: Vysunutý čakateľ je stále držaný v `waiter_li`, ktorého životnosť je dlhšia ako cyklus,
    // a tým zostáva pevný.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight sloty: samostatný slot demonštruje `arm`; stránkovaná tabuľka slotov vydáva kľúče s generačnou ochranou,
  // a recykluje úplne voľné stránky.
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

  // Dropnutý future odovzdá datovú časť väčšiu ako inline bufer. Slot ju zaboxuje,
  // Uvoľní sa až po príchode dokončenia v jadre.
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

Kompletnú ukážku nájdete v [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Rozhranie

### Invazívny zoznam

`LinkTarget` deklaruje byteový offset `NODE_OFFSET` zabudovaného `LinkNode`; hodnota, ktorá raz vstúpi do zoznamu, musí zachovať pevnú adresu – príklad to dosahuje pomocou `Box` s pin.

`IntrusiveList<T>` neobsahuje prvky, len prepisuje ukazovatele uzlov.

- `new` / `is_empty`: vytvorenie prázdneho zoznamu a test, či je prázdny.
- `push_back` / `push_front`: vloženie na konci alebo na začiatku zoznamu; volajúci garantuje, že cieľ má pevnú adresu a nie je súčasťou iného zoznamu.
- `peek_front`: prečíta cieľ na hlave reťazca bez odpojenia reťazca.
- `pop_front` / `pop_back`: odpojenie zo zoznamu a vrátenie cieľa.
- `remove`: odobranie zadaného cieľa v konštantnom čase; ak cieľ nie je v zozname, vráti `false`.
- `detach_all`: prevzatie celého zoznamu v konštantnom čase, pôvodný zoznam sa vyprázdni.

`DrainGuard::new` pripevní sentinel na koniec zoznamu, `pop_next` po sebe vráti prvky pred sentinelom; pri deštrukcii guarda sa sentinel odstráni. Počas drain môže spätné volanie len `push_back` alebo `remove`; nové prvky sa umiestnia za sentinel a nepredlžujú aktuálnu fázu.

### In-flight slot

`SlotState` má hodnoty `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` a `OrphanNotif`.

`InFlightSlot` má fixných 64 bajtov; stav a orphan flag sú stlačené do jedného bajtu.

- `new`: vytvorenie voľného slotu s zadanou generáciou.
- `arm`: slot prejde z voľného stavu do `Submitted`, zaznamená sa typ operácie a pomocná značka.
- `register_waker` / `complete` / `complete_notif`: registrácia wakera, aplikácia completionu; dvojfázová operácia najprv prejde do `PendingNotif`, wakeup sa vykoná až po dokončení druhej fázy.
- `take_result`: po completionu sa odobere výsledný kód a flag completionu.
- `abandon`: pri dropnutí úlohy odovzdá datovú časť; datové časti s veľkosťou do 24 B a zarovnaním do 8 B sa skladajú inline, ostatné sa zaboxujú; deštrukcia nastane až po príchode dokončenia. Vráti `(svobodne_uvolniteľný, parkovaný_waker)`; waker sa vráta volajúcej strane na deštrukciu mimo požičiavania.
- `abandon_keep_ctx`: ak jadro ešte drží prekryvovú kontextovú štruktúru, zmení len stav a nepíše datovú časť; rovnako vráti `(svobodne_uvolniteľný, parkovaný_waker)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: čítanie stavu, značky a generácie.
- `ctx_raw_ptr` / `raw_ctx_ptr`: získanie hrubej adresy kontextu; `gen_raw` prečíta generáciu bez vytvorenia odkazu.

`SlotCtx` je 32-bitová únia, offset 0 sa prekrýva s adresou slotu. Zápisy datovej časti, deštrukcia aj platformový prekryvový pohľad sa vykonávajú interné v `InFlightSlot`.

- `is_inline`: určuje, či sa datová časť dá skladáť inline.

`SlotKey` pozostáva z `idx` a `r#gen`, `encode` / `decode` konvertuje medzi 64-bitovým slovom a kľúčom. `CompleteAction` má hodnoty `None`, `Wake` a `ReleaseSlot`.

### Stránková tabuľa

`PagedSlab` riadi 64 in-flight slotov po stránkach 4 KB, `SLOT_PER_PAGE` udáva počet slotov na stránku, `Page` je typ layoutu stránky s kompoilačnou aserciou 4096 bajtov a zarovnaním 4096.

- `new` / `with_min_keep_page`: vytvorenie tabule a nastavenie minimálneho počtu zachovaných stránok.
- `alloc` / `free` / `free_take_waker`: alokácia naloženého slotu s vrátením kľúča, alebo uvoľnenie podľa kľúča; cesta zrušenia používa `free_take_waker` na získanie parkovaného wakeru a deštrukciu mimo požičiavania. Po uvoľnení generácia obtekuje dopredu, slot sa vždy vráti do voľnej bitovej mapy.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: získanie raw ukazovateľa, zdieľaného view alebo exklusívneho view podľa kľúča; expirovaný kľúč vráti `None`.
- `reclaim_idle`: berie monotónny nanosekundový čas, uvoľní úplne prázdne stránky podľa EWMA cieľa a vráti ich počet.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: počet aktívnych slotov, počet aktívnych strán a spodná hranica generácie nových strán.

### Stránkovaná generačná tabuľka objektových slotov

`PagedGenSlab<T>` riadi ľubovoľné objekty `T` pomocou `[MaybeUninit<T>; 64]` s bitovou mapou `occ`, deštruktorným strážcom `Page::drop` a hierarchickou bitovou mapou `hole` (`BitDir`); pri stránkovom reklamovaní sa automaticky uvoľnia úplne prázdne stránky.

- `new`: vytvorenie prázdnej tabuľky.
- `insert` / `try_insert_with`: alokácia slotu a generácia generačne chráneného kľúča `SlabKey`; druhý variant podporuje viazanie externých zdrojov podľa preddefinovaného kľúča počas konštrukcie s nulovou únikovou spätnou zmenou pri zlyhaní.
- `remove` / `get` / `get_mut`: po overení generácie podľa kľúča odstránenie alebo požičiavanie hodnoty; kľúč staršej generácie vráti `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: uvoľnenie úplne prázdnych strán nad hladinou EWMA (vyhladená potreba), posun `gen_floor` podľa pravidiel obtekania proti ABA; druhý variant navyše informuje volajúcu stranu o vrátených indexoch strán.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: iterácia aktívnych hodnôt, dopyt po veľkosti a počet základných strán.

### Generačná hustá tabuľka slotov

`GenSlab<T>` skladá hodnoty husto podľa indexu, voľné indexy sú prepojené do prázdnych slotov samotných; vyhľadávanie vyžaduje len jednu kontrolu horného limitu generácie a jedno porovnanie stavu.

- `new` / `with_gen` / `with_gen_max`: vytvorenie tabuľky, s možnosťou nastaviť spodnú hranicu generácie alebo horný limit obtekania pre nové sloty; ak spodná hranica alebo limit nie je v `1..=GEN_MAX`, alebo spodná hranica presahuje horný limit, panic na mieste volania; konštantné volanie vyvolá chybu v čase kompilácie.
- `insert` / `remove`: vrátenie hodnoty a kľúča pri vložení, alebo získanie hodnoty podľa kľúča; `remove` vráti `None`, ak generácia kľúča nezodpovedá.
- `get` / `get_mut` / `contains`: vyriešenie na aktívnu hodnotu podľa kľúča; expirované kľúče aj indexy mimo tabuľky vrátia `None`.
- `iter` / `iter_mut`: iterácia aktívnych hodnôt s kľúčmi.
- `len` / `is_empty` / `slot_cnt`: počet aktívnych hodnôt, kontrola prázdna a počet alokovaných slotov.
- `reset` / `drain`: vymazanie a uvoľnenie poľa slotov, súčasne zaznamenanie nezávislej ďalšej generácie pre každý index (vybierané podľa indexu, nezrekonštruovaný chvost sa zachováva do rekonštrukcie daného indexu); kľúče platné pred resetom stratia platnosť pri prvej rekonštrukcii príslušného indexu.

Po dosiahnutí generácie `GEN_MAX` sa obtekuje na 1; sloty sú vždy opäť použiteľné, nedôjde k úniku v dôsledku vyčerpania generácií.

### Plochá tabuľka slotov

`Slab<T>` skladá hodnoty husto podľa `u32` indexu, voľné indexy sú prepojené do prázdnych slotov samotných; manipulátory generáciu neobsahujú, bezpečnosť opätového použitia zaisťuje referenčné počítadlo vlastníka.

- `new`: vytvorenie prázdnej tabuľky.
- `insert` / `remove`: viazanie hodnoty a vrátenie indexu, alebo získanie hodnoty podľa indexu; neplatný index vráti `None`.
- `get` / `get_mut`: vyriešenie na aktívnu hodnotu podľa indexu.
- `clear`: uvoľnenie všetkých hodnôt a vrátenie slotov do voľnej tabuľky.
- `len` / `is_empty` / `slot_cnt`: počet aktívnych hodnôt, kontrola prázdna a počet alokovaných slotov.

### Odložená pracovná fronta

`DeferOwner` určuje vlastníka položky fronty: `Weak<T>` expíruje, keď silné referenčné počítadlo dosiahne nulu, `Rc<T>` je vždy živý, `()` znamená nerozdelenie po vlastníkoch; `is_alive` / `same_owner` slúžia na prerezávanie a vyprázdňovanie.

`DeferQueue<O, T>` ukladá `(vlastník, položka)`, zrkadlí neprázdny stav pomocou `Cell<bool>`, kontrola prázdna nepožičiava frontu.

- `new`: vytvorenie prázdnej fronty bez alokácie.
- `push`: pridanie položky pre zadaného vlastníka.
- `is_empty` / `len`: či je fronta prázdna a skutočný počet položiek.
- `retain_other`: zahodí položky zadaného vlastníka, zachová položky iných cyklov na rovnom vlákne, na použitie pri zatváraní cyklu.
- `drain_with`: zobrať celú frontu, pre živých vlastníkov vykonať volateľ pre každú položku; vo vnútri volateľa sa môže opäť volať `push`, nové položky sa odkladajú na ďalšie kolo.
- `take_all`: zobrať všetky položky (vrátane tých s expirovaným vlastníkom).

### Tabuľka slabých háčikov

`WeakHookList<T: ?Sized>` registrová háčiky pomocou `Weak`, podporuje `Weak<dyn Trait>`, nepredlžuje životnosť vlastníka; buffer silných manipulátorov sa opäť používa medzi kolami, uvoľní sa len ak je zozor prázdny a kapacita presahuje `IDLE_CAP` (8).

- `new`: vytvorenie prázdnej tabuľky bez alokácie.
- `register` / `register_rc`: registrácia z `Weak<T>` alebo `&Rc<T>` podľa toho.
- `is_empty` / `len`: počet registrovaných, vrátane expirovaných položiek.
- `take_live` / `give_back`: presunú živé háčiky do dočasnej vyrovnávacej pamäte a po skončení požičania ich vrátia; volanie späť môže medzi týmito dvoma krokmi bezpečne opätovne vstúpiť do cyklu.
- `drain_with`: vnútorne dokončí presun, vykonanie aj vrátenie; počas volania späť nie je povolené opätovné vstupovanie.
- `has_reclaim` (vyžaduje `T: ReclaimHook`): ak niektorý živý háčik stále udržiava pamäť vhodnú na opätovné získanie, cyklus voľnosti môže na základe toho rozhodnúť, či bude pokračovať v plánovaní opätovného získavania.
- `has_idle_capacity` / `reclaim_idle`: podľa `IDLE_CAP` nahlásia a uvoľnia prebytočnú vyrovnávaciu pamäť; `has_idle_capacity_with` a `reclaim_idle_with` prijímajú vlastný prah.
- `clear`: zahodí všetky háčiky aj vyrovnávaciu pamäť.

### Kľúče pripravenosti

`ReadyKey` pozostáva z `idx` a `r#gen`; `encode` / `decode` prevádzajú medzi 64-bitovým slovom a kľúčom a predstavujú ABI zdieľané medzi `udata` v epoll, `udata` v kqueue a kľúčmi dokončenia.

- `new`: zabalí index drážky a generáciu.
- `encode` / `decode`: prevádzajú medzi `u64` a kľúčom; generácia sa umiestňuje do vyšších 32 bitov.
- `GEN_MAX`: horná hranica generácie (2³¹ − 1); po jej dosiahnutí sa generácia prepne na 1 a odovzdávanie pokračuje, pričom drážka sa neodstráni.
- `READY_PER_SEG`: na každý segment pripadá 64 drážok pripravenosti, ktoré môže backend používať pri samostatnom prideľovaní poľa drážok.

`SignalTable` ukladá drážky odberu signálov; `open` / `release` / `poll_next` / `clear_waker` jednotne používajú 8-bajtový `ReadyKey`; `release` pri jedinom vyhľadávaní dokončí overenie a uvoľnenie, zatiaľ čo `poll_next` najprv odovzdá signály uložené v vyrovnávacej pamäti, potom chyby, napokon zaregistruje prebúdzací prvok a vráti `Pending`.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
