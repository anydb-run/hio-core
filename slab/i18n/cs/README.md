# hio_slab

hio je nízkopaměťová základní vrstva běhového prostředí, která pro jednovláknový event loop poskytuje invazivní čekací řetězec, paginované in-flight sloty spravované stránkováním, sdílené klíče hotovosti na okrajovém back-endu a tabulku signálových slotů pro odběr signálů.

System calls s dokončením drží bufer i platformní struktury po celou dobu do návratu, přitom úloha může být zrušena dříve; plánovač musí navíc vyprazdňovat buditeliny v pořadí FIFO a poneávat na uživatelské straně okrajové události, které jádro hlásí pouze jednou. Všechny tyto struktury patří pouze jednomu jádru a nejsou sdíleny napříč vlákny.

## Hodnocení výkonu

${ ./bench.md }

## Hlavní vlastnosti

- Intruzivní čekací řetěz: `LinkNode` zabírá 16 bajtů a je určen předním a zadním ukazatelem a pevným offsetem; seznam nevlastní prvky, `DrainGuard` pomocí sentinelu zajišťuje reentrantně bezpečné vyprázdnění FIFO a callback může po sentinelu dál vkládat do fronty.
- In-flight slot: `InFlightSlot` má přesně 64 bajtů, `SlotCtx` je na offsetu 0 a platformní překryvná struktura může jádru předat adresu slotu přímo.
- Osiřelý payload: při zrušení se payload o velikosti nejvýše 24 bajtů a zarovnání nejvýše 8 bajtů ukládá inline, ostatní payloady se boxují; oba se uvolní až při příchodu dokončení a destrukce zůstává na vlastnickém jádru.
- Paginovaný slab: 4 kB na stránku, 64 slotů na stránku; `hio_trait::BitDir` inlinuje první slovo bitmapy, každý najde volnou stránku a volný slot jedním `trailing_zeros`.
- Adaptivní úklid: `PagedSlab::reclaim_idle` odhaduje počet aktivních slotů pomocí `hio_trait::EwmaWatermark` a uvolňuje pouze stránky, jejichž maska je plná.
- Ochrana před ABA: při úklidu stránek se `gen_floor` posouvá podle pravidla přepnutí (wraparound), nové stránky začínají novějším kódem, pozdní dokončení nepostihne recyklovaný slot.
- Generační hustá tabulka slotů: `GenSlab<T>` ukládá hodnoty hustě přes `entry_li`, volné indexy se jako seznam propojují přímo v prázdných slotech, při zátěži `u64` každý slot zabírá pouze 16 bajtů; dekodování podle klíče je O(1). `iter` / `iter_mut` iteruje s klíči; když kódy dosáhnou maxima, přepnou se na 1, sloty jsou vždy znovu využitelné, `reset` / `drain` si pro každý index drží samostatnou příští generaci, při obnovení staré klíče neplatí.
- Plochá tabulka slotů: `Slab<T>` adresuje přes `u32` index, hodnoty jsou uloženy spojitě, volné indexy se jako seznam propojují přímo v prázdných slotech, vložení recykluje nejbližší mezerník; úchyt nezahrnuje kód, předává se vlastníkovi chráněnému referenčním počítadlem, v ustáleném stavu nealokuje.
- Tabulka slabých háků: `WeakHookList<T>` aktualizuje slabé háky na recyklovanou silnou zónu úchytů, ustálená kola nealokuje; `take_live` / `give_back` umožňují volání spírat mimo zapůjčení, `has_reclaim` nechal volnému cyklu posoudit, zda má dál budit.
- Guard obnovení bufferu: `RawGuard` a typovaní guardi jsou v `hio_trait`, při zničení nebo explicitním obnovení rekonstruují token; samotná tabulka slotů nezávisí na implementaci smlouvy bufferu.
- Fronta odložených prací: `DeferQueue<O, T>` drží položky k vykonání na tomto jádru v `RefCell`, když se úchyt zničí během zapůjčení smyčky, uvolnění se zařadí do dalšího kola; vyprazdnění nejprve vytáhne celou frontu, volání mohou znovu vkládat do fronty.
- Klíč hotovosti: `ReadyKey` stlačuje index slotu a kód do jednoho 64bitového slova, `encode` / `decode` je sdílené ABI pro epoll `udata`, kqueue `udata` a dokončovací klíče; `GEN_MAX` a `READY_PER_SEG` fixují horní mez kódů a počet slotů na segment.
- Tabulka signálových slotů: `SignalTable` recykluje sloty přes 8bajtový `ReadyKey`, pro každý typ signálu drží počítadlo arm na tomto jádru a cache čekající signály, chyby a buditeliny; uvolnění vyžaduje pouze jedno vyhledání.
- Portabilní základ: kompiluje se s `#![no_std]` + `alloc`, mimo `hio_trait` neuvádí žádné zámky, atomy ani typy sdílené napříč jádry; pouze Unix a Windows používají platformní alokaci a commit virtuální paměti, cíle bez operačního systému přecházejí na globální alokátor.
- Paginovaná generační tabulka objektových slotů: `PagedGenSlab<T>` ukládá libovolné hodnoty `T` přes `[MaybeUninit<T>; 64]`, 64bitovou obsaženostní bitmapu `occ` a hierarchickou bitmapu `hole` (`BitDir`), bez diskriminačního pole `Option<T>`; `reclaim_idle` sdílí EWMA watermark s `PagedSlab`, po špičce zátěže drží stránky místo okamžitého opakovaného přepínání.
- Layout v době překladu: klíčové struktury mají pevně danou velikost v bajtech a zarovnání pomocí `assert_size!` a `assert_align!`.

## Ovládání funkcí

- `std` (výchozí): pouze propouští `hio_trait/std`, chování buildu hostitele se nemění.
- Po vypnutí výchozích funkcí se crate kompiluje s `#![no_std]` + `alloc` a lze ho použít na `target_os = "none"`; platformní commit virtuální paměti degeneruje na globální alokátor.

## Rozvržení souborů

- `src/lib.rs`: exporty modulů; veřejné typy se importují z kořene crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: 64bajtový `InFlightSlot`, generační klíč a kontext osiřelého payloadu.
- `src/paged.rs`: 4KB stránky, dvouúrovňová bitmapa a recyklace na úrovni stránek.
- `src/paged_gen.rs`: 64slotová paginovaná generační tabulka slotů `PagedGenSlab<T>` s `[MaybeUninit<T>; 64]` a `SlabKey`.
- `src/gen_slab.rs`: generační hustá tabulka slotů `GenSlab<T>`.
- `src/slab.rs`: plochá tabulka slotů `Slab<T>` s `u32` indexovým adresováním.
- `src/defer.rs`: fronta odložených prací na tomto jádru `DeferQueue` a určení vlastníka `DeferOwner`.
- `src/weak_hook.rs`: tabulka slabých háků `WeakHookList` a prahová volná kapacita `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` a `READY_PER_SEG`.
- `src/signal.rs`: tabulka signálových slotů `SignalTable` a výsledek opytování `SignalPoll`.
- `src/waker.rs`: single-slot buditelina `WakerSlot`, čistě bezpečné `Cell<Option<Waker>>` pro uzel čekající na stacku, který může buditeliny nahrazovat a vracet mimo zapůjčení.
- `src/weak_hook.rs`: registr slabých háků `WeakHookList<T>`, podporuje odřezávání, vyprazdnění a recykli volné kapacity.
- `examples/slab_basic.rs`: kompletní spustitelná ukázka.

## Použití a rozhraní

```rust
//! Demonstrace základních stavebních prvků `hio_slab`: invazivní čekací řetězec a paginované in-flight sloty.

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

/// Horní mez inlinovaných osirenců s zátěží nad 24 bajtů, přes `Rc` se stává `!Send`.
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

/// Čekatel s uzel propojením vestavěným na fixním offsetu.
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

// SAFETY: `Waiter` drží `node` na daném byte offsetu po celý životní cyklus,
// a každý propojený čekatel je v fixním `Box` a nepohybuje se.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Invazivní řetězec: fixní čekateli vstupují z konce, guard vyprazdňuje v pořadí FIFO,
  // při zničení se sentinel odpojí z řetězce.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: zabalovaní čekateli zůstávají fixní po celou dobu vyprazdnění,
    // a jsou do tohoto řetězce propojeni pouze jednou.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: sentinel zůstává fixní po celou dobu existence guardu, initialně nespojen,
  // a při zničení guardu není seznam zapůjčen.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: vytažený čekatel je stále držán `waiter_li`, jeho životnost delší než smyčka,
    // a drží ho na místě.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight sloty: samostatný slot ukazuje `arm`; paginovaná tabulka vydává klíče s generační ochranou,
  // a recykluje úplně volné stránky.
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

  // Opuštěný future předá zatížení větší než vnitřní vyrovnávací buffer. Slot jej zabalí,
  // a uvolní ho až po doručení dokončení jádrem.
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

Úplnou ukázku najdete v [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Rozhraní

### Intruzivní spojový seznam

`LinkTarget` udává bajtový offset `NODE_OFFSET` vloženého `LinkNode`; jakmile je hodnota zařazena do seznamu, musí zůstat na pevné adrese, čehož ukázka dosahuje pomocí `Box` a pin.

`IntrusiveList<T>` nevlastní prvky, přepisuje pouze ukazatele v uzlech.

- `new` / `is_empty`: vytvoření prázdného seznamu a test prázdnosti.
- `push_back` / `push_front`: zařazení na konec nebo na začátek; volající zaručuje, že cíl je pevně umístěn a není zařazen v jiném seznamu.
- `peek_front`: přečte cíl na začátku řetězce, aniž by jej z řetězce odebíral.
- `pop_front` / `pop_back`: vyjmutí ze seznamu a vrácení cíle.
- `remove`: vyjme zadaný cíl v konstantním čase; pokud není zařazen, vrací `false`.
- `detach_all`: v konstantním čase odebere celý seznam a původní seznam vyprázdní.

`DrainGuard::new` připevní na konec seznamu sentinel, `pop_next` postupně vrací prvky před sentinelem; při destrukci guardu se sentinel odstraní. Během vyprázdnění mohou zpětné callbacky pouze `push_back` nebo `remove`; nové prvky se zařadí za sentinel a neprodlužují aktuální kolo.

### In-flight sloty

`SlotState` nabývá hodnot `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` a `OrphanNotif`.

`InFlightSlot` má pevně 64 bajtů, stav a značka osiřelosti jsou stlačeny do stejného bajtu.

- `new`: vytvoří volný slot se zadanou generací.
- `arm`: slot přejde z volného stavu do `Submitted`, zaznamená typ operace a pomocnou značku.
- `register_waker` / `complete` / `complete_notif`: registrace wakeru a aplikace dokončení; dvoufázová operace nejprve vstoupí do `PendingNotif`, druhá fáze dokončení probudí.
- `take_result`: po dokončení převezme výsledkový kód a příznak dokončení.
- `abandon`: při opuštění úlohy předá zatížení; zatížení o velikosti nejvýše 24 bajtů a zarovnání nejvýše 8 bajtů se uloží inline, zbývající se zabalí a zničí až po doručení dokončení. Vrací `(lze okamžitě uvolnit, probouzeč pozastavený na čekání)`, přičemž probouzeč se předává zpět volajícímu, aby jej zničil mimo dobu půjčení.
- `abandon_keep_ctx`: pokud jádro stále drží strukturu překrytí kontextu, změní pouze stav a do zatížení nepíše; rovněž vrací `(lze okamžitě uvolnit, probouzeč pozastavený na čekání)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: čte stav, značky a generaci.
- `ctx_raw_ptr` / `raw_ctx_ptr`: získá surovou adresu kontextu; `gen_raw` čte náhradu bez vytvoření odkazu.

`SlotCtx` je 32bajtový union, jehož posun 0 se kryje s adresou slotu. Zapisování zatížení, zničení i platformový pohled na překrytí provádí interně `InFlightSlot`.

- `is_inline`: určí, zda lze zatížení uložit inline.

`SlotKey` se skládá z `idx` a `r#gen`; `encode` / `decode` převádějí mezi 64bitovým slovem a klíčem. `CompleteAction` je `None`, `Wake` a `ReleaseSlot`.

### Stránkový slab

`PagedSlab` spravuje 64 in-flight slotů v 4KB stránkách, `SLOT_PER_PAGE` udává počet slotů na stránku, `Page` je typ rozvržení stránky s asercí při překladu na 4096 bajtů a zarovnání 4096.

- `new` / `with_min_keep_page`: vytvoří tabulku a nastaví minimální počet ponechaných stránek.
- `alloc` / `free` / `free_take_waker`: alokuje již naplněný slot a vrátí klíč nebo jej uvolní podle klíče; pro zrušení cesty použijte `free_take_waker` a získejte probouzeč pozastavený na čekání, který se zničí mimo dobu půjčení. Po uvolnění se číslo generace posune dál a slot se vždy vrátí do bitové mapy volných slotů.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: podle klíče získají surový ukazatel, sdílený nebo výhradní pohled; u prošlého klíče vrací `None`.
- `reclaim_idle`: přijímá monotónní hodiny v nanosekundách, podle cíle EWMA uvolňuje zcela prázdné stránky a vrací počet stránek.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: počet aktivních slotů, počet aktivních stránek a výchozí číslo generace pro nové stránky.

### Tabulka slotů objektů s generacemi a stránkováním

`PagedGenSlab<T>` spravuje libovolný objekt `T` pomocí `[MaybeUninit<T>; 64]` spolu s bitovou mapou `occ`, chráničem zničení `Page::drop` a hierarchickou bitovou mapou `hole` (`BitDir`); při stránkovém uvolňování automaticky uvolní zcela prázdné stránky.

- `new`: vytvoří prázdnou tabulku.
- `insert` / `try_insert_with`: alokuje slot a vytvoří klíč ochrany generace `SlabKey`; druhá možnost umožňuje během konstrukce navázat externí prostředky podle předem stanoveného klíče a při selhání je bez úniku vrátit.
- `remove` / `get` / `get_mut`: ověří podle klíče generaci, poté hodnotu odstraní nebo půjčí; starý klíč generace vrátí `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: podle hladiny EWMA uvolní zcela prázdné stránky nad plynulou potřebou a podle pravidel posunu posune `gen_floor`, aby zabránilo problému ABA; druhá verze navíc oznámí volajícímu indexy vrácených stránek.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: iteruje přes živé hodnoty a zjišťuje velikost či počet podkladových stránek.

### Hustá tabulka slotů s generacemi

`GenSlab<T>` ukládá hodnoty hustě podle indexů; volné indexy propojuje pomocí prázdných slotů, takže vyhledávání provádí pouze jednu kontrolu horní hranice generace a jednu kontrolu stavu.

- `new` / `with_gen` / `with_gen_max`: vytvoří tabulku a umožňuje nastavit dolní hranici generace nových slotů nebo horní hranici posunu; pokud dolní či horní hranice není v rozsahu `1..=GEN_MAX` nebo je dolní hranice vyšší než horní, dojde v místě volání k panic; při volání s konstantami se chyba objeví již během kompilace.
- `insert` / `remove`: vloží hodnotu a vrátí klíč nebo podle klíče hodnotu získá; pokud se číslo generace v klíči neshoduje, `remove` vrátí `None`.
- `get` / `get_mut` / `contains`: rozluští klíč na živou hodnotu; zastaralý klíč i index mimo tabulku vrátí `None`.
- `iter` / `iter_mut`: iteruje přes živé hodnoty spolu s jejich klíči.
- `len` / `is_empty` / `slot_cnt`: počet živých hodnot, zjištění prázdnosti a počet alokovaných slotů.
- `reset` / `drain`: vymaže a uvolní pole slotů a pro každý index zaznamená samostatnou následující generaci (použije se podle indexu; nevytvořená část na konci se zachová až do obnovení daného indexu); klíče, které byly před resetem stále platné, ztratí platnost při prvním obnovení odpovídajícího indexu.

Po dosažení `GEN_MAX` se číslo generace posune zpět na 1, takže lze sloty neustále znovu používat a nedojde k úniku kvůli vyčerpání generací.

### Plochá tabulka slotů

`Slab<T>` ukládá hodnoty hustě podle indexů typu `u32`; volné indexy propojuje pomocí prázdných slotů. Uchopovače neobsahují číslo generace a bezpečnost jejich opětovného použití zajišťuje vlastní počítadlo odkazů vlastníka.

- `new`: vytvoří prázdnou tabulku.
- `insert` / `remove`: naváže vazbu na hodnotu a vrátí index nebo ji podle indexu získá; neplatný index vrátí `None`.
- `get` / `get_mut`: rozluští podle indexu živou hodnotu.
- `clear`: uvolní všechny hodnoty a vrátí sloty do seznamu volných.
- `len` / `is_empty` / `slot_cnt`: počet živých hodnot, zjištění prázdnosti a počet alokovaných slotů.

### Fronta odložených úloh

`DeferOwner` určuje vlastníka položky fronty: `Weak<T>` ztratí platnost po dosažení nulového počtu silných odkazů, `Rc<T>` zůstává vždy živý a `()` znamená, že se vlastníci nerozlišují; `is_alive` / `same_owner` slouží k odstraňování a vyprazdňování.

`DeferQueue<O, T>` ukládá `(vlastník, položka)` a pomocí `Cell<bool>` udržuje kopii stavu neprázdnosti, takže zjištění prázdnosti nevyžaduje půjčení fronty.

- `new`: vytvoří prázdnou frontu bez alokace.
- `push`: přidá položku pro daného vlastníka.
- `is_empty` / `len`: určí, zda je fronta prázdná, a počet jejích položek.
- `retain_other`: odstraní položky určeného vlastníka a zachová položky ostatních cyklů na stejném vlákně; používá se při zavírání cyklu.
- `drain_with`: celkově převezme frontu a pro každého živého vlastníka provede zpětné volání; v rámci zpětného volání lze znovu použít `push` a nové položky zůstanou pro další průchod.
- `take_all`: převezme všechny položky včetně těch, jejichž vlastník již není živý.

### Tabulka slabých háčků

`WeakHookList<T: ?Sized>` registruje háčky pomocí `Weak`, podporuje `Weak<dyn Trait>` a neprodlužuje životnost vlastníka; vyrovnávací buffer pro silné uchopovače se znovu používá mezi průchody a uvolní se pouze tehdy, když je seznam prázdný a jeho kapacita překračuje `IDLE_CAP` (8).

- `new`: vytvoří prázdnou tabulku bez alokace.
- `register` / `register_rc`: zaregistrují háček buď z `Weak<T>`, nebo z `&Rc<T>`.
- `is_empty` / `len`: určí počet registrací včetně již neplatných položek.
- `take_live` / `give_back`: Převeďte živé háčky do dočasné vyrovnávací paměti a po skončení zápůjčky je vraťte; volání zpět může mezi těmito dvěma kroky bezpečně znovu vstoupit do smyčky.
- `drain_with`: Interně dokončí převod, provedení i navrácení; během volání zpět není dovoleno opětovné vstoupení.
- `has_reclaim` (vyžaduje `T: ReclaimHook`): Zda některý živý háček stále drží paměť vhodnou k opětovnému získání, aby smyčka nečinnosti mohla rozhodnout, zda bude pokračovat v plánování získávání.
- `has_idle_capacity` / `reclaim_idle`: Hlásí a uvolňuje nadbytečnou kapacitu vyrovnávacích pamětí podle `IDLE_CAP`; `has_idle_capacity_with` a `reclaim_idle_with` přijímají vlastní prahovou hodnotu.
- `clear`: Odhazuje všechny háčky i vyrovnávací paměti.

### Klíče připravenosti

`ReadyKey` se skládá z `idx` a `r#gen`; `encode` / `decode` provádějí převod mezi 64bitovým slovem a klíčem a tvoří ABI sdílené mezi `udata` v epoll, `udata` v kqueue a dokončovacími klíči.

- `new`: Zabalí index slotu a generaci.
- `encode` / `decode`: Provádí převod mezi `u64` a klíčem; generace je umístěna ve vyšších 32 bitech.
- `GEN_MAX`: Horní mez generace (2³¹ − 1); po dosažení se generace přetočí na 1 a odesílání pokračuje, přičemž sloty se nevyřazují z provozu.
- `READY_PER_SEG`: Každá sekce obsahuje 64 slotů připravenosti, které slouží backendu při vlastním přiřazování polí slotů.

`SignalTable` uchovává sloty odběru signálů; `open` / `release` / `poll_next` / `clear_waker` jednotně používají 8bytevý `ReadyKey`; `release` při jediném vyhledání dokončí ověření a uvolnění, zatímco `poll_next` nejprve odešle signály z mezipaměti, poté chyby, nakonec zaregistruje probouzeč a vrátí `Pending`.

## Podrobnosti měření výkonu

${ ./bench/detail.md }
