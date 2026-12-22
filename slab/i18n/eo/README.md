# hio_slab

La malalt-memoria fonda tavolo de la rultempo de hio, kiu al la unukerna eventociklo provizas enmetatajn atendantekojn, paĝigite adminitajn vojeajn lukejojn, pretajn ŝlosilojn komuna al la randevento-fono, kaj signal-abonajn lukeajn tablaojn.

Kompleta-sistem-servoj tenas buferojn kaj platformajn strukturojn ĝis sia reveno, sed taskoj povas esti nuligitaj antaŭe; la planilo ankaŭ devas dreni vekilojn laŭ FIFO-ordo kaj lasi kernajn rand-eventojn (raportitajn nur unufoje) sur la uzanta flanko. Ĉiuj ĉi tiuj strukturoj apartenas nur al unu kerno kaj ne estas interdividataj.

## Presto-Meziado

${ ./bench.md }

## Kernaj trajtoj

- Invazia atendlisto: `LinkNode` okupas 16 bajtojn, lokata per antaŭaj kaj malantaŭaj indikiloj kaj fiksa devalo; la listo ne posedas la elementojn, kaj `DrainGuard` uzas sentinilon por rekure-sekura FIFO elverŝo – reenvokoj povas daŭre enlisti post la sentinilo.
- Envojaj lukoj: `InFlightSlot` estas ĝuste 64 bajtoj, `SlotCtx` situas je devalo 0, kaj la platforma kovranta strukturo povas direktigi la luko-adreson rekte al la kerno.
- Orfa ŝarĝaĵo: je nuligo, ŝarĝaĵoj kies grando ne superas 24 bajtojn kaj kies kongruo ne superas 8 bajtojn estas entegritaj; la restaj estas kastigitaj. Ambaŭ estas liberigitaj nur kiam la kompleto alvenas; destruo restas en la poseda krudo.
- Paĝigita planko: po paĝo 4 KB, enhavanta 64 lukejojn; `hio_trait::BitDir` enligas la unuan bitomapvorton, kaj ĉiu uzas unufoje `trailing_zeros` por trovi malplenajn paĝojn kaj malplenajn lukejojn.
- Adaptiva rekuperado: `PagedSlab::reclaim_idle` uzas `hio_trait::EwmaWatermark` por taksi la nombron de aktivaj lukejoj kaj eldonas nur paĝojn kun plene maskoj.
- Anti-ABA: dum paĝa rekuperado, `gen_floor` progresas laŭ la obvolv-regulo; novaj paĝoj komenciĝas de pli nova generaci-nombro, kaj malfrua kompleto ne trafos reuzitan lukejon.
- Generacia denta lukeja tablao: `GenSlab<T>` dense stokas valorojn per `entry_li`; liberaj indicoj estas ligataj kiel ligitaj listoj ene de la mem malplenaj lukejoj; por `u64` ŝarĝo, ĉiu lukejo okupas nur 16 bajtojn; O(1) analizo laŭ ŝlosilo. `iter` / `iter_mut` trairas kun ŝlosiloj; post atingi la supran limon de generacio, ĝi obvolvulas al 1; lukejoj ĉiam estas reuzeblaj; `reset` / `drain` konservas sendependan sekvan generacion por ĉiu indico, kaj la malnovaj ŝlosiloj perdas forton ĉe rekreio.
- Malla lukeja tablao: `Slab<T>` indikas per `u32` indico; valoroj estas stokataj kontin_ue; liberaj indicoj estas ligataj ene de la mem malplenaj lukejoj; enmeto reuzas la plej proksiman fortruvon; la tenilo ne portas generacion; ĝi estas lasita al la posedanto, jam protktita de referenca nombro; en stata stato neniu alokado.
- Malla hakloka tablao: `WeakHookList<T>` algradas mallajn haklokojn al reuzitaj fortaj tenila-buferoj; en stata ciklo neniu alokado; `take_live` / `give_back` permesas al rekvizoj ekzesti ekster pruntedono; `has_reclaim` permesas al libera ciklo juĝi ĉu ankoraŭ vekado estas necesa.
- Bufra restaŭra gardeto: `RawGuard` kaj ĉiuj typigitaj gardetoj estas en `hio_trait`; tokoj estas rekonstruitaj ĉe distrado aŭ eksplicita restaŭro; la lukeja tablao mem ne dependas de la implado de la bufra kontrato.
- Prokrasta labora vico: `DeferQueue<O, T>` uzas `RefCell` por konservi lokajn ekzekotaĵojn; se la tenilo estas distrita dum la ciklo estas pruntita, la liberiga laboro estas metata al la sekva rondo; drenado unue forprenas la tutan vicon, kaj rekvizoj povas rekurene enmeti.
- Pretaj ŝlosiloj: `ReadyKey` premas lukejan indicon kaj generacion en unu 64-bitan vordon; `encode` / `decode` estas la komuna ABI por epoll `udata`, kqueue `udata`, kaj kompletaj ŝlosiloj; `GEN_MAX` kaj `READY_PER_SEG` fiksas la supran limon de generacioj kaj la nombron da lukejoj por segmento.
- Signalaj lukeaj tabeloj: `SignalTable` reuzas lukejojn per 8-bajtaj `ReadyKey`; ĝi tenas lokajn arm-nombrojn laŭ signal-spezoj kaj kachas atendantajn signalojn, erarojn kaj vekilojn; libera elmeto bezonas nur unu serĉon.
- Portebla bazo: kompilata kiel `#![no_std]` + `alloc`; ekster `hio_trait` neniu verĝo, atomo, aŭ interkerna dividita tipo estas enkondata; nur Unix kaj Windows uzas platforman alokadon kaj virtualan memoran aldonon; sen-OS celoj revenas al la globa aldonisto.
- Paĝigita generacia objekta lukeja tablao: `PagedGenSlab<T>` uzas `[MaybeUninit<T>; 64]`, 64-bitan okupon-bitmapon `occ` kaj hierarkian bitmapon `hole` (`BitDir`) por stoki ajnan valoron `T`, forigante la `Option<T>` diskriminan koston; `reclaim_idle` kaj `PagedSlab` kune uzas la saman EWMA-limon; post subitaŝargo, paĝoj estas konservataj anstataŭ ol tuj repovuli.
- Kompiltempa disponejo: ŝlosilaj strukturoj estas fiksigitaj laŭ bajtgando kaj kongruo per `assert_size!` kaj `assert_align!`.

## Trajta Ŝlosiloj

- `std` (defaŭlte): nur transpasas `hio_trait/std`; la gastumanta kompila konduto ne ŝanĝiĝas.
- Post malsalti la defaŭtajn trajtojn, la kargo estas kompilata kiel `#![no_std]` + `alloc` kaj povas esti reuzata sur `target_os = "none"`; la platforma virtuala memoran aldonon degeneras al la globa aldonisto.

## Dosier-dispoziĝo

- `src/lib.rs`: modula elsendo; publikaj tipoj estas ĉiuj importataj de la krado-rako.
- `src/list.rs`: `LinkNode`, `IntrusiveList` kaj `DrainGuard`.
- `src/slot.rs`: 64-bajta `InFlightSlot`, kodo-ŝlosiloj kaj orfaŭ-kontekstoj.
- `src/paged.rs`: 4KB paĝoj, duaj niveloj de bitojaroj kaj paĝ-nivela repreno.
- `src/paged_gen.rs`: 64-lukeja `[MaybeUninit<T>; 64]` paĝigita generacia lukeja tablao `PagedGenSlab<T>` kaj `SlabKey`.
- `src/gen_slab.rs`: Generacia denta lukeja tablao `GenSlab<T>`.
- `src/slab.rs`: Malla lukeja tablao `Slab<T>` kun `u32` indika aliro.
- `src/defer.rs`: ĉi tiu kerno: prokrasta laborvico `DeferQueue` kaj posedanto-determino `DeferOwner`.
- `src/weak_hook.rs`: malforta hoktabelo `WeakHookList` kaj sojlo de libera kapacito `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` kaj `READY_PER_SEG`.
- `src/signal.rs`: signalabonfendtabelo `SignalTable` kaj sondezrezulto `SignalPoll`.
- `src/waker.rs`: unufenda vekilo `WakerSlot`, kiu per tute sekura `Cell<Option<Waker>>` ebligas al atendaj nodoj sur la stako anstataŭigi kaj repreni vekilojn ekster prunto.
- `src/weak_hook.rs`: `WeakHookList<T>` malforta hokregistro, subtenanta fortranĉadon, malplenigon kaj reakiron de libera kapacito.
- `examples/slab_basic.rs`: kompleta funkcianta demonstrado.

## Uzado kaj interajco

```rust
//! Ekzercas la bazajn konstruaĵojn de `hio_slab`: envasivan atendĉenon kaj paĝigitajn subvojo-fendojn.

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

/// La supra limo de enliniaj orfoj kies ŝarĝo superas 24 baitojn, kaj per `Rc` igi ĝin `!Send`.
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

/// Atendanto kiu enkorpigas ligitan nodon ĉe fiksa ofseto.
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

// SEKURECO: Dum la tuta vivociklo de `Waiter`, `node` restas ĉe tiu baita ofseto,
// kaj ĉiu ligita atendanto estas metita en fiksan `Box` kaj ne moviĝas.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Envasiva ĉeno: fiksaj atendantoj eniras ĉe la fino, kaj la gardistoj malplenigas laŭ la ordo de alveno,
  // dum destruktado forigas la sentinelon el la ĉeno.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SEKURECO: La enkestigitaj atendantoj restas fiksaj dum la tuta malpleniga periodo,
    // kaj estas ligataj al ĉi tiu ĉeno nur unufoje.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SEKURECO: La sentinelo restas fiksa dum la vivado de la gardisto, komence ne ligita,
  // kaj dum la destruktado de la gardisto la ĉeno ne estas pruntata.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SEKURECO: La forprenita atendanto restas posedata de `waiter_li`, kies vivociklo estas pli longa ol tiu de la buklo,
    // kaj ĝi restas fiksa.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Subvojo-fendoj: sendependa fendo montras `arm`; la paĝigita fendotabelo eldonas ŝlosilojn kun generacia protekto,
  // kaj reakiras tute liberajn paĝojn.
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

  // Forĵetita future transdonas ŝarĝon pli grandan ol la enlinia bufero. La fendo ĝin enpakas,
  // kaj liberigas ĝin nur kiam la kerna kompleto alvenas.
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

Plenan demonstradon vidu ĉe [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interaĵo

### Invazia listo

`LinkTarget` indikas la bajtan devalon `NODE_OFFSET` de la entegrita `LinkNode`; la valoro, kiam enlistita, devas konservi fiksan adreson – la demonstrado faras tion per `Box` plus pinglado.

`IntrusiveList<T>` ne posedas elementojn; ĝi nur re-skrivas nodo-indikilojn.

- `new` / `is_empty`: krei malplenan liston kaj testi malplenon.
- `push_back` / `push_front`: enlisti ĉe la malsupra aŭ supra fino; la vokanta asertas ke la celo estas fiksada kaj ne enlistita en alia listo.
- `peek_front`: Legas la celon ĉe la komenco de la ĉeno sen ĝin forpreni.
- `pop_front` / `pop_back`: ellisti kaj revenigi la celon.
- `remove`: konstanta-tempa forigo de specita celo; se ne enlistita, revenigi `false`.
- `detach_all`: konstanta-tempa preno de la tuta listo; la originala iĝas malplena.

`DrainGuard::new` metas sentinilon ĉe la list-fino; `pop_next` sekve revenigas elementojn antaŭ la sentinilo; je gard-detruo la sentinilo estas forigita. Dum la elverŝo, reenvokoj nur povas `push_back` aŭ `remove`; novaj elementoj falas post la sentinilo kaj ne plilongas la roton.

### Envojaj lukoj

`SlotState` estas `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` kaj `OrphanNotif`.

`InFlightSlot` estas fikse 64 bajtoj; stato kaj orfa-marksitelo estas premataj en la sama bajto.

- `new`: krei malplenan lukon kun specita kodo.
- `arm`: luko pasas de malplena al `Submitted`, registante operac-tipon kaj help-marksitelon.
- `register_waker` / `complete` / `complete_notif`: regi vekilon, apliki kompleton; du-faza operaco unue eniras `PendingNotif`, kaj la dua fazo vekas post kompleto.
- `take_result`: post kompleto, preni la rezulton-kodaĵon kaj la komplet-marksitelon.
- `abandon`: Kiam tasko estas forĵetata, ĝi transdonas la ŝarĝon; ŝarĝoj ne pli grandaj ol 24 bajtoj kaj kun alineo ne pli granda ol 8 bajtoj estas konservataj enlinie, la ceteraj estas enpakataj kaj malkonstruataj nur post alveno de la kompleto. Returnas `(ĉu tuj liberigebla, parkigita vekilo)`; la vekilo estas redonata al la vokanto por malkonstruado ekster la prunto.
- `abandon_keep_ctx`: Kiam la kerno ankoraŭ tenas la kontekstan kovran strukturon, ĝi ŝanĝas nur la staton kaj ne skribas la ŝarĝon; ankaŭ returnas `(ĉu tuj liberigebla, parkigita vekilo)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: legi staton, marksitelojn kaj kodon.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Akiras la krudan adreson de la kunteksto; `gen_raw` legas la generacion sen formi referencon.

`SlotCtx` estas 32-bajtia unio, kies ofseto 0 koincidas kun la fenda adreso. Skribado de la ŝarĝo, malkonstruado kaj la platforma kovra vidpunkto estas farataj interne de `InFlightSlot`.

- `is_inline`: Determinas, ĉu la ŝarĝo povas esti konservata enlinie.

`SlotKey` konsistas el `idx` kaj `r#gen`; `encode` / `decode` konvertas inter 64-bita vorto kaj ŝlosilo. `CompleteAction` estas `None`, `Wake` kaj `ReleaseSlot`.

### Paĝigita tabulo

`PagedSlab` administras 64 envojajn lukojn per 4KB paĝoj; `SLOT_PER_PAGE` estas la luko-nombro per paĝo; `Page` estas la paĝ-disponeja tipo, kompiltempa-afirmita kiel 4096 bajtoj kun kongruo 4096.

- `new` / `with_min_keep_page`: krei la tablon kaj fiksi la minimuman konservitan paĝonombraĵon.
- `alloc` / `free` / `free_take_waker`: Alozas jam
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: preni krudan indikilon, dividatan viden aŭ posedan viden laŭ ŝlosilo; malvalidaj ŝlosiloj revenigas `None`.
- `reclaim_idle`: akcepti monota nanosekundan horloĝon, eldoni plene malplenajn paĝojn laŭ EWMA-celo kaj revenigi la paĝonombraĵon.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`：Nombro de aktivaj fendoj, nombro de aktivaj paĝoj kaj la komenco de la kodoj por novaj paĝoj.

### Paĝigita generacia objekta fendo-tabulo

`PagedGenSlab<T>` uzas `[MaybeUninit<T>; 64]` kune kun la bitaro `occ`, la detrua gardilo de `Page::drop` kaj la hierarhia bitaro `hole` (`BitDir`) por administri ajnan objekton `T`, kaj aŭtomate liberigas tute malplenajn paĝojn dum paĝnivela reakiro.

- `new`：Kreas malplenan tabulon.
- `insert` / `try_insert_with`: asignas ingon kaj generas generacian protektan ŝlosilon `SlabKey`; la lasta subtenas, dum konstruado, ligi eksterajn resursojn laŭ antaŭfiksita ŝlosilo kaj senlike restarigi ĉe malsukceso.
- `remove` / `get` / `get_mut`: post kontrolo de la generacio laŭ la ŝlosilo, forigas aŭ prunteprenas la valoron; ŝlosiloj de malnova generacio redonas `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: laŭ la EWMA-nivelo liberigas plene malplenajn paĝojn superantajn la glatan bezonon, kaj laŭ la ĉirkaŭvolva regulo antaŭenigas `gen_floor` por malhelpi ABA; la lasta krome sciigas al la alvokanto la indeksojn de la redonitaj paĝoj.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: trairas vivajn valorojn, demandas la grandecon kaj la nombron de subaj paĝoj.

### Generacia densa ingotabelo

`GenSlab<T>` dense konservas valorojn laŭ indekso, la liberaj indeksoj estas enĉenigitaj en la malplenan ingon mem, kaj serĉo faras nur unu kontrolon de la supra limo de la generacia kodo kaj unu statan komparon.

- `new` / `with_gen` / `with_gen_max`: kreas tabelon; eblas agordi la generacian suban limon aŭ la ĉirkaŭvolvan supran limon por novaj ingoj; se la suba aŭ supra limo ne estas en `1..=GEN_MAX`, aŭ se la suba limo superas la supran, okazas panic ĉe la alvokloko, kaj konstantaj alvokoj eraras en kompila tempo.
- `insert` / `remove`: enigas kaj redonas valoron kaj ŝlosilon, aŭ reprenas valoron laŭ ŝlosilo; se la generacia kodo de la ŝlosilo ne kongruas, `remove` redonas `None`.
- `get` / `get_mut` / `contains`: laŭ ŝlosilo solvas al viva valoro; eksvalidiĝintaj ŝlosiloj kaj indeksoj ekster la tabelo ambaŭ redonas `None`.
- `iter` / `iter_mut`: trairas vivajn valorojn kun iliaj ŝlosiloj.
- `len` / `is_empty` / `slot_cnt`: nombro de vivaj valoroj, malplena kontrolo kaj nombro de asignitaj ingoj.
- `reset` / `drain`: malplenigas kaj liberigas la ingan aron, samtempe registrante sendependan sekvan generacion por ĉiu indekso (uzatan laŭ indekso; la nerekonstruita vosto restas ĝis rekonstruo de tiu indekso); ŝlosiloj ankoraŭ validaj antaŭ la restarigo malvalidiĝas ĉe la unua rekonstruo de la koncerna indekso.

La generacia kodo ĉirkaŭvolviĝas al 1 post atingi `GEN_MAX`; ingoj ĉiam restas reuzeblaj kaj neniam likas pro elĉerpiĝo de generacioj.

### Ebena ingotabelo

`Slab<T>` dense konservas valorojn laŭ `u32`-indekso, kaj la liberaj indeksoj estas enĉenigitaj en la malplenan ingon mem; la tenilo ne portas generacian kodon, kaj la propra referenca kalkulado de la posedanto garantias sekuran reuzon.

- `new`: kreas malplenan tabelon.
- `insert` / `remove`: ligas valoron kaj redonas indekson, aŭ reprenas valoron laŭ indekso; nevalidaj indeksoj redonas `None`.
- `get` / `get_mut`: laŭ indekso solvas al viva valoro.
- `clear`: liberigas ĉiujn valorojn kaj redonas la ingojn al la libera tabelo.
- `len` / `is_empty` / `slot_cnt`: nombro de vivaj valoroj, malplena kontrolo kaj nombro de asignitaj ingoj.

### Prokrasta laborvico

`DeferOwner` determinas la posedanton al kiu apartenas vicero: `Weak<T>` malvalidiĝas post kiam la forta kalkulo fariĝas nulo, `Rc<T>` ĉiam restas viva, `()` signifas ne distingi posedanton; `is_alive` / `same_owner` utilas por eltondado kaj malplenigo.

`DeferQueue<O, T>` konservas `(posedanto, ero)`, spegulas la ne-malplenan staton per `Cell<bool>`, kaj la malplena kontrolo ne prunteprenas la vicon.

- `new`: kreas neasignantan malplenan vicon.
- `push`: aldonas eron por la specifita posedanto.
- `is_empty` / `len`: ĉu la vico estas malplena kaj la efektiva nombro de eroj.
- `retain_other`: forĵetas erojn de la specifita posedanto, konservas erojn de aliaj bukloj sur la sama fadeno, por uzo ĉe fermo de buklo.
- `drain_with`: elprenas la tutan vicon kaj plenumas la retrovokon eron post ero por la vivaj posedantoj; ene de la retrovoko eblas denove `push`, kaj la novaj eroj restas por la sekva rondo.
- `take_all`: forprenas ĉiujn erojn (inkluzive tiujn, kies posedanto jam malvalidiĝis).

### Tabelo de malfortaj hokoj

`WeakHookList<T: ?Sized>` registras hokojn per `Weak`, subtenas `Weak<dyn Trait>` kaj ne plilongigas la vivon de la posedanto; la bufro de fortaj teniloj estas reuzata trans rondoj kaj liberiĝas nur kiam la listo estas malplena kaj la kapacito superas `IDLE_CAP` (8).

- `new`: kreas neasignantan malplenan tabelon.
- `register` / `register_rc`: registras respektive el `Weak<T>` aŭ `&Rc<T>`.
- `is_empty` / `len`: nombro de registraĵoj, inkluzive de malvalidiĝintaj eroj.
- `take_live` / `give_back`：Enpromocigas vivantajn hokojn en provizoran buferon kaj redonas ilin post la fino de la prunto; la revenvokilo povas sekure re-eniri la ciklon inter ĉi tiuj du paŝoj.
- `drain_with`：Interne finas la enpromocigon, plenumon kaj redonon; dum la revenvokilo oni ne rajtas re-eniri.
- `has_reclaim`（postulas `T: ReclaimHook`）：Iu ajn viva hoko ankoraŭ tenas reaktivan memoron, por ke la senokupa ciklo decidu, ĉu plu aranĝi reaktigon.
- `has_idle_capacity` / `reclaim_idle`：Laŭ `IDLE_CAP` raportas kaj liberigas la superfluan buferon; `has_idle_capacity_with` kaj `reclaim_idle_with` akceptas proprajn sojlojn.
- `clear`：Forĵetas ĉiujn hokojn kaj buferojn.

### Pretaj ŝlosiloj

`ReadyKey` konsistas el `idx` kaj `r#gen`; `encode` / `decode` konvertas inter 64-bita vorto kaj ŝlosilo, kaj formas la ABI komunan por la `udata` de epoll, la `udata` de kqueue kaj la kompletiga ŝlosilo.

- `new`：Pakis la fendo-indicon kaj la kodon.
- `encode` / `decode`：Konvertas inter `u64` kaj ŝlosilo; la kodo metas en la supraj 32 bitoj.
- `GEN_MAX`：La supra limo de la kodo (2³¹ − 1); post atingi ĝin, la kodo revolviĝas al 1 por plu liveri; la fendo ne retiriĝas.
- `READY_PER_SEG`：64 pretaj fendoj por segmento, por uzo de la malantaŭa parto kiam ĝi mem asignas la fendo-aron.

`SignalTable` konservas la fendojn por signalsubskriboj; `open` / `release` / `poll_next` / `clear_waker` ĉiuj uzas 8-bitan `ReadyKey`; `release` per unufoja serĉo faras kontrolon kaj liberigon; `poll_next` unue liveras la kaŝmemoritajn signalojn, poste la erarojn, kaj fine registras la vekilon kaj returnas `Pending`.

## Detaloj de rendimentaj mezuradoj

${ ./bench/detail.md }
