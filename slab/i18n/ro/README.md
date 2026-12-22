[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Stratul de bază cu memorie redusă al runtime-ului hio oferă buclei de evenimente mono-nucleu trei structuri: un lanț de așteptare intrusiv, sloturi în zbor gestionate paginat și un tabel care memorează în cache starea de pregătire a descriptorilor.

Apelurile de sistem bazate pe finalizare păstrează tamponul și structurile platformei până la returnare, însă sarcina poate fi anulată înainte; ordonanțatorul trebuie de asemenea să golească wakerii în ordine FIFO și să păstreze pe partea utilizator evenimentele de tip muchie raportate o singură dată de kernel. Toate cele trei structuri aparțin unui singur nucleu și nu sunt partajate între fire.

## Caracteristici principale

- Lanț de așteptare intrusiv: `LinkNode` ocupă 16 octeți, este localizat prin pointeri anterior/următor și un offset fix; lista înlănțuită nu deține elemente, `DrainGuard` folosește o santinelă pentru a implementa o golire FIFO sigură la reentrare, iar callback-urile pot continua să fie puse în coadă după santinelă.
- Sloturi în zbor: `InFlightSlot` are exact 64 de octeți, `SlotCtx` se află la offset 0, iar structura de suprapunere a platformei poate transmite direct kernelului adresa slotului.
- Payload-uri orfane: la anulare, payload-urile cu dimensiune de cel mult 24 de octeți și aliniere de cel mult 8 octeți sunt stocate inline, restul payload-urilor sunt boxate; ambele sunt eliberate doar când sosește finalizarea, iar destructorul rămâne pe nucleul proprietar.
- Placă paginată: fiecare pagină are 4KB și găzduiește 64 de sloturi; bitmap-urile `u64` pe două niveluri folosesc fiecare câte un apel `trailing_zeros` pentru a găsi pagina liberă și slotul liber.
- Recuperare adaptivă: `PagedSlab::reclaim_idle` estimează numărul de sloturi active cu un EWMA întreg și eliberează doar paginile cu masca complet plină.
- Protecție împotriva ABA: generația maximă a paginilor reciclate ridică `gen_floor` monoton, paginile noi pornesc de la o generație mai mare, iar finalizările întârziate nu vor nimeri sloturi reutilizate.
- Cache de pregătire: `ReadySlot` nu depășește 48 de octeți și stochează `ReadyMask`, numărul de octeți disponibili pentru citire și wakerii pentru ambele părți, citire și scriere; recuperarea segmentelor necesită de asemenea ca toate sloturile să fie libere.
- Verificare de supraviețuire printr-o singură comparație: slotul plasează generația ca atare în cei 32 de biți inferiori ai unui cuvânt de 64 de biți, iar bitul cel mai semnificativ este rezervat drept marcaj de liber; cheile care depășesc `GEN_MAX` sunt respinse mai întâi, o singură comparație poate determina dacă slotul este încă activ, sloturile libere, sloturile retrase și intrările de director goale nu se potrivesc cu nicio cheie, iar evenimentele întârziate și cheile falsificate nu pot pătrunde.
- Cache pentru cel mai recent slot: cel mai recent slot livrat sau eliberat, împreună cu adresa și cheia, rămâne în tabelă; înregistrarea și anularea înregistrării sale nu citesc directorul și nu ating bitmap-ul; la închiderea conexiunii se nimerește exact linia de cache preîncălzită la acceptarea conexiunii.
- Fără dependențe externe: folosește doar biblioteca standard și aserțiunile de layout din `hio_trait`, fără a introduce blocări, atomice sau tipuri partajate între nuclee.
- Layout la compilare: structurile cheie au dimensiunea în octeți și alinierea fixate de `assert_size!` și `assert_align!`.

## Layout de fișiere

- `src/lib.rs`: exporturi de module, toate tipurile publice sunt importate din rădăcina crate-ului.
- `src/list.rs`: `LinkNode`, `IntrusiveList` și `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 de octeți, chei de generație și context pentru payload-uri orfane.
- `src/paged.rs`: pagini de 4KB, bitmap pe două niveluri și recuperare la nivel de pagină.
- `src/ready.rs`: sloturi de pregătire de până la 48 de octeți, director de segmente și cache de pregătire.
- `examples/slab_basic.rs`: demonstrație completă și executabilă.

## Utilizare și interfață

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

Demonstrația completă se găsește în [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfață

### Listă înlănțuită intrusivă

`LinkTarget` specifică offsetul în octeți `NODE_OFFSET` al `LinkNode` încorporat; odată ce o valoare este introdusă în listă, trebuie să își păstreze adresa fixă, demonstrația realizează acest lucru cu `Box` și pin.

`IntrusiveList<T>` nu deține elementele, doar rescrie pointerii nodurilor.

- `new` / `is_empty`: creează o listă vidă și verifică dacă este vidă.
- `push_back` / `push_front`: inserează la coadă sau la cap, apelantul garantează că ținta este fixă și nu este înlănțuită în altă listă.
- `peek_front` / `peek_back`: citește ținta de la început sau de la sfârșit fără a o detașa din listă.
- `pop_front` / `pop_back`: detașează și returnează ținta.
- `remove`: elimină ținta specificată în timp constant, returnează `false` dacă aceasta nu este înlănțuită.
- `detach_all`: preia întreaga listă în timp constant, lista originală este golită.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: santinela marchează la coada listei granița golirii curente, sunt scoase doar elementele dinaintea santinelei.

`DrainGuard::new` atașează o santinelă la coada listei, `pop_next` returnează pe rând elementele dinaintea santinelei; la destructarea guard-ului santinela este detașată. În timpul golirii, callback-urile pot doar să apeleze `push_back` sau `remove`, elementele noi ajung după santinelă și nu prelungesc runda curentă.

### Sloturi în zbor

`SlotState` este `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` sau `OrphanNotif`.

`InFlightSlot` are exact 64 de octeți, starea și marcajul de orfan sunt împachetate în același octet.

- `new`: creează un slot liber cu generația specificată.
- `arm`: slotul trece din liber în `Submitted`, înregistrând tipul operației și marcajul auxiliar.
- `register_waker` / `complete` / `complete_notif`: înregistrează wakerul, aplică finalizarea; operația în două faze trece mai întâi în `PendingNotif`, iar a doua fază finalizează și apoi trezește.
- `take_result`: după finalizare extrage codul de rezultat și indicatorul de finalizare.
- `abandon`: la abandonarea sarcinii, payload-ul este predat; payload-urile cu dimensiune de cel mult 24 de octeți și aliniere de cel mult 8 octeți sunt stocate inline, restul sunt boxate, destructorul este apelat doar când sosește finalizarea, iar returnarea `true` indică faptul că slotul poate fi eliberat imediat.
- `abandon_keep_ctx`: când kernelul încă deține structura de suprapunere a contextului, se schimbă doar starea, fără a scrie payload-ul.
- `reset_free`: golește slotul și avansează generația; când generația este epuizată, raportează că nu mai poate fi reutilizat.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: citește starea, marcajele și generația.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obțin adresa brută a contextului; `gen_raw` / `is_free_raw` citesc generația și starea de liber fără a forma referințe.

`SlotCtx` este o uniune de 32 de octeți, cu offsetul 0 suprapus peste adresa slotului.

- `empty` / `is_inline`: creează un context gol, determină dacă payload-ul poate fi stocat inline.
- `raw_ptr`: oferă platformei o vizualizare brută de 32 de octeți.
- `store_orphan` / `drop_orphan`: scrie payload-ul orfan și instalează destructorul, sau îl eliberează pe nucleul proprietar.

`SlotKey` este compus din `idx` și `r#gen`, `encode` / `decode` convertesc între un cuvânt de 64 de biți și cheie. `CompleteAction` este `None`, `Wake` sau `ReleaseSlot`.

### Placă paginată

`PagedSlab` gestionează 64 de sloturi în zbor în pagini de 4KB, `SLOT_PER_PAGE` reprezintă numărul de sloturi pe pagină, `Page` este tipul de layout al paginii, verificat la compilare ca având 4096 octeți și aliniere la 4096.

- `new` / `with_min_keep_page`: creează tabelul și stabilește numărul minim de pagini păstrate.
- `alloc` / `free`: alocă un slot încărcat și returnează cheia, sau eliberează după cheie; sloturile cu generația epuizată sunt retrase și nu mai revin în bitmap-ul de libere.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obțin după cheie un pointer brut, o vizualizare partajată sau o vizualizare exclusivă; cheile expirate returnează `None`.
- `reclaim_idle`: primește un ceas monoton în nanosecunde, eliberează paginile complet goale conform țintei EWMA și returnează numărul de pagini.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: numărul de sloturi active, numărul de pagini active, octeții ocupați și generația de pornire pentru paginile noi.

### Tabelă de pregătire

`ReadyTable` păstrează starea descriptorilor în segmente de 64 de sloturi, `READY_PER_SEG` reprezintă numărul de sloturi pe segment.

- `new` / `with_min_keep_seg`: creează tabelul și stabilește numărul minim de segmente păstrate.
- `register` / `unregister`: înregistrează descriptorul și returnează `ReadyKey`, sau anulează înregistrarea după cheie și avansează generația; slotul eliberat cel mai recent este livrat cu prioritate, restul iau cel mai mic slot liber.
- `mark_ready`: combină biții de pregătire cu indiciul de octeți disponibili pentru citire și returnează wakerii treziți pentru ambele părți, citire și scriere.
- `take_rd_hint` / `peek_rd_hint`: preia sau citește indiciul de octeți disponibili pentru citire; cheile expirate returnează `None`.
- `poll_read` / `poll_write`: dacă este deja pregătit, returnează masca din cache, altfel înregistrează wakerul curent și returnează `Pending`; cheile expirate returnează `Ready(None)`.
- `clear_ready`: elimină biții de pregătire specificați; la ștergerea bitului de citire disponibilă, se aruncă și indiciul de octeți.
- `reclaim_idle`: eliberează segmentele complet goale și returnează numărul de segmente; segmentele care conțin sloturi retrase sunt păstrate.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: pointer brut și statistici despre elementele active.

`ReadyMask` este o mulțime închisă de 4 biți (stocată ca `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` și `ERR` sunt biți fixați; `from_raw` aruncă biții necunoscuți, `raw`, `is_empty`, `has`, `has_any`, `union` și `without` oferă operații pe biți, iar `BitOr`, `BitOrAssign` și `BitAnd` sunt implementate suplimentar.

`ReadyKey` este compus din `idx` și `r#gen`, `encode` / `decode` convertesc între un cuvânt de 64 de biți și cheie. Generația nu depășește `GEN_MAX` (2³¹ − 1), iar sloturile ajunse la maxim, după retragere, nu mai sunt livrate. `ReadySlot` oferă `new`, `r#gen`, `rd_hint` și `ready_mask`.
