[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Основни слој ниске меморије `hio` раунтрайма; обезбеђује једнојезграној петљи догађаја три структуре: интрузивне ланце чекања, слотове у току управљане по страницама и таблу за кеширање стања спремноста дескриптора.

Системски позиви типа завршетка држе буфер и платформске структуре све до повратка, али задатак може бити претходно поништен; планирач такође мора да исцрпи будиоце по FIFO редоследу и на корисничкој страни задржи ивичне догађаје које језгро извештава само једном. Све три структуре припадају једној језгри и не деле се преко нити.

## Основне карактеристике

- Интрузивни ланци чекања: `LinkNode` заузима 16 бајтова, лоциран преко претходног и следећег показатеља и фиксне померајке; листа не поседује елементе, `DrainGuard` користи сентинел за безбедно против реентрантности FIFO исцеђивање, позивне функције могу и даље улазити у ланац након сентинела.
- Слотови у току: `InFlightSlot` тачно 64 бајта, `SlotCtx` је на померају 0, платформска надлежна структура може адресу слота директно предати језгру.
- Сирочани терет: при поништавању, терет величине до 24 бајта и поравнања до 8 бајтова чува се унакрсно, остали се пакују у кутију; оба се ослобађају тек када стигне завршетак, деструктори остају на власничкој језгри.
- Страницирани плоча: 4KB по страници, 64 слота по страници, двострука `u64` битмапа користи по један `trailing_zeros` за проналажење празне стране и празног слота.
- Адаптивни повраћај: `PagedSlab::reclaim_idle` користи цео-бројни EWMA за процену броја активних слотова, ослобађа само стране чија је маска потпуно испуњена.
- Заштита од ABA: максимум генерација повучених страна подиже монотони `gen_floor`, нове стране крећу од више генерације, касни завршеци не погађају поново коришћене слотове.
- Кеш спремноста: `ReadySlot` до 48 бајтова, чува `ReadyMask`, број читаних бајтова и будиоце са читачке и уписивачке стране; повраћај сегмента такође захтева потпуно празан слот.
- Провера живота једним поређењем: слот уграђује генерацију у нижих 32 бита 64-битне речи, највиши бит је резервисан као маркер слободног; кључеви преко `GEN_MAX` се одбацују унапред, једно поређење одређује живот, слободни слотови, повучени слотови и празне ставке директоријума не одговарају ни једном кључу, касни догађаји и лажни кључи не могу ући.
- Кеш најскоријег слота: најскорије достављени или ослобођени слот остаје у табли са адресом и кључем; његова регистрација и дерегистратција не читају директоријум нити додирују битмапу; при затварању везе погађа се баш кеш-линија подигрена при прихватању везе.
- Без спољних зависности: користи само стандардну библиотеку и тврдње о распореду из `hio_trait`, не уводи браве, атомске операције нити дељене типове преко језгри.
- Компилациони распоред: кључне структуре имају фиксну величину и поравнање у бајтовима преко `assert_size!` и `assert_align!`.

## Распоред фајлова

- `src/lib.rs`: извоз модула, сви јавни типови се увозе из корена crate-а.
- `src/list.rs`: `LinkNode`, `IntrusiveList` и `DrainGuard`.
- `src/slot.rs`: 64-бајтни `InFlightSlot`, кључеви генерације и контекст сирочаног терета.
- `src/paged.rs`: 4KB стране, двострука битмапа и повраћај на нивоу страна.
- `src/ready.rs`: спремни слотови до 48 бајтова, директоријум сегмената и кеш спремноста.
- `examples/slab_basic.rs`: потпун изводљиви пример.

## Коришћење и интерфејс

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

Потпун пример погледати у [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Интерфејс

### Интрузивна листа

`LinkTarget` наводи померај у бајтовима `NODE_OFFSET` уграђеног `LinkNode`; чим вредност уђе у ланац, мора задржати фиксну адресу, пример то остварује преко `Box`-а и пин-а.

`IntrusiveList<T>` не поседује елементе, само преписује показатеље чворова.

- `new` / `is_empty`: креирање празне листе и провера празности.
- `push_back` / `push_front`: улазак у ланац на крај или почетак, позивац гарантује да је циљ фиксан и да није уланчан у другу листу.
- `peek_front` / `peek_back`: читање првог/последњег циља без одлаза из ланца.
- `pop_front` / `pop_back`: одлазак из ланца и повратак циља.
- `remove`: отклањање датог циља за константно време, враћа `false` ако није уланчан.
- `detach_all`: одвојка целог ланца за константно време, оригинална листа се испразни.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сентинел на крају ланца означава границу овог исцеђивања, извлаче се само елементи пре сентинела.

`DrainGuard::new` причвршћује сентинел на крај ланца, `pop_next` узастопно враћа елементе пре сентинела; деструктор гарда уклони сентинел. Током исцеђивања позивне функције могу само `push_back` или `remove`, нови елементи летијају након сентинела и не продужавају ову рунду.

### Слотови у току

`SlotState` је `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` и `OrphanNotif`.

`InFlightSlot` је фиксно 64 бајта, стање и сирочани маркер су упаковани у исти бајт.

- `new`: креира слободан слот са датом генерацијом.
- `arm`: слот прелази из слободног у `Submitted`, бележи тип операције и помоћни маркер.
- `register_waker` / `complete` / `complete_notif`: регистрација будилаца, примена завршетка; двоструке операције прво улазе у `PendingNotif`, завршетак друге фазе буди.
- `take_result`: након завршетка извлачи код резултата и ознаку завршетка.
- `abandon`: предаје терет када се задатак одбаци; терет величине до 24 бајта и поравнања до 8 бајтова чува се унакрсно, остали у кутији, деструктор се извршава тек на завршетку, враћа `true` што значи да се слот може одмах ослободити.
- `abandon_keep_ctx`: када језгро још држи контекстну надлежну структуру, мења само стање, не уписује терет.
- `reset_free`: испразни слот и помера генерацију; када генерација исцрпи, пријави немогућност поновног коришћења.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: читање стања, маркера и генерације.
- `ctx_raw_ptr` / `raw_ctx_ptr`: преузимање сирове адресе контекста; `gen_raw` / `is_free_raw` читају генерацију и стање слободног без формирања референце.

`SlotCtx` је 32-бајтна унија, померај 0 поклапа се са адресом слота.

- `empty` / `is_inline`: креирање празног контекста, одређивање да ли терет може бити унакрсно.
- `raw_ptr`: сирови 32-бајтни поглед за платформу.
- `store_orphan` / `drop_orphan`: уписује сирочани терет и инсталира деструктор, или ослобађа на власничкој језгри.

`SlotKey` састављен од `idx` и `r#gen`, `encode` / `decode` конвертују између 64-битне речи и кључа. `CompleteAction` је `None`, `Wake` и `ReleaseSlot`.

### Страницирани плоча

`PagedSlab` управља 64 слотова у току у страницама од 4KB, `SLOT_PER_PAGE` је број слотова по страници, `Page` је тип распореда стране, компилациона тврдња да је 4096 бајтова и поравнање 4096.

- `new` / `with_min_keep_page`: креирање табле и постављање минималног броја страна за задржавање.
- `alloc` / `free`: доделује учитан слот и враћа кључ, или ослобађа по кључу; слотови исцрпљене генерације се повлаче и више не враћају у битмапу слободних.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: према кључу преузима сирови показатељ, заједнички или ексклузивни поглед; истекли кључеви враћају `None`.
- `reclaim_idle`: прима монотони наносекундни сат, по EWMA циљу ослобађа потпуно празне стране и враћа број страна.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: број активних слотова, број активних страна, заузимање у бајтовима и почетна генерација нових страна.

### Табла спремноста

`ReadyTable` чува стање дескриптора у сегментима од 64 слота, `READY_PER_SEG` је број слотова по сегменту.

- `new` / `with_min_keep_seg`: креирање табле и постављање минималног броја сегмената за задржавање.
- `register` / `unregister`: региструје дескриптор и враћа `ReadyKey`, или дерегиструје по кључу и помера генерацију; најскорије ослобођени слот има предност за достава, остали узимају најнижи слободан слот.
- `mark_ready`: споја битове спремноста и подсказ о броју читаних бајтова, враћа будиоце са читачке и уписивачке стране који су буди.
- `take_rd_hint` / `peek_rd_hint`: узима или чита подсказ о читањим бајтовима, истекли кључеви враћају `None`.
- `poll_read` / `poll_write`: ако је спремно враћа кеш маску, иначе региструје тренутног будилаца и враћа `Pending`; истекли кључеви враћају `Ready(None)`.
- `clear_ready`: уклања дати бит спремноста; уклањањем читачког бита истовремено се одбацује подсказ о бајтовима.
- `reclaim_idle`: ослобађа потпуно празне сегменте и враћа број сегмената, сегменти са повученим слотовима се задржавају.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: сирови показатељи и статистика активности.

`ReadyMask` је затворен 4-битни скуп (чуван као `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` и `ERR` су фиксни битови; `from_raw` одбацује непознате битове, `raw`, `is_empty`, `has`, `has_any`, `union` и `without` пружају бит-операције, додатно имплементирају `BitOr`, `BitOrAssign` и `BitAnd`.

`ReadyKey` састављен од `idx` и `r#gen`, `encode` / `decode` конвертују између 64-битне речи и кључа. Генерација не прелази `GEN_MAX` (2³¹ − 1), слотови који стигну до врха се повлаче и више се не достављају. `ReadySlot` пружа `new`, `r#gen`, `rd_hint` и `ready_mask`.
