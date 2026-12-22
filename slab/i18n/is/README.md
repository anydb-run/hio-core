# hio_slab

Lágminnisgrunnur hio-runnans, veitir einkjarna atburðalópi innbyggða biðkeðju, síðuskiptar slóðir á ferðinni, sameiginlega tilbúnarlykla fyrir jaðarbakhliða og slóðaskrá fyrir merkjapáskrift.

Fullgerðar kerfisfyrirspurnir halda búferlum og pallbyggingum í eigu sinni fram á afturköllun, en verkefnið getur þegar verið aflýst; stýringarkerfið þarf einnig að tæma vaktara í raðaðri FIFO-röð og

## Staðbótarmælingar

${ ./bench.md }

## Helstu eiginleikar

- Árígandi biðlisti: `LinkNode` er 16 bæti og staðsett með fram- og bakvísumpöttum og föstum hliðrun; listinn á ekki stökin, `DrainGuard` notar varðstak til að tryggja endurkvæmniörugga FIFO-tæmingu og svarföll geta haldið áfram að biðraða stökum á eftir varðstakinum.
- Raufar fyrir aðgerðir í gangi: `InFlightSlot` er nákvæmlega 64 bæti, `SlotCtx` er við hliðrun 0 og yfirbyggingargerð vettvangsins getur afhent kjarnanum vistfang raufarinnar beint.
- Yfirgefin nyttihald: við niðurlag eru nyttihald sem eru að mestu 24 bæti og hafa að mestu 8 bæta jöfnun geymd beint í raufinni, en önnur nyttihald eru kassuð; báðar gerðirnar eru fyrst frelsaðar þegar fullnaður kemur og eyðifallið keyrist áfram á eigandakjarnanum.
- Blöðunarflökur: 4 KB á hverja síðu, rýmast 64 sleitum, `hio_trait::BitDir` felur inn fyrsta bitamynstriorð í sjálfa síðuna, og einn `trailing_zeros` gerð fundur töma síðu og töma sleitu.
- Sjálfvirk heimta: `PagedSlab::reclaim_idle` notar `hio_trait::EwmaWatermark` til að meta fjölda virkra sleita og sleppur aðeins síðum með fullum masónni.
- Vörn gegn ABA: við heimtun síðna er `gen_floor` dregið áfram samkvæmt snúningur, nýjar síður byrja á uppförðum flokkanúmeri og seint fullkomið ferli skilar ekki endurnýjuðri sleitu.
- Flokkatæð slöðvotafli: `GenSlab<T>` notar `entry_li` til þéttar geymslu, lausar vísir mynda tenglistu í sjálfum tómu sleitunum, við `u64` hlut berar hver slita aðeins 16 bæti; lykilvinnsla O(1). `iter` / `iter_mut` gæslur með lykli; þegar flokkunúmerið nær takmarki, snýr aftur á 1, slita er alltaf endurnýjanleg, `reset` / `drain` heldur sérstakri næsta flokksfærslu fyrir hvern vísuna, og eldri lyklar ógilda við endurgerð.
- Flatur slöðvotafli: `Slab<T>` notar `u32` vísunum, gildum geymdum samfellt, lausar vísir mynda tenglistu í sjálfum tómu sleitunum, innsetning notar nánustu hola; haldstæla án flokkataknar, sýnd út til eiganda með vísnúmeratölu vörðun, engin úthlutun í jafnvægisástandi.
- Veiki hreppafloki: `WeakHookList<T>` hækkar veika hreppi í endurnýttan sterkan haldstæla búsvæði, engin úthlutun í jafnvægisbla; `take_live` / `give_back` leyfir afturköllum að keyra utan ól, `has_reclaim` gefur lausuhleiðinni til að ákvarða hvort vakin sé ennþá þörf.
- Búsvæðisheimtgvörðun: `RawGuard` og tæktaðir vörðar liggja í `hio_trait`, endurbyggir leturgerð við yfirfærslu eða skýrri afturvinningu; slöðvotaflið sjálft hagar ekki að búsvæðisstefnu.
- Biðandi vinnuqó: `DeferQueue<O, T>` notar `RefCell` til að geyma íbúðarvinnslufærslur, haldstæla sem endurkastar meðan hleifin er óluð er raðað til næsta hleips; hreinsun tekur fyrst allan qón, afturkall getur endurgengist í qó.
- Tjænnulykilur: `ReadyKey` þjappar slöðvotavísu og flokkanúmeri í eitt 64-bita orð, `encode` / `decode` er sameiginlegt ABI fyrir epoll `udata`, kqueue `udata` og fullkomin lykilur; `GEN_MAX` og `READY_PER_SEG` festar hámarksflokktölur og slöðvotagjöf á hverju stykki.
- Merkisjöfnur: `SignalTable` notar 8-bita `ReadyKey` til að endurnýta slöðvotur, heldur íbúðararm-tölu eftir merkistegund og geymir biðandi merki, villur og vekjarafærslur; heimta krefst aðeins efningsleit.
- Fluttnýtanlegur grundvöllur: byggt með `#![no_std]` + `alloc`, innleiðir engin læs, atómgildi eða krosskerfisdeildu gerðir utan `hio_trait`; aðeins Unix og Windows nota kerfisúthlutun og skýrminnisstaðfesta, án stýrikerfismarkmiðar fer til heildsúthlutara.
- Blöðunarþétt flokkatæð slöðvotafli: `PagedGenSlab<T>` notar `[MaybeUninit<T>; 64]`, 64-bita upptökubitamynstri `occ` og lagskipt bitamynstri `hole` (`BitDir`) til að geyma hvaða gildi `T` sem er, sparar `Option<T>` greiningarkostnað; `reclaim_idle` deilar EWMA þröskuld við `PagedSlab`, varðveitir síðum eftir stökkbylgju í stað þess að hlaða og losa áfram hleifum.
- Minnisskipulag við þýðingu: `assert_size!` og `assert_align!` festa bætastærð og jöfnun mikilvægra gerða.

## Eiginleikagating

- `std` (sjálfgefið): endursendar aðeins `hio_trait/std`, engin breyting á byggileið.
- Eftir að sjálfgefnir eiginleikar eru hreinsaðir, er crate byggt með `#![no_std]` + `alloc`, getur notað í `target_os = "none"`; kerfisvirtual minnisstaðfesta degradar til heildsúthlutara.

## Skjalaskipulag

- `src/lib.rs`: einingaútflutningar; allar opinberar gerðir eru fluttar inn frá rót cratesins.
- `src/list.rs`: `LinkNode`, `IntrusiveList` og `DrainGuard`.
- `src/slot.rs`: 64 bæta `InFlightSlot`, kynslóðarlykill og samhengi yfirgefinna nyttihalda.
- `src/paged.rs`: 4KB síður, tveggja stiga bitakort og endurheimt á síðustigi.
- `src/paged_gen.rs`: 64 slöðva `[MaybeUninit<T>; 64]` blöðunarþétt flokkatæð slöðvotafli `PagedGenSlab<T>` og `SlabKey`.
- `src/gen_slab.rs`: Flokkatæð slöðvotafli `GenSlab<T>`.
- `src/slab.rs`: Flatur slöðvotafli `Slab<T>` með `u32` vísunum.
- `src/defer.rs`: Íbúðarbiðandi vinnuqó `DeferQueue` og eigandaleið `DeferOwner`.
- `src/weak_hook.rs`: Veiki hreppafloki `WeakHookList` og lausuhraða takmörk `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` og `READY_PER_SEG`.
- `src/signal.rs`: Merkisjöfnun `SignalTable` og spurningsútkoma `SignalPoll`.
- `src/waker.rs`: Einingavækjari `WakerSlot`, með hreinum öruggum `Cell<Option<Waker>>` til að skipta út og sækja vekjarafærslu utan ól fyrir staðbundin bíðunóðum.
- `src/weak_hook.rs`: `WeakHookList<T>` veiki hreppakrá, styður fjarlægingu, hreinsun og lausuhraða heimtun.
- `examples/slab_basic.rs`: fullkomin keyranleg kynning.

## Notkun og viðmót

```rust
//! Tæki `hio_slab` grundvöll: innvænt bíðunarkölu og blöðun íbúðarslöðva.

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

/// Takmörk innfellds fæðingargestar fyrir hlut berar yfir 24 bæti, og gerir `!Send` með `Rc`.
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

/// Bíðandi með fastri fjarlægð tenginóða.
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

// ÖRUGGLEIÐ: `Waiter` heldur `node` fastri bytufjarlægð allan líftíma sinn,
// og hver tengdur bíðandi er í fasta `Box` og ferðast ekki.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Innvænt kölu: fastir bíðandi taka við aftur í hlaup, vörður hreinsar í FIFU röð,
  // yfirfærslu fjarlægir vísandann af kölu.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // ÖRUGGLEIÐ: Þekktur bíðandi heldur fastri allan hreinsunartíma,
    // og er tengdur í sögu aðeins einu sinni.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // ÖRUGGLEIÐ: Vísandinn heldur fastri á meðan vörður lifir, upphafstengd ekki,
  // og hlaup er ekki óluð við yfirfærslu vörðar.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // ÖRUGGLEIÐ: Útpressaður bíðandi er enn í `waiter_li` með líftíma lengri en hlaup,
    // og heldur honum fasta.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Íbúðarslöðva: Stöðbúðin slita sýnir `arm`; blöðunarflökur úthlutar með flokkavörðunarlykilum,
  // og heimir fullkomlega lausar síður.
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

  // Hendað future skiptir af hleðslu stærri en inntiðubúferið. Slóðin kassapakkar hana,
  // Aðeins fræslóð þegar kjarni klárar störfun.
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

Sjá ítarlega kynningu í [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Viðmót

### Árígandi listi

`LinkTarget` tilgreinir bætahliðrun `NODE_OFFSET` fyrir innbyggða `LinkNode`; þegar gildi hefur verið sett í listann verður það að halda föstu vistfangi, sem kynningin tryggir með `Box` og pin-festingu.

`IntrusiveList<T>` á ekki stökin, heldur breytir aðeins vísum hnúta.

- `new` / `is_empty`: búa til auðan lista og athuga hvort hann sé auður.
- `push_back` / `push_front`: setja stak aftast eða fremst í listann; kallandi tryggir að áfangastakið sé fast og ekki tengt við annan lista.
- `peek_front`: Les fyrsta hleðslu í keðju án þess að losa hana.
- `pop_front` / `pop_back`: taka stak úr listanum og skila áfangastakinu.
- `remove`: fjarlægja tilgreint áfangastak á föstum tíma; skilar `false` ef það er ekki í listanum.
- `detach_all`: taka allan listann á föstum tíma; upprunalegi listinn er tæmdur.

`DrainGuard::new` festir varðstak aftast á listann og `pop_next` skilar í röð stökum fyrir framan varðstakið; varðstakið er fjarlægt þegar vörðinum er eytt. Meðan á tæmingu stendur mega svarföll aðeins nota `push_back` eða `remove`; ný stök lenda á eftir varðstakinum og lengja ekki núverandi umferð.

### Raufar fyrir aðgerðir í gangi

`SlotState` er `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` og `OrphanNotif`.

`InFlightSlot` er alltaf 64 bæti og stöðu- og yfirgefinsmerki eru pressuð saman í sama bæti.

- `new`: búa til auða rauf með tilgreindri kynslóð.
- `arm`: raufin fer úr `Free` yfir í `Submitted` og tegund aðgerðar og aukamerki eru skráð.
- `register_waker` / `complete` / `complete_notif`: skrá vekjara og beita fullnaði; tvíþætt aðgerð fer fyrst í `PendingNotif` og við fullnað seinni áfanga er vakið.
- `take_result`: sækja niðurstöðukóða og fullnaðarmerki eftir fullnað.
- `abandon`: Flytur hleðslu yfir þegar verkefni er hentið; hleðslur sem eru 24 bíta eða færri með jöfnun 8 bíta eða minni geymast inntiðum, afgangurinn er kassapakkaður og niðurbrotið aðeins þegar kjarni klárar. Skilar `(fræslóð strax, stilltur vekjari)`, vekjarinn er skilað til kallanda til niðurbrots utan útláns.
- `abandon_keep_ctx`: Þegar kjarni heldur enn yfirskriftum samhengis er aðeins stöðu breytt án þess að skrifa hleðslu; skilar einnig `(fræslóð strax, stilltur vekjari)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lesa stöðu, merki og kynslóð.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Fæst frumtekinn slóð samhengis; `gen_raw` les kynslóð án þess að mynda vísun.

`SlotCtx` er 32-bítas sameining, fjarlægð 0 leggur sig á slóð slóðarinnar. Að skrifa hleðslu, niðurbrot og plattforms yfirskriftamynd eru alltaf gerð innan `InFlightSlot`.

- `is_inline`: Metur hvort hleðsla geti geymast inntiðum.

`SlotKey` samanstendur af `idx` og `r#gen` og `encode` / `decode` umbreyta á milli 64-bita orðs og lykils. `CompleteAction` er `None`, `Wake` og `ReleaseSlot`.

### Síðuborð

`PagedSlab` stýrir 64 raufum fyrir aðgerðir í gangi með 4KB síðum, `SLOT_PER_PAGE` er fjöldi raufa á hverri síðu og `Page` er gerð síðuskipulags. Fullyrðingar við þýðingu staðfesta 4096 bæta stærð og 4096 bæta jöfnun.

- `new` / `with_min_keep_page`: búa til töflu og stilla lágmarksfjölda síðna sem halda á.
- `alloc` / `free` / `free_take_waker`: Uppegfjað hlaðna slóð og skilar lykli, eða fræslykilum með lykli; afbrotaleiðan notar `free_take_waker` til að ná stilltum vekjara, niðurbrotið utan útláns. Eftir fræslóð velta kynslóðin áfram og slóðin kemur alltaf aftur í frjálst bitamynstur.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: sækja hráan vísir, sameiginlega sýn eða einkaréttarsýn eftir lykli; úreltur lykill skilar `None`.
- `reclaim_idle`: tekur á móti einhliða nanósekúnduklukku, gefur upp alveg auðar síður samkvæmt EWMA-markmiði og skilar fjölda síðna.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Fjöldi virkra slóða, fjöldi virkra blaða og upphafspunktur kynslóðar nýja blaðs.

### Blaðuð kynslóðavöru-slódatali

`PagedGenSlab<T>` stjórnar valfrjálsri vöru `T` með `[MaybeUninit<T>; 64]` ásamt bitamynstri `occ`, `Page::drop` niðurbrotsvörðum og stigbundu bitamynstri `hole` (`BitDir`), og fræslykilum sjálfvirkt fulltömmu blöð með blaðsstigs endurgreiningu.

- `new`: Mynda tómt tali.
- `insert` / `try_insert_with`: Uppegfjað slóð og býr til kynslóðarvaralykil `SlabKey`; seinna styður að tengja ytri auðlignir við fyrirframsettan lykil við myndun og afturkalla án þreuta við mistök.
- `remove` / `get` / `get_mut`: Eftir kynslóðarathrif með lykli, fjarlægir eða lánar gildi; gömul kynslóðarlyklar skila `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: Fræslykilum fulltömmu blöð sem fara yfir jafnaða eftirspurn miðað við EWMA vöku, veldur `gen_floor` áfram eftir veltureglu til að koma í veg fyrir ABA, seinna tilkynnt kallanda afturkomna blaðasniði.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Fer yfir virk gildi, spyrst stærðar og blaðafjölda undir.

### Kynslóðatætt slódatali

`GenSlab<T>` geymir gildi tætt eftir vísun, frjálsar vísunir eru tengdar inn í tóma slóð sjálfri, leitar gerir aðeins einn kynslóðarmarkmiðsathurð og einn stöðuhjónaskipti.

- `new` / `with_gen` / `with_gen_max`: Mynda tölina, mætti stilla kynslóðarsperra eða veltuöfund fyrir nýjar slóðir; panikar við kallstað ef sperra eða öfund er ekki innan `1..=GEN_MAX`, eða ef sperra er hærri en öfund; fasti kallar gefa villu við safnan.
- `insert` / `remove`: Setja inn skilar gildi og lykli, eða ná gildi með lykli; þegar kynslóðarlykill passar ekki skilar `remove` `None`.
- `get` / `get_mut` / `contains`: Leysta í virkt gildi með lykli; útrúnaðir lyklar og vísunir utan tölu skila báðir `None`.
- `iter` / `iter_mut`: Fer yfir virk gildi með lyklum.
- `len` / `is_empty` / `slot_cnt`: Fjöldi virkra gilda, tomniðskost og fjöldi uppgöfstra slóða.
- `reset` / `drain`: Tjappa og fræslóða slódaröð, og skrá óháa næstu kynslóð fyrir hvern vísun (tekinn eftir vísun, óendurbyggðir endar geymast þar til vísunin er endurbyggð), lyklar sem voru gildir áður en endurstilling gerðist verða ógildir þegar samsvarandi vísun er fyrst endurbyggð.

Þegar kynslóð nær `GEN_MAX` veltur hún í 1, slóðir eru alltaf endurnútjanlegar og leka ekki vegna kynslóðataps.

### Flöt slódatali

`Slab<T>` geymir gildi tætt eftir `u32` vísun, frjálsar vísunir eru tengdar inn í tóma slóð sjálfri; haldar eiga enga kynslóð, vísunartölunúmer eigandans tryggir örugga endurnýtingu.

- `new`: Mynda tómt tali.
- `insert` / `remove`: Tengja gildi og skila vísun, eða ná gildi; ógild vísun skila `None`.
- `get` / `get_mut`: Leysta í virkt gildi eftir vísun.
- `clear`: Fræslóða öll gildi og skila slóðum aftur í frjálslista.
- `len` / `is_empty` / `slot_cnt`: Fjöldi virkra gilda, tomniðskost og fjöldi uppgöfstra slóða.

### Spörun starfsrað

`DeferOwner` dæmir hver eigandi raðstak hefur: `Weak<T>` verður ógilt þegar sterkt tal verður núll, `Rc<T>` er alltaf lifandi, `()` táknar enga eigandaskil; `is_alive` / `same_owner` eru til þess að grasa og tæma.

`DeferQueue<O, T>` geymir `(eigandi, hlut)`, speglar ó-tomnið með `Cell<bool>`, tomniðskost lánar ekki raðina.

- `new`: Mynda tóma rað án eyðslu.
- `push`: Bæta við hluti fyrir tiltekinn eiganda.
- `is_empty` / `len`: Hvort raðin sé tóm og raunhæfur fjöldi hluta.
- `retain_other`: Fjarlægja hluti tiltekins eiganda, halda hlutum úr öðrum hringum á sama þráð, til notkunar þegar hringur lokar.
- `drain_with`: Tekja raðina í heild, keyra endurkall fyrir hvern hlut lifandi eiganda; innan endurkalls má kalla `push` aftur, nýir hlutar spyrja til næsta hringar.
- `take_all`: Takna alla hluti (eftir hafa þá sem eigandi varð ógildur).

### Veikur hákur tal

`WeakHookList<T: ?Sized>` skráir haka með `Weak`, styður `Weak<dyn Trait>`, eykur ekki ævi eiganda; sterkt haldarbúferið er endurnútt í gegnum hringi, fræslóð aðeins þegar listi er tómur og rúmmál fer yfir `IDLE_CAP` (8).

- `new`: Mynda tómt tali án eyðslu.
- `register` / `register_rc`: Skráða úr `Weak<T>` eða `&Rc<T>` að skiptu.
- `is_empty` / `len`: Fjöldi skráðra, eftir hafa þá sem voru ógildir.
- `take_live` / `give_back`: Flýtur lifandi krókum yfir í tímabundna millibúð og skilar þeim eftir lánlok; afturkall getur örugglega farið aftur inn í lykkjuna á milli þessara tveggja skrefa.
- `drain_with`: Framkvæmir flutning, úrvinnslu og skilning innanhúss; endurneyting er ekki leyfð meðan afturkall er í gangi.
- `has_reclaim` (krefst `T: ReclaimHook`): Sýnir fram á að einhver lifandi krókur heldur enn endurheimtanlegu minni; auðveldar tómstundalykkjunni að ákvarða hvort hún ætti að hal áfram að skipuleggja endurheimt.
- `has_idle_capacity` / `reclaim_idle`: Tilkynnar og losar auka-millibúðir samkvæmt `IDLE_CAP`; `has_idle_capacity_with` og `reclaim_idle_with` gilda með eigin tölumörk.
- `clear`: Fellar niður alla króka og millibúðir.

### Klárlykill

`ReadyKey` samanstendur af `idx` og `r#gen`; `encode` / `decode` umbreyta milli 64-bita orðs og lykla og mynda sameiginlegt ABI fyrir `udata` í epoll, `udata` í kqueue og klárlykil.

- `new`: Pakkar rásarvísi og kynmerki.
- `encode` / `decode`: Umbreyta milli `u64` og lykla; kynmerkið er sett í hærri 32 bitana.
- `GEN_MAX`: Hámark kynmerks (2³¹ − 1); þegar það er náð rúllar það aftur í 1 og afhending heldur á, rásin er ekki endurrakin.
- `READY_PER_SEG`: 64 klárarásir á hverjum kafla, notaðir þegar bakendur úthluta rásarröðum sjálfir.

`SignalTable` geymir rásir fyrir áskrift merkinga; `open` / `release` / `poll_next` / `clear_waker` nota allar 8-bita `ReadyKey`; `release` staðfestir og losar í einu leitaskrefi, `poll_next` afhendir fyrst geymdar merkingar, síðan villur, skráir síðan vökvarann og skilar `Pending`.

## Yfirlit af afkastamælingum

${ ./bench/detail.md }
