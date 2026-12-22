[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Нискомемориски основен слој на извршното време hio, кој на еднојадрената јамка на настани ѝ обезбедува три структури: интрузивен синџир на чекање, слотови во тек управувани со страници и табела што ја кешира состојбата на подготвеност на дескрипторите.

Системските повици од типот на завршување ги држат баферот и платформската структура сè до враќањето, но задачата може претходно да биде откажана; распоредувачот исто така мора по FIFO редослед да ги испразни разбудниците и да ги задржи на корисничката страна рабните настани што јадрото ги пријавува само еднаш. Трите структури припаѓаат само на едно јадро и не се споделуваат меѓу нишки.

## Клучни карактеристики

- Интрузивен синџир на чекање: `LinkNode` зафаќа 16 бајти и се лоцира преку покажувачи напред/назад и фиксен офсет; листата не ги поседува елементите, а `DrainGuard` со сентинел имплементира безбедно за реентранција FIFO испразнување, при што повратните повици можат да продолжат да се вметнуваат по сентинелот.
- Слот во тек: `InFlightSlot` е точно 64 бајти, `SlotCtx` се наоѓа на офсет 0, а структурата за покривање на платформата може адресата на слотот директно да му ја предаде на јадрото.
- Орфански товар: при откажување, товарите со големина до 24 бајти и порамнување до 8 бајти се чуваат инлајн, останатите товари се боксирани; и двете се ослободуваат дури кога ќе пристигне завршувањето, а деструкцијата останува на сопственичкото јадро.
- Странична плоча: секоја страница е 4KB и собира 64 слота, двостепената `u64` бит-мапа, со по едно `trailing_zeros`, пронаоѓа слободна страница и слободен слот.
- Адаптивно ослободување: `PagedSlab::reclaim_idle` со целобројна EWMA го проценува бројот на активни слотови и ослободува само страници чијашто маска е целосно полна.
- Заштита од ABA: максималната генерација на рециклирана страница го подига монотониот `gen_floor`, новите страници почнуваат од повисока генерација, а задоцнетото завршување нема да погоди реупотребен слот.
- Кеш за подготвеност: `ReadySlot` не е поголем од 48 бајти и чува `ReadyMask`, број на читливи бајти и разбудници за двете страни, читање и пишување; ослободувањето на сегменти исто така бара слотовите да бидат целосно празни.
- Проверка на живост со една споредба: слотот ја става генерацијата така како што е во ниските 32 бита од 64-битниот збор, а највисокиот бит е оставен како маркер за слободен слот; клучевите над `GEN_MAX` се однапред одбиени, една споредба е доволна за да се утврди дали е жив, слободните слотови, пензионираните слотови и празните записи во директориумот не се совпаѓаат со ниту еден клуч, а задоцнетите настани и фалсификуваните клучеви не можат да влезат.
- Кеш на најскорешниот слот: најскорешниот доделен или ослободен слот, заедно со адресата и клучот, останува во табелата; неговото регистрирање и одрегистрирање не чита директориум и не допира бит-мапа; при затворање на врската се погодува токму онаа кеш-линија што била загреана при прифаќањето на врската.
- Без надворешни зависности: се користат само стандардната библиотека и тврдењата за распоред на `hio_trait`; не се воведуваат брави, атомици или типови споделени меѓу јадра.
- Распоред во време на компилација: клучните структури имаат фиксна големина во бајти и порамнување преку `assert_size!` и `assert_align!`.

## Распоред на датотеки

- `src/lib.rs`: извоз на модули; јавните типови се увезуваат од коренот на crate-от.
- `src/list.rs`: `LinkNode`, `IntrusiveList` и `DrainGuard`.
- `src/slot.rs`: 64-бајтен `InFlightSlot`, клуч со генерација и контекст на орфански товар.
- `src/paged.rs`: страници од 4KB, двостепена бит-мапа и ослободување на ниво на страница.
- `src/ready.rs`: слотови за подготвеност до 48 бајти, директориум на сегменти и кеш за подготвеност.
- `examples/slab_basic.rs`: целосен извршлив демонстрациски пример.

## Употреба и интерфејс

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

Целосниот демонстрациски пример е во [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Интерфејс

### Интрузивна листа

`LinkTarget` го означува бајтниот офсет `NODE_OFFSET` на вградениот `LinkNode`; штом вредноста еднаш се стави во листата, таа мора да ја задржи фиксната адреса, а демонстрацијата тоа го постигнува со `Box` плус pin.

`IntrusiveList<T>` не ги поседува елементите, туку само ги менува покажувачите на јазлите.

- `new` / `is_empty`: создавање празна листа и проверка дали е празна.
- `push_back` / `push_front`: вметнување на крајот или на почетокот; повикувачот гарантира дека целта е фиксна и не е поврзана во друга листа.
- `peek_front` / `peek_back`: читање на првата или последната цел без отстранување од листата.
- `pop_front` / `pop_back`: отстранување од листата и враќање на целта.
- `remove`: отстранување на наведената цел во константно време; ако не е во листата, се враќа `false`.
- `detach_all`: одземање на целата листа во константно време; оригиналната листа се исчистува.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сентинелот на крајот од листата ја означува границата на ова испразнување и се извлекуваат само елементите пред сентинелот.

`DrainGuard::new` закачува сентинел на крајот од листата, а `pop_next` по ред ги враќа елементите пред сентинелот; при уништувањето на чуварот (guard) сентинелот се отстранува. За време на испразнувањето, повратните повици можат само да повикаат `push_back` или `remove`; новите елементи се сместуваат по сентинелот и не ја продолжуваат оваа рунда.

### Слотови во тек

`SlotState` е `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` и `OrphanNotif`.

`InFlightSlot` е фиксно 64 бајти, а состојбата и орфанската ознака се спакувани во истиот бајт.

- `new`: создава слободен слот со наведената генерација.
- `arm`: слотот преминува од слободен во `Submitted` и ги запишува типот на операција и помошната ознака.
- `register_waker` / `complete` / `complete_notif`: регистрирање на разбудник, примена на завршување; кај двоефазните операции прво се преминува во `PendingNotif`, а по завршувањето на втората фаза се разбудува.
- `take_result`: по завршувањето ги зема кодот на резултатот и ознаката за завршување.
- `abandon`: кога задачата се отфрла, товарот се предава; товарите со големина до 24 бајти и порамнување до 8 бајти се чуваат инлајн, останатите се боксираат, се уништуваат дури кога ќе пристигне завршувањето; враќа `true` ако слотот може веднаш да се ослободи.
- `abandon_keep_ctx`: кога јадрото сè уште ја држи структурата за покривање на контекстот, се менува само состојбата, а товарот не се запишува.
- `reset_free`: го исчистува слотот и ја напредува генерацијата; кога генерацијата ќе се исцрпи, се известува дека не може повторно да се користи.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ги читаат состојбата, ознаките и генерацијата.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ја добиваат суровата адреса на контекстот; `gen_raw` / `is_free_raw` ја читаат генерацијата и состојбата на слободност без да создаваат референци.

`SlotCtx` е 32-бајтна унија; на офсет 0 се совпаѓа со адресата на слотот.

- `empty` / `is_inline`: создавање празен контекст и проверка дали товарот може да биде инлајн.
- `raw_ptr`: суров 32-бајтен поглед што му се предава на платформата.
- `store_orphan` / `drop_orphan`: запишување на орфански товар и поставување деструктор, или ослободување на сопственичкото јадро.

`SlotKey` се состои од `idx` и `r#gen`, а `encode` / `decode` конвертираат помеѓу 64-битен збор и клуч. `CompleteAction` е `None`, `Wake` или `ReleaseSlot`.

### Странична плоча

`PagedSlab` управува со 64-те слота во тек преку страници од 4KB; `SLOT_PER_PAGE` е бројот на слотови по страница, `Page` е типот на распоредот на страницата, а тврдењата во време на компилација гарантираат 4096 бајти и порамнување на 4096.

- `new` / `with_min_keep_page`: создавање табела и поставување на минималниот број страници што се задржуваат.
- `alloc` / `free`: распределува веќе вчитан слот и враќа клуч, или ослободува по клуч; слотовите со исцрпена генерација се пензионираат и повеќе не се враќаат во бит-мапата на слободни слотови.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: по клуч добиваат суров покажувач, споделен или ексклузивен поглед; за застарен клуч се враќа `None`.
- `reclaim_idle`: прима монотон часовник во наносекунди, според целта на EWMA ослободува целосно празни страници и враќа број на страници.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: број на активни слотови, број на активни страници, зафатени бајти и почетна генерација за новите страници.

### Табела за подготвеност

`ReadyTable` ја чува состојбата на дескрипторите во сегменти од 64 слота, а `READY_PER_SEG` е бројот на слотови по сегмент.

- `new` / `with_min_keep_seg`: создавање табела и поставување на минималниот број сегменти што се задржуваат.
- `register` / `unregister`: регистрирање дескриптор и враќање на `ReadyKey`, или одрегистрирање по клуч и напредување на генерацијата; најскорешниот ослободен слот се доделува прв, а останатите го земаат најнискиот слободен слот.
- `mark_ready`: ги спојува битовите за подготвеност и наговестувањето за бројот на читливи бајти и ги враќа разбудниците разбудени на двете страни, читање и пишување.
- `take_rd_hint` / `peek_rd_hint`: го земаат или читаат наговестувањето за читливи бајти; за застарен клуч се враќа `None`.
- `poll_read` / `poll_write`: ако веќе е подготвено, се враќа кешираната маска; инаку се регистрира тековниот разбудник и се враќа `Pending`; за застарен клуч се враќа `Ready(None)`.
- `clear_ready`: го отстранува наведениот бит за подготвеност; при чистење на битот за читливост истовремено се отфрла наговестувањето за бајти.
- `reclaim_idle`: ослободува целосно празни сегменти и враќа број на сегменти; сегментите што содржат пензионирани слотови се задржуваат.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: суров покажувач и статистики за активност.

`ReadyMask` е затворено множество од 4 бита (се чува како `u8`), а `EMPTY`, `READ`, `WRITE`, `EOF` и `ERR` се фиксни битови; `from_raw` ги отфрла непознатите битови, `raw`, `is_empty`, `has`, `has_any`, `union` и `without` обезбедуваат битови операции, а дополнително се имплементирани `BitOr`, `BitOrAssign` и `BitAnd`.

`ReadyKey` се состои од `idx` и `r#gen`, а `encode` / `decode` конвертираат помеѓу 64-битен збор и клуч. Генерацијата не го надминува `GEN_MAX` (2³¹ − 1); слотот што ќе го достигне максимумот се пензионира и повеќе не се доделува. `ReadySlot` ги обезбедува `new`, `r#gen`, `rd_hint` и `ready_mask`.
