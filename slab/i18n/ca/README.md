# hio_slab

Capa base de baixa memòria d'hio durant l'execució, que proporciona a un bucle d'esdeveniments d'un sol nucli una cadena d'espera intrusiva, ranures en tràmit gestionades per pàgines, claus de preparació compartides al backend de vora i una taula de ranures de subscripció a senyals.

Les crides de sistema de tipus complet conserven el búfer i l'estructura de plataforma fins just abans de retornar, però la tasca es pot cancel·lar abans; l'agendador també ha de buidar els despertadors en ordre FIFO i deixar al costat d'usuari els esdeveniments de vora que el nucli només informa una vegada. Totes aquestes estructures pertanyen exclusivament a un nucli i no es comparteixen entre fils.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Liste d'espera intrusiva: `LinkNode` ocupa 16 bytes i es posiciona mitjançant punters anterior/posterior i un desviament fix; la llista no posseeix els elements, `DrainGuard` utilitza una sentinella per drenar en ordre FIFO amb seguretat contra reentrada, i les reveses poden seguir enfilant elements darrere de la sentinella.
- Emplaçament en curs: `InFlightSlot` ocupa exactament 64 bytes, `SlotCtx` es troba en el desviament 0, i l'estructura de solapament de plataforma pot passar l'adreça de l'emplaçament directament al nucli.
- Càrrega òrfena: en cancel·lar, les càrregues de mida no superior a 24 bytes i alineació no superior a 8 bytes s'emmagatzemen en línia, i la resta s'encapsulen en caixa; totes dues es lliberen només quan arriba la completació, i el desconstructor roman al nucli propietari.
- Placa de paginació: cada pàgina té 4 KB i conté 64 ranures; `hio_trait::BitDir` integra el primer mot de mapa de bits i utilitza `trailing_zeros` en cada cas per trobar pàgines i ranures buides.
- Recuperació adaptativa: `PagedSlab::reclaim_idle` estima el nombre de ranures actives mitjançant `hio_trait::EwmaWatermark` i només allibera les pàgines amb la màscara completament plena.
- Prevenció d'ABA: en alliberar pàgines, `gen_floor` avança segons la regla de rellotge; les pàgines noves comencen amb el còdi actualitzat, de manera que les finalitzacions retardades no coincideixen amb ranures reutilitzades.
- Taula de ranures densa per generacions: `GenSlab<T>` emmagatzema valors de manera densa mitjançant `entry_li`, i els índexs lliures s'enllaçen com una llista enllaçada dins de les mateixes ranures buides; amb càrregues de `u64`, cada ranura només ocupa 16 bytes, i les claus es poden analitzar en O(1). `iter` / `iter_mut` recorren incloent les claus; quan el còdi arriba al màxim, torna a 1, de manera que les ranures sempre es poden reutilitzar. `reset` / `drain` reserven una generació següent independent per a cada índex, i les claus antigues queden invalidades durant la reconstrucció.
- Taula de ranures plana: `Slab<T>` adreça mitjançant índexs de `u32` i emmagatzema els valors de manera contigua; els índexs lliures s'enllaçen dins de les mateixes ranures buides, i les insercions reutilitzen el buit més recent. Els manetes no inclouen cap còdi i es lliuren al propietari, que ja està protegit per un recompte de referències; en condicions estables, no es fan assignacions.
- Taula de ganxos febles: `WeakHookList<T>` converteix els ganxos febles en un búfer de manetes fortes reutilitzable, sense assignacions en el bucle normal; `take_live` / `give_back` permeten executar els callbacks fora del préstec, i `has_reclaim` indica al bucle d'elements lliures si encara cal despertar.
- Guardià de recuperació de búfers: `RawGuard` i els diversos guardians tipificats es troben a `hio_trait` i reconstrueixen el testimoni en la destrucció o en una restauració explícita; la taula de ranures mateixa no depèn d'una implementació basada en contractes de búfer.
- Fila de treball diferida: `DeferQueue<O, T>` emmagatzema amb `RefCell` els elements pendents d'execució en aquest nucli; quan un maneta es destrueix mentre està prestat pel bucle, el treball d'alliberament queda ajornat fins a la ronda següent. Per buidar-la, primer s'extreu la fila sencera, i els callbacks poden tornar a inserir elements de manera reentrant.
- Claus de preparació: `ReadyKey` comprimeix l'índex de la ranura i el còdi en una paraula de 64 bits; `encode` / `decode` constitueixen l'ABI compartida per `udata` d'epoll, `udata` de kqueue i les claus de completament. `GEN_MAX` i `READY_PER_SEG` fixen el límit màxim de còdis i el nombre de ranures per segment.
- Taula de ranures de senyals: `SignalTable` reutilitza ranures mitjançant `ReadyKey` de 8 bytes, manté per a cada nucli el recompte d'activacions per tipus de senyal i emmagatzema en memòria cau els senyals pendents de lliurament, els errors i els despertadors; l'alliberament només requereix una cerca.
- Base portàtil: es compila amb `#![no_std]` + `alloc` i, tret de `hio_trait`, no introdueix cap tipus de bloqueig, atòmic o compartit entre nuclis. Només Unix i Windows fan servir l'assignació de plataforma i la reserva de memòria virtual; les destinacions sense sistema operatiu recorren a l'assignador global.
- Taula de ranures per pàgines i generacions d'objectes: `PagedGenSlab<T>` emmagatzema qualsevol valor `T` mitjançant `[MaybeUninit<T>; 64]`, un mapa de bits d'ocupació de 64 bits `occ` i un mapa de bits jeràrquic de buits `hole` (`BitDir`), cosa que elimina el cost del discriminador d'`Option<T>`. `reclaim_idle` comparteix el nivell d'aigua EWMA amb `PagedSlab` i, després de càrregues intenses, conserva les pàgines en lloc d'activar-les i desactivar-les contínuament.
- Disposició en temps de compilació: les estructures clau tenen la mida en bytes i l'alineació fixades mitjançant `assert_size!` i `assert_align!`.

## Control de funcionalitats

- `std` (per defecte): només retransmet `hio_trait/std`, de manera que el comportament de construcció de l'amfitrió no canvia.
- Després de desactivar les funcionalitats per defecte, el crate es compila amb `#![no_std]` + `alloc` i es pot reutilitzar en `target_os = "none"`; la reserva de memòria virtual de plataforma retrocedeix a l'assignador global.

## Disposició de fitxers

- `src/lib.rs`: exports de mòduls; tots els tipus públics s'importen des de l'arrel del crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` i `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, claus de generació i context de càrrega òrfena.
- `src/paged.rs`: pàgines de 4 KB, mapa de bits de dos nivells i recuperació a nivell de pàgina.
- `src/paged_gen.rs`: taula de ranures per pàgines i generacions `PagedGenSlab<T>` amb 64 ranures i `[MaybeUninit<T>; 64]`, així com `SlabKey`.
- `src/gen_slab.rs`: taula de ranures densa per generacions `GenSlab<T>`.
- `src/slab.rs`: taula de ranures plana `Slab<T>` amb adreçament per índexs de `u32`.
- `src/defer.rs`: fila de treball diferida per nucli `DeferQueue` i criteri de propietari `DeferOwner`.
- `src/weak_hook.rs`: taula de ganxos febles `WeakHookList` i llindar de capacitat lliure `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` i `READY_PER_SEG`.
- `src/signal.rs`: taula de ranures de subscripció a senyals `SignalTable` i resultat de sondeig `SignalPoll`.
- `src/waker.rs`: despertador per ranura `WakerSlot`, que utilitza un `Cell<Option<Waker>>` totalment segur perquè els nodes d'espera en pila puguin substituir i recuperar el despertador fora del préstec.
- `src/weak_hook.rs`: registre de ganxos febles `WeakHookList<T>`, amb suport per a eliminació, buidatge i recuperació de capacitat lliure.
- `examples/slab_basic.rs`: demostració completa i executable.

## Ús i interfície

```rust
//! Exemple dels components bàsics de `hio_slab`: cadena d'espera intrusiva i ranures en tràmit per pàgines.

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

/// Límit màxim d'òrfens integrats per a càrregues de més de 24 bytes, fetes `!Send` mitjançant `Rc`.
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

/// Esperador integrat en un desplaçament fix que conté un node d'enllaç.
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

// SEGURETAT: Durant tot el cicle de vida de `Waiter`, `node` manté aquest desplaçament de bytes,
// i cada esperador ja enllaçat es troba dins d'un `Box` fix que no es mou.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Cadena intrusiva: els esperadors fixos s'incorporen per la cua, el guardià els buida en ordre FIFO,
  // i, en destruir-se, treu el sentinel de la cadena.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SEGURETAT: Els esperadors empaquetats es mantenen fixos durant tot el buidatge
    // i només s'enllaçen a aquesta cadena una vegada.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SEGURETAT: El sentinel es manté fix mentre el guardià sigui viu, inicialment no està enllaçat,
  // I quan el guardià es destrueix, la llista enllaçada no està prestada.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: els esperadors extrets continuen sent posseïts per `waiter_li`, la vida útil del qual és més llarga que la del bucle,
    // i els manté fixats.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Ranures en curs: la ranura independent demostra `arm`; la taula de ranures paginada lliura claus amb protecció generacional,
  // i recicla les pàgines completament lliures.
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

  // Un future abandonat lliura una càrrega més gran que el búfer inline. La ranura l'embolica,
  // i no el allibera fins que arriba la finalització del nucli.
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

Per a una demostració completa, vegeu [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interfície

### Llista intrusiva

`LinkTarget` indica el desviament en bytes `NODE_OFFSET` del `LinkNode` incrustat; un cop un valor s'insereix a la llista, ha de mantenir una adreça fixa; la demostració ho aconsegueix amb `Box` més pin.

`IntrusiveList<T>` no posseeix els elements; només reescriu els punters dels nodes.

- `new` / `is_empty`: crea una llista buida i comprova si és buida.
- `push_back` / `push_front`: insereix a la cua o al capçal; el crident garanteix que el destí té adreça fixa i no forma part d'una altra llista.
- `peek_front`: llegeix l'objectiu del capçal de la llista sense extreure'l.
- `pop_front` / `pop_back`: extreu del cap o de la cua i retorna el destí.
- `remove`: extreu un destí determinat en temps constant; retorna `false` si no forma part de la llista.
- `detach_all`: extreu la llista sencera en temps constant; la llista original queda buida.

`DrainGuard::new` penja una sentinella al final de la llista; `pop_next` retorna successivament els elements anteriors a la sentinella; en destruir-se el guardiò, s'extreu la sentinella. Durant el drenat, les reveses només poden fer `push_back` o `remove`; els elements nous cauen darrere de la sentinella i no allarguen la volta actual.

### Emplaçament en curs

`SlotState` admet `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` i `OrphanNotif`.

`InFlightSlot` és de 64 bytes fixos; l'estat i el marcador d'òrfena comparteixen el mateix byte.

- `new`: crea un emplaçament lliure amb la generació indicada.
- `arm`: l'emplaçament passa de lliure a `Submitted`, registrant el tipus d'operació i el marcador auxiliar.
- `register_waker` / `complete` / `complete_notif`: registra el desvetllador i aplica la completació; les operacions de dos segments entren primer a `PendingNotif` i el desvetllament es fa en arribar la segona completació.
- `take_result`: en arribar la completació, extreu el codi de resultat i el marcador de completació.
- `abandon`: transfereix la càrrega quan la tasca es descarta; càrregues de mida inferior o igual a 24 octets i alineació inferior o igual a 8 octets es desenrotllen in situ, la resta s'embala i només es destrueix en arribar a la completud. Retorna `(es pot alliberar immediatament, despertador estacionat)`; el despertador es retorna al crident per a la seva destrucció fora del préstec.
- `abandon_keep_ctx`: quan el nucli manté encara l'estructura de solapament del context, només canvia l'estat sense escriure la càrrega; retorna igualment `(es pot alliberar immediatament, despertador estacionat)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: llegeix l'estat, el marcador i la generació.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obté l'adreça crua del context; `gen_raw` llegeix el número de generació sense crear cap referència.

`SlotCtx` és una unió de 32 octets; el desplaçament 0 coincideix amb l'adreça del compartiment. L'escriptura de la càrrega, la destrucció i la vista de solapament de la plataforma es fan internament per `InFlightSlot`.

- `is_inline`: determina si la càrrega es pot desenrotllar in situ.

`SlotKey` es compon d'`idx` i `r#gen`; `encode` / `decode` converteixen entre un word de 64 bits i la clau. `CompleteAction` admet `None`, `Wake` i `ReleaseSlot`.

### Tauler per pàgines

`PagedSlab` gestiona 64 emplaçaments en curs en pàgines de 4 KB; `SLOT_PER_PAGE` indica el nombre d'emplaçaments per pàgina; `Page` és el tipus de disposició de la pàgina, assercionat en temps de compilació com a 4096 bytes amb alineació 4096.

- `new` / `with_min_keep_page`: crea la taula i estableix el nombre mínim de pàgines a conservar.
- `alloc` / `free` / `free_take_waker`: assigna un compartiment carregat i retorna la clau, o n'allibera un per clau; el camí de cancel·lació utilitza `free_take_waker` per recuperar el despertador estacionat, que es destrueix fora del préstec. Després de l'alliberament, el número de generació avança per envolt i el compartiment sempre retorna al mapa de bits de lliures.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obté un punter cru, una vista compartida o una vista exclusiva per clau; les claus caducades retornen `None`.
- `reclaim_idle`: rep un rellotge monotò en nanosegons, allibera pàgines completament buides segons l'objectiu EWMA i retorna el nombre de pàgines.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: nombre de compartiments actius, nombre de pàgines actives i punt d'inici dels números de generació de les pàgines noves.

### Taula de compartiments d'objectes per generació i paginació

`PagedGenSlab<T>` gestiona objectes `T` arbitraris amb `[MaybeUninit<T>; 64]`, el mapa de bits `occ`, el guardià de destrucció `Page::drop` i el mapa de bits jeràrquic `hole` (`BitDir`), i allibera automàticament les pàgines completament buides durant la recuperació a nivell de pàgina.

- `new`: crea una taula buida.
- `insert` / `try_insert_with`: assigna un compartiment i genera una clau de protecció generacional `SlabKey`; el segon permet lligar recursos externs amb una clau predefinida durant la construcció i fer retrocés sense fugues en cas d'error.
- `remove` / `get` / `get_mut`: verifica la generació per clau abans de treure o prendre en préstec el valor; les claus de generacions anteriors retornen `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: allibera les pàgines completament buides que superen la demanda suavitzada segon el nivell EWMA i fa avançar `gen_floor` segons la regla d'envoltament per evitar ABA; el segon notifica a més al crident els índexs de les pàgines retornades.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: itera pels valors actius i consulta la mida i el nombre de pàgines subjacents.

### Taula de compartiments densos per generació

`GenSlab<T>` emmagatzema els valors densament per índex; els índexs lliures s'encadenen dins el propi compartiment buit, i la cerca fa només una comprovació del límit superior del número de generació i una comparació d'estat.

- `new` / `with_gen` / `with_gen_max`: crea la taula i permet establir el límit inferior generacional o el límit d'envoltament pels compartiments nous; si el límit inferior o superior no està dins `1..=GEN_MAX`, o si el límit inferior supera el superior, es produeix un panic al punt d'invocació; les invocations constants donen error en temps de compilació.
- `insert` / `remove`: insereix un valor i retorna la clau, o recupera el valor per clau; si el número de generació de la clau no coincideix, `remove` retorna `None`.
- `get` / `get_mut` / `contains`: resol una clau cap a un valor actiu; les claus caducades i els índexs fora de la taula retornen `None`.
- `iter` / `iter_mut`: itera pels valors actius amb clau.
- `len` / `is_empty` / `slot_cnt`: nombre de valors actius, comprovació de buit i nombre de compartiments assignats.
- `reset` / `drain`: buida i allibera la matriu de compartiments, registrant alhora la següent generació independent per a cada índex (s'usa per índex, la cua no reconstruïda es conserva fins a la reconstrucció d'aquell índex); les claus encara vàlides abans de la reinicialització caduquin en la primera reconstrucció del seu índex corresponent.

Quan el número de generació arriba a `GEN_MAX`, envolta a 1; els compartiments sempre són reutilitzables i no hi ha fugues per esgotament generacional.

### Taula de compartiments plans

`Slab<T>` emmagatzema els valors densament per índex `u32`; els índexs lliures s'encadenen dins el propi compartiment buit; els mànecs no porten número de generació, i la seguretat de la reutilització la garanteix el comptador de referències del propietari.

- `new`: crea una taula buida.
- `insert` / `remove`: lliga un valor i retorna l'índex, o recupera el valor per índex; un índex invalidat retorna `None`.
- `get` / `get_mut`: resol un índex cap a un valor actiu.
- `clear`: allibera tots els valors i retorna els compartiments a la llista de lliures.
- `len` / `is_empty` / `slot_cnt`: nombre de valors actius, comprovació de buit i nombre de compartiments assignats.

### Cua de tasques difeïdes

`DeferOwner` determina el propietari d'un element de cua: un `Weak<T>` s'invalida quan el comptador fort arriba a zero, un `Rc<T>` és sempre viu, i `()` indica que no es distingeix el propietari; `is_alive` / `same_owner` s'usen per a la poda i el buidat.

`DeferQueue<O, T>` desa `(propietari, element)` i utilitza un `Cell<bool>` per reflectir l'estat no buit, de manera que la comprovació de buit no pren la cua en préstec.

- `new`: crea una cua buida sense assignació.
- `push`: afegeix un element per a un propietari especificat.
- `is_empty` / `len`: si la cua és buida i el nombre real d'elements.
- `retain_other`: descarta els elements del propietari especificat i conserva els elements d'altres bucles del mateix fil, destinat a tancar un bucle.
- `drain_with`: extreu la cua sencera i executa el callback element a element per als propietaris vius; dins el callback es pot tornar a cridar `push`, i els nous elements es reserven per a la següent passada.
- `take_all`: extreu tots els elements (inclosos els del propietari ja invalidat).

### Taula de ganxos febles

`WeakHookList<T: ?Sized>` registra ganxos amb `Weak`, admet `Weak<dyn Trait>` i no allarga la vida del propietari; el buffer de mànecs forts es reutilitza entre passes i només s'allibera quan la llista és buida i la capacitat supera `IDLE_CAP` (8).

- `new`: crea una taula buida sense assignació.
- `register` / `register_rc`: registren respectivament a partir d'un `Weak<T>` o d'un `&Rc<T>`.
- `is_empty` / `len`: nombre de registres, inclosos els elements ja invalidats.
- `take_live` / `give_back`：promoueix els ganxos actius al búfer temporal i els retorna un cop finalitzat el préstec; el callback pot reentrar de manera segura al bucle entre aquests dos passos.
- `drain_with`：completa internament la promoció, l'execució i la devolució; durant el callback no es permet la reentrada.
- `has_reclaim`（requerix `T: ReclaimHook`）：indica si algun ganxo actiu encara conserva memòria recuperable, perquè el bucle d'oci decideixi si continua programant la recuperació.
- `has_idle_capacity` / `reclaim_idle`：informa i allibera l'excés de búfer segons `IDLE_CAP`; `has_idle_capacity_with` i `reclaim_idle_with` accepten un llindar personalitzat.
- `clear`：descarta tots els ganxos i búfers.

### Claus de preparació

`ReadyKey` està format per `idx` i `r#gen`; `encode` / `decode` converteixen entre una paraula de 64 bits i la clau, i constitueixen l'ABI compartida per `udata` d'epoll, `udata` de kqueue i les claus de completament.

- `new`：empaqueta l'índex de la ranura i el codi.
- `encode` / `decode`：converteixen entre `u64` i la clau, amb el codi situat en els 32 bits superiors.
- `GEN_MAX`：límit superior del codi (2³¹ − 1); en arribar-hi, es reinicia des de 1 i es continua lliurant, sense retirar les ranures.
- `READY_PER_SEG`：64 ranures preparades per segment, destinades a ser utilitzades quan el backend assigni per si mateix els arrays de ranures.

`SignalTable` guarda les ranures de subscripció a senyals; `open` / `release` / `poll_next` / `clear_waker` fan servir uniformement `ReadyKey` de 8 bytes; `release` completa la verificació i allibera tot en una sola cerca; `poll_next` lliura primer els senyals emmagatzemats, després els errors i, finalment, registra el despertador i retorna `Pending`.

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }
