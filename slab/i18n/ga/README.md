# hio_slab

Leabharlainn bhonn íseamhchuimhneach don rith hio, ag soláthar do lúb eachtraí aon-chroí: slabhraí fanacht iontréabhacha, sleatain in-chuardach faoi riail eitleach, eochracha réidh a roinntear le cúl-phlú eann, agus táblaí sleataí clárú comharthaí.

Coinníonn gairithe cóimheiteacha an chórais na mbuffairí agus na struchtúir chláir go dtí a n-abhairt, ach d'fhéadfadh an tasc a chealaíú ar dtús; caithfidh an t-eagruthóir na cuairteoirí a dhraen i gcláir chead-tuaithe cead-amach, agus earráidí eann nach n-aithníonn an croí ach uair amháin a fhágáil ar thaobh an úsáideora. Níl na struchtúir seo ach ag croí amháin, ní roinntear iad tras-léinn.

## Measúnú Feidhmíochta

${ ./bench.md }

## Príomhghnéithe

- Slabhra feithimh ionrach: `LinkNode` 16 bheart, suite le pointeoirí roimhe agus ina dhiaidh agus fritháireamh seasta; ní shealbhaíonn an liosta nasctha na heilimintí, úsáideann `DrainGuard` faire chun folmhú FIFO atá sábháilte ó athiontráil a chur i bhfeidhm, agus is féidir le haisghairm leanúint de bheith ag cur sa scuaine i ndiaidh an fhaire.
- Slota i bhfeidhm: `InFlightSlot` 64 bheart go díreach, tá `SlotCtx` ag fritháireamh 0, agus is féidir le struchtúr forleagain ardáin seoladh an tslota a thabhairt go díreach don eithne.
- Pálasta dílleachta: ag cealú, stóráiltear go hinlíne pálastaí nach sáraíonn 24 bheart agus nach sáraíonn a n-ailíniú 8 mbeart; cuirtear an chuid eile de na pálastaí i mboscaí; ní scaoiltear ceachtar acu ach nuair a thagann an comhlánú, agus fanann an scrios ar an gcroí úinéara.
- Eitleach: 4KB in aghaidh an eitleach, 64 sleat in aghaidh an eitleach, `hio_trait::BitDir` ag cur an chéad fhocail bhítma in aonchineál, gach ceann ag úsáid `trailing_zeros` uair amháin chun eitleach in-gháirde agus sleat in-gháirde a aimsiú.
- Aisghabháil oiriúnach: `PagedSlab::reclaim_idle` ag úsáid `hio_trait::EwmaWatermark` chun líon na sleataí gníomhacha a mheas, ag scaoileadh eitleach a bhfuil an sluaigh lán aige amháin.
- Cosaint in aghaidh ABA: nuair a dhéantar eitleach a aisghabháil, bogtar `gen_floor` de réir rialacha cuaimhrithe, tosaíonn eitleach nua ó ghlúin níos nuaithe, ní bhuailfidh tascú moillithe sleat athúsáidte.
- Tábla sleataí dlúathghiniúna: `GenSlab<T>` ag stóráil luachanna go dlúthach le `entry_li`, innéacsaí in-gháirde ceangailte le sleataí in-gháirde féin mar shlábhra, 16 bhyte amháin in aghaidh an sleataí do iolraí `u64`; parsáil O(1) in aghaidh na heochrach. `iter` / `iter_mut` ag trasghaird le heochracha; nuair a shroicheann an glúin an t-uasphointe, cuaimhritheann sí go 1, is féidir sleataí a athúsáidh go buan, coimeádann `reset` / `drain` an chéad ghlúin chun gach innéacais, agus nuair a athchuirtear, ní bhíonn na heochracha sin ann a thuilleadh.
- Tábla sleataí cothrom: `Slab<T>` ag úsáid `u32` d'innéacsú, luachanna comhlaghtha, innéacsaí in-gháirde ceangailte le sleataí in-gháirde féin, athúsáid an tseanbhonna is faide le hionadaíocht; gan glúin ar na lámha, tugtar iad le haghaidh úsáide ag clárthóir a bhfuil cosaint aitheanta aige, gan alocáil sa chomhcheann.
- Tábla hoc lag: `WeakHookList<T>` ag ardú hoc lag go buffair lámh láimhe athúsáidte, gan alocáil i gcuile staibíl; ligeann `take_live` / `give_back` don ghoist a rith seachas an iarbhre, ligeann `has_reclaim` don chuile in-gháirde a bheith ar aithint, áfach, á chur ar ceal.
- Cosantóir aiseachtú buffair: `RawGuard` agus gach cosantóir cumhachta i `hio_trait`, ag athchur na gcluichí ag nochtadh nó ag athchur dearachtach; ní bhraitheann an tábla sleataí féin ar chriomhainreach an chomhchomhair buffair.
- Cuairt obair mhoillithe: `DeferQueue<O, T>` ag úsáid `RefCell` chun eintreacha a dhéanann an gcroí féin a shábháil, nuair a n-éiríonn an lámh ag briseadh nuair a bhfuil an lúb in-gháirde, cuirtear obair saoradh ar an gcuile seo chugainn; déanann séanú an chuairt a ghlacadh iomlán, agus is féidir le goistí ath-iontrála a chur ar an gcuile.
- Eochair réidh: `ReadyKey` ag cabhrú innéacs sleata agus glúin isteach i nglór 64-bhite, `encode` / `decode` an comhpháirt ABI a roinneann `udata` epoll, `udata` kqueue, agus eochair cóimheiteach; `GEN_MAX` agus `READY_PER_SEG` ag socru uasphointe glúine agus líon sleataí in aghaidh an ghlóra.
- Tábla sleataí comhartha: `SignalTable` ag athúsáid `ReadyKey` 8 bhyte do shleataí, ag coimeáid chomharthaí arm an chroí de réir chineál comhartha, agus ag tascláil comharthaí in-gháirde, earráidí agus cuairteoirí; ní theastaíonn ach cuireadh amháin chun saoradh.
- Bonn in-aistrithe: á gcomhlú le `#![no_std]` + `alloc`, gan aon ghá, atomach nó comhroinnt tras-chroí seachas `hio_trait`; ní chuireann ach Unix agus Windows alocáil chláir agus comhghabháil cuimhne bhíobhráid ar an bhfoinse, agus ceann-aitheanta OS ar an bhfoinse uile a fhanann ar an alocadóir gluais.
- Tábla sleataí giniúnacha eitleach: `PagedGenSlab<T>` ag stóráil luachanna ar bith `T` le `[MaybeUninit<T>; 64]`, sluaigh in-úsáid 64-bhite `occ` agus sluaigh leibhéil `hole` (`BitDir`), gan costas díomach `Option<T>`; `reclaim_idle` a roinneann uisce-mharc EWMA le `PagedSlab`, coimhdear eitleacha i ndiaidh iascacht saolaithe in áit iad a chur ar ceal agus a chur ar shiúl go dtí seo.
- Leagan amach ag am tiomsaithe: socraítear méid beart agus ailíniú na struchtúr ríthábhachtach le `assert_size!` agus `assert_align!`.

## Geataí Carachtair

- `std` (tógáil réamhshocraithe): á threisiú `hio_trait/std` amháin, tógáil an ósta arís.
- Le geataí réamhshocraithe díobh, á gcomhlú an crate le `#![no_std]` + `alloc`, in-aistrithe ar `target_os = "none"`; ceann-aitheanta cuimhne bhíobhráid an chláir ar an alocadóir gluais.

## Leagan Amach na gComhad

- `src/lib.rs`: easpórtálacha modúl; allmhairítear na cineálacha poiblí go léir ó fhréamh an chráta.
- `src/list.rs`: `LinkNode`, `IntrusiveList` agus `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bheart, eochair ghiniúna agus comhthéacs pálasta dílleachta.
- `src/paged.rs`: leathanaigh 4KB, mapa giotán déchéimeach agus aisghabháil ar leibhéal leathanach.
- `src/paged_gen.rs`: tábla sleataí giniúnacha eitleach `PagedGenSlab<T>` 64 sleat `[MaybeUninit<T>; 64]` agus `SlabKey`.
- `src/gen_slab.rs`: tábla sleataí dlúathghiniúna `GenSlab<T>`.
- `src/slab.rs`: tábla sleataí cothrom `Slab<T>` le h-innéacsú `u32`.
- `src/defer.rs`: Culaith oibre moillte an chroí seo, `DeferQueue`, agus an meicníocht chun an úinéir a chinneadh, `DeferOwner`.
- `src/weak_hook.rs`: Tábla ngreimeanna lag, `WeakHookList`, agus tairseach an chumais fholaimh, `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` agus `READY_PER_SEG`.
- `src/signal.rs`: Tábla sliotán fógraíochta, `SignalTable`, agus toradh na polaithe, `SignalPoll`.
- `src/waker.rs`: Spreagthóir sliotáin aonair, `WakerSlot`, a úsáideann `Cell<Option<Waker>>` sábháilte go hiomlán chun ligean do nódanna fanachta ar an stack an spreagthóir a athsholáthar agus a aisghabháil lasmuigh d'iasacht.
- `src/weak_hook.rs`: Clár ghearmhscanach `WeakHookList<T>`, a thacaíonn le baint, folúsú agus athchúrsáil chumais fholaimh.
- `examples/slab_basic.rs`: taispeántas iomlán inrite.

## Úsáid agus Comhéadan

```rust
//! Demó ar chomhpháirteanna bunúsacha `hio_slab`: slabhraí fanachta ionsáiteacha agus sliotáin ar iompar faoi phéinseáil.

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

/// Uasteorainn orpháin chomhleanúnacha do lucht níos mó ná 24 bhiteagaram, agus é a dhéanamh `!Send` trí `Rc`.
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

/// Fanaithe a bhfuil nód naisc léirshloite aige ag suíomh bíte tairiseach.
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

// SAFETY: Le linn shaothréimhse iomlán `Waiter`, fanann `node` ag an suíomh bíte sin,
// agus tá gach fanaithe nasctha suite i `Box` tairiseach, agus ní ghluaiseann sé.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Slabhra ionsáiteach: téann fanaithe tairise
  // Nuair a dhíchóstróitear, asgnaictear an gníomhaire ón slabhra.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SÁBHÁILTEACHT: Fanann na hionaitheoirí cistithe ina suíomh ar feadh an phróisis iomláin folaithe,
    // agus ní nascann siad leis an slabhra seo ach uair amháin.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SÁBHÁILTEACHT: Fanann an gníomhaire ina suíomh fad a bhfuil an garda beo, agus atá gan a bheith nascaithe ar dtús,
  // agus ní iarraitear an tslabhra nuair a dhíchóstróitear an garda.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SÁBHÁILTEACHT: Coinníonn `waiter_li` fós na hionaitheoirí atá bainte, agus tá a saolré níos faide ná an timthriall,
    // agus coinníonn iad ina suíomh.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Sliotáin i mbóthar: léiríonn an sliotán neamhspleách `arm`; soláthraíonn an t-árasán sliotán leathánaithe eochracha le cosaint ghlúine,
  // agus athghlacann leathanaigh atá go hiomlán inúsáide.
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

  // Tugann an future a dhiúltaíodh barrachas níos mó ná an bufrán comhtháite. Déanann an sliotán é a phacáistiú,
  // agus ní scaoiltear é go dtí go mbíonn críochnú an chúil inniu.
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

Féach [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) le haghaidh léirithe iomláin.

## Comhéadan

### Liosta Ionrach

Sonnaíonn `LinkTarget` an fritháireamh beart `NODE_OFFSET` de `LinkNode` leabaithe; a luaithe a chuirtear luach isteach sa liosta caithfidh sé fanacht ag seoladh seasta, agus déantar é seo sa taispeántas le `Box` móide pin.

Ní shealbhaíonn `IntrusiveList<T>` na heilimintí, ní athscríobhann sé ach na pointeoirí nóid.

- `new` / `is_empty`: cruthaíonn sé slabhra folamh agus seiceálann folamh.
- `push_back` / `push_front`: cuireann siad isteach ag an deireadh nó ag an tosach, cinntíonn an glaonnaí go bhfuil an sprioc seasta agus nach bhfuil sé nasctha le slabhra eile.
- `peek_front`: léigh an sprioc ag ceann an tslabhra gan í a bhaint.
- `pop_front` / `pop_back`: baineann siad den slabhra agus filleann siad an sprioc.
- `remove`: baineann sé an sprioc ainmnithe in am tairiseach, filleann sé `false` mura bhfuil sé nasctha.
- `detach_all`: tógann sé an slabhra iomlán in am tairiseach, agus glantar an slabhra bunaidh.

Cuireann `DrainGuard::new` faire ag deireadh an tslabhra, filleann `pop_next` na heilimintí roimh an bhfaire ceann i ndiaidh a chéile; baineann scrios an gharda an faire. Le linn an fholmhaithe ní féidir leis an aisghairm ach `push_back` nó `remove` a dhéanamh; tagann eilimintí nua i ndiaidh an fhaire, agus ní chuireann siad síneadh leis an mbabhta seo.

### Slotaí i bhFeidhm

Is iad `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` agus `OrphanNotif` na luachanna atá ag `SlotState`.

Tá `InFlightSlot` seasta ag 64 bheart, agus tá an staid agus an marc dílleachta pacáilte isteach sa bheart céanna.

- `new`: cruthaíonn sé slota saor le giniúint ainmnithe.
- `arm`: téann an slota ó shaor go `Submitted`, déanann sé an cineál oibríochta agus marcanna coimhdeacha a thaifead.
- `register_waker` / `complete` / `complete_notif`: cláraíonn siad dúisitheoir, cuireann siad comhlánú i bhfeidhm; téann oibríocht dhá chéim go `PendingNotif` ar dtús, agus dúisítear í nuair a chríochnaíonn an dara céim.
- `take_result`: tar éis an chomhlánaithe, tógann sé an cód toraidh agus an marc comhlánaithe amach.
- `abandon`: nuair a dhiúltaítear don tasc, aistrítear an barrachas; stóráiltear go comhtháite barrachas nach sáraíonn 24 bhait agus a chomhthreomhacht nach sáraíonn 8 bhait, agus pacáistítear an chuid eile; ní dhíchomhaireachtáiltear go dtí go sroicheadh an críochnú. Filleann sé `(inirre a scaoileadh láithreach, éabhlóideoir stoptha)`, agus tugtar an t-éabhlóideoir ar ais don ghlaoiteoir chun é a dhíchomhaireachtáil lasmuigh den iasacht.
- `abandon_keep_ctx`: nuair a bhíonn an struchtúr clúdaithe ag an gcúil fós, athraítear an stádas amháin agus ní scríobhtar an barrachas; filleann sé freisin `(inirre a scaoileadh láithreach, éabhlóideoir stoptha)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: léann siad an staid, na marcanna agus an ghiniúint.
- `ctx_raw_ptr` / `raw_ctx_ptr`: faigh seoladh bunaidh an chomhthéacs; léann `gen_raw` an cód gan tagairt a chruthú.

Is aontacht 32 bhait é `SlotCtx`, agus tagann an t-imeall 0 le seoladh an tsliotáin. Déantar scríobh an bharrachais, dhíchomhaireachtáil agus an radharc clúdaithe ardáin go léir go hinmheánach ag `InFlightSlot`.

- `is_inline`: cinneann an féidir an barrachas a stóráil go comhtháite.

Tá `SlotKey` comhdhéanta de `idx` agus `r#gen`; tiontaíonn `encode` / `decode` idir focal 64 giotán agus eochair. Is iad `None`, `Wake` agus `ReleaseSlot` na luachanna atá ag `CompleteAction`.

### Leac Leathanach

Bainistíonn `PagedSlab` 64 slota i bhfeidhm le leathanaigh 4KB; is é `SLOT_PER_PAGE` líon na slotaí in aghaidh an leathanaigh, is é `Page` an cineál leagtha leathanaigh, agus dearbhaítear ag am tiomsaithe go bhfuil sé 4096 bheart agus ailínithe le 4096.

- `new` / `with_min_keep_page`: cruthaíonn sé an tábla agus socraíonn sé an t-íoslíon leathanach atá le coinneáil.
- `alloc` / `free` / `free_take_waker`: coinnigh sliotán luchtaithe agus fill ar an eochair, nó scaoil de réir na heochra; ar an gconas scriosta, úsáideann `free_take_waker` chun an t-éabhlóideoir stoptha a fháil ar ais agus é a dhíchomhaireachtáil lasmuigh den iasacht. Tar éis an scaoilte, déanann an cód imrothlú; fillfidh an sliotán i gcónaí ar an léarscáil bití folmha.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: faigheann siad amhphointeoir, radharc roinnte nó radharc eisiach de réir eochrach; filleann eochracha as dáta `None`.
- `reclaim_idle`: glacann sé le clog monatóineach nanasoicind, scaoileann sé leathanaigh atá go hiomlán folamh de réir sprice EWMA agus filleann sé líon na leathanach.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: líon na sliotán beo, líon na leathanach beo agus túsphointe cód an leathanaigh nua.

### Tábla sliotán réad ginealaíochta leathanachaithe

`PagedGenSlab<T>` bainistíonn aon réad `T` trí `[MaybeUninit<T>; 64]` in éineacht leis an léarscáil bití `occ`, garda dhíchomhaireachtála `Page::drop` agus an léarscáil bití leibhéalaithe `hole` (`BitDir`), agus scaoileann sé leathanaigh iomlán folmha go huathoibríoch de réir athchúrsála leibhéal an leathanaigh.

- `new`: cruthaigh tábla folamh.
- `insert` / `try_insert_with`: leithdhaileann sliotán agus gineann eochair chosanta ginealaíochta `SlabKey`; tacaíonn an dara ceann le ácmhainní seachtracha a cheangal de réir eochracha réamhshocraithe le linn an tógála, agus déanann sé iompú nialasach gan aon scaoileadh má theipeann.
- `remove` / `get` / `get_mut`: déan seiceáil ar an ngninealachta de réir na heochra ansin bain nó hiasaigh an luach; filleann eochair ginealaíochta shnaoi `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: scaoil leathanaigh iomlán folmha a saraíonn an riachtanas réidh de réir leibhéal EWMA, cuir `gen_floor` ar aghaidh de réir rialacha imrothlaithe chun ABA a chosc; tugann an dara ceann fógra breise don ghlaoiteoir faoi uimhreacha innéacs na leathanach aisíoctha.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: dul trí na luachanna beo, ceisteanna ar mhéid agus líon bunúsach na leathanach.

### Tábla sliotán dlúth ginealaíochta

`GenSlab<T>` stórálann luachanna go dlúth de réir uimhreach; ceanglaítear na hinnéacsanna folmha le sliotán folamh féin, agus ní dhéanann cuardach ach seiceáil uastaorainn an chóid amháin agus comparáid stádais amháin.

- `new` / `with_gen` / `with_gen_max`: cruthaigh tábla; is féidir íosleibhéal ginealaíochta nó uasteorainn imrothlaithe a shocrú do shliotáin nua; má tá an t-íosleibhéal nó an uasteorainn lasmuigh de `1..=GEN_MAX`, nó má tá an t-íosleibhéal níos airde ná an uasteorainn, déanfar panic ag an nglao; i nglao tairiseach, earráid ag an am compaiteála.
- `insert` / `remove`: cuir luach agus eochair isteach, nó faigh an luach ar ais de réir na heochra; nuair a bhíonn cód an eochra míchomhsheasmhach, filleann `remove` `None`.
- `get` / `get_mut` / `contains`: réitíonn luach beo de réir na heochra; fileann eochracha as dáta agus innéacsanna lasmuigh den tábla `None` araon.
- `iter` / `iter_mut`: dul trí luachanna beo in éineacht lena n-eochair.
- `len` / `is_empty` / `slot_cnt`: líon na luachanna beo, an bhfuil sé folamh agus líon sliotán a coinníodh.
- `reset` / `drain`: glan agus scaoil an t-arrach sliotán, agus taifead ginealach eile ar leith do gach innéacs (a ghaightear de réir innéacs; coinnítear deireadh gan athchruthú go dtí go bhfuil an t-innéacs sin athchruthaithe); éiríonn eochrach a bhí bailí roimh an athshocrú neamhbhailí nuair a athchruthaítear an t-innéacs comhfhreagrach den chéad uair.

Nuair a shroicheann an cód `GEN_MAX`, imrothlaíonn sé ar ais go 1; is féidir sliotáin a athúsáid i gcónaí, agus ní dhéantar cailliúint de bharr éilliú ginealaíochta.

### Tábla sliotán cothrom

`Slab<T>` stórálann luachanna go dlúth de réir uimhreach `u32`; ceanglaítear na hinnéacsanna folmha le sliotán folamh féin; níl cód ar bith ag an lámhán, agus cinnteann comhaireamh tagartha an úinéara féin sábháilteacht an athúsáid.

- `new`: cruthaigh tábla folamh.
- `insert` / `remove`: nasc luach agus fill ar an innéacs, nó faigh an luach ar ais de réir an innéacs; filleann innéacs neamhbhailí `None`.
- `get` / `get_mut`: déan luach beo a aithint de réir an innéacs.
- `clear`: scaoil gach luach agus cuir na sliotáin ar ais sa liosta folmha.
- `len` / `is_empty` / `slot_cnt`: líon na luachanna beo, an bhfuil sé folamh agus líon sliotán a coinníodh.

### Cúis oibre moillithe

`DeferOwner` cinneann úinéir na míre sa chúis: éiríonn `Weak<T>` neamhbhailí nuair a sroicheann an comhaireamh láidir nialas, fanann `Rc<T>` beo i gcónaí, agus ciallaíonn `()` nach ndéantar idirdhealú idir úinéirí; úsáidtear `is_alive` / `same_owner` chun míreanna a bhaint agus an cúis a ghlanadh.

`DeferQueue<O, T>` coinníonn `(úinéir, mír)` agus léirshamhlaíonn stádas neamhfholmha le `Cell<bool>`; ní dhéantar an cúis a iasacht chun folamh a sheiceáil.

- `new`: cruthaigh cúis folamh gan aon choinneamh.
- `push`: cuir mír leis don úinéir sonraithe.
- `is_empty` / `len`: an bhfuil an cúis folamh agus líon na míreanna atá ann.
- `retain_other`: díbrigh míreanna an úinéir sonraithe, coinnigh míreanna na gciorcail eile ar an snáithe cé
- `drain_with`: bain an scuaine iomlán amach, agus cuir an t-aisghaird i bhfeidhm go seachadta ar gach úinéir atá beo fós; is féidir `push` a dhéanamh arís laistigh den aisghaird, agus fágfar na nithe nua don chuairt eile.
- `take_all`: tóg gach nith amach (lena n-áirítear iad siúd a bhfuil a n-úinéirí neamhghníomhach cheana).

### Tábla Ganchán Lag

`WeakHookList<T: ?Sized>`: cláraíonn gancháin le `Weak`, tacaíonn sé le `Weak<dyn Trait>`, agus ní fhaideoidh sé saolré an úinéara; athúsáidtear buaféar na láimhseálacha láidre thar na turais, agus ní scaoiltear amach é ach nuair a bhíonn an liosta folamh agus a bhfuil a gcumas níos mó ná `IDLE_CAP` (8).

- `new`: cruthaigh liosta folamh gan aon leithdháileadh.
- `register` / `register_rc`：clárú faoi seach ó `Weak<T>` nó ó `&Rc<T>`.
- `is_empty` / `len`：líon na gcláruithe, lena n-áirítear earraí atá éiginithe.
- `take_live` / `give_back`: ardóidh na crochtaí beo isteach i mbosca mhuineálaigh sealadach, agus iad a thabhairt ar ais nuair a bhíonn an iasacht críochnaithe; is féidir leis an gcaimhlíocht dul arís go sábháilte sa timthrioll idir an dá chéim seo.
- `drain_with`: déanann sé an t-ardú, an cur chun feidhme agus an tabhairt ar ais go hinmheánach; ní cheadaítear athiontráil le linn na caimhlíochta.
- `has_reclaim` (teastaíonn `T: ReclaimHook`): má tá cuimhne in-aisghabháilte fós ag croch beo ar bith, chun don timthrioll saor roghnú an leanfaidh sé ag pleanáil aisghabháil.
- `has_idle_capacity` / `reclaim_idle`: tuairiscíonn agus scaoileann sé na boiscí breise de réir `IDLE_CAP`; glacann `has_idle_capacity_with` agus `reclaim_idle_with` tairseach saincheaptha.
- `clear`: díbir na crochtaí agus na boiscí uile.

### Eochracha réidh

`ReadyKey` comhdhéanta de `idx` agus `r#gen`; déanann `encode` / `decode` malartú idir focal 64-bhít agus an eochair, agus is é an ABI a rohnnaíonn `udata` epoll, `udata` kqueue agus an eochair chríochnaithe é.

- `new`: pacáil innéacs an tslóit agus an cód.
- `encode` / `decode`: malartú idir `u64` agus an eochair; cuirtear an cód sna 32 suíomh ard.
- `GEN_MAX`: uasteorainn an chóid (2³¹ − 1); nuair a shroichtear é, fill ar 1 agus lean ort ag seachad, gan an tslóit a chur as páirce.
- `READY_PER_SEG`: 64 tslóit réidh in gach seicsean, le húsáid ag an gcúl-ábhar nuair a roghnaíonn sé a théaball tslóite féin.

Stóráiltear slóit foSCRÍOBH comharthaí i `SignalTable`; úsáidtear `open` / `release` / `poll_next` / `clear_waker` go comhionann le haghaidh `ReadyKey` 8 bhít; déanann `release` seiceáil agus scaoileadh i n-ard aonair, agus seachadann `poll_next` ar dtús na comharthaí cachaithe, ansin earráid, agus ar deireadh cláraíonn sé an t-éabhlóideoir agus filleann sé `Pending`.

## Mionsonraí meastóireachta feidhmíochta

${ ./bench/detail.md }
