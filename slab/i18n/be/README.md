[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Нізкапамяцёвы базавы слой рантайма hio прадастаўляе адна'ядзернаму цыклу падзей тры структуры: інтрузіўны ланцуг чакання, слоты ў працэсе, якія кіруюцца старонкамі, і табліцу кэшавання стану гатоўнасці дэскрыптараў.

Сістэмныя выклікі з завяршэннем да вяртання ўвесь час утрымліваюць буфер і структуру платформы, але заданне можа быць скасавана раней; планавальнік таксама павінен вычарпаць абуджальнікі ў парадку FIFO і пакідаць на баку карыстальніка падзеі па краі, якія ядро паведамляе толькі адзін раз. Усе тры структуры належаць толькі аднаму ядру і не дзеляцца паміж патокамі.

## Асноўныя асаблівасці

- Інтрузіўны ланцуг чакання: `LinkNode` займае 16 байтаў і вызначаецца папярэднім і наступным указальнікамі і фіксаваным зрухам; ланцуг не валодае элементамі, `DrainGuard` з дапамогай сентрынела забяспечвае бяспечнае пры паўторным уваходзе FIFO-вычарпанне, а зваротны выклік можа працягваць дадаваць у чаргу пасля сентрынела.
- Слоты ў працэсе: `InFlightSlot` мае роўна 64 байты, `SlotCtx` знаходзіцца па зруху 0, а структура перакрыцця платформы можа перадаць адрас слота непасрэдна ядру.
- Арфавая нагрузка: пры скасаванні нагрузка памерам не больш за 24 байты і з выраўноўваннем не больш за 8 байтаў захоўваецца ўбудавана, астатняя нагрузка змяшчаецца ў бокс; абедзве вызваляюцца толькі пры дасягненні завяршэння, а дэструкцыя застаецца на ядры-ўладальніку.
- Пастаронкавы слэб: кожная старонка памерам 4KB змяшчае 64 слаты; двухузроўневая бітавая карта `u64` кожны раз выкарыстоўвае адзін `trailing_zeros`, каб знайсці пустую старонку і пусты слот.
- Адаптыўнае збіранне: `PagedSlab::reclaim_idle` выкарыстоўвае цэлалікавы EWMA для ацэнкі колькасці актыўных слотаў і вызваляе толькі старонкі, у якіх маска цалкам запоўнена.
- Абарона ад ABA: максімальная генерацыя вернутай старонкі падымае манатонны `gen_floor`, новыя старонкі пачынаюцца з вышэйшай генерацыі, і позняе завяршэнне не пацэліць у паўторна выкарыстаны слот.
- Кэш гатоўнасці: `ReadySlot` не перавышае 48 байтаў і захоўвае `ReadyMask`, колькасць байтаў для чытання і абуджальнікі для чытання і запісу; збіранне сегмента таксама патрабуе, каб усе слаты былі свабодныя.
- Вызначэнне жыццяздольнасці адным параўнаннем: слот змяшчае генерацыю як ёсць у малодшыя 32 біты 64-бітнага слова, а старэйшы біт пакідае як прыкмету свабоды; ключы, якія перавышаюць `GEN_MAX`, адхіляюцца адразу, і аднаго параўнання дастаткова, каб вызначыць, ці жывы слот; свабодныя слаты, выведзеныя з эксплуатацыі слаты і пустыя элементы каталога не супадаюць ні з адным ключом, таму познія падзеі і падробленыя ключы не могуць прайсці.
- Кэш апошніх слотаў: апошні выдадзены або вызвалены слот разам з адрасам і ключом застаецца ў табліцы; яго рэгістрацыя і зняцце не чытаюць каталог і не кранаюць бітавую карту; пры закрыцці злучэння трапляецца менавіта той радок кэша, які быў папярэдне прагрэты пры прыёме злучэння.
- Без знешніх залежнасцей: выкарыстоўваюцца толькі стандартная бібліятэка і сцвярджэнні аб размяшчэнні з `hio_trait`; не ўводзяцца замкі, атамарныя або між'ядравыя агульныя тыпы.
- Размяшчэнне на этапе кампіляцыі: ключавыя структуры фіксуюць памер у байтах і выраўноўванне з дапамогай `assert_size!` і `assert_align!`.

## Размяшчэнне файлаў

- `src/lib.rs`: экспарт модуляў; усе публічныя тыпы імпартуюцца з кораня crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` і `DrainGuard`.
- `src/slot.rs`: 64-байтавы `InFlightSlot`, ключ генерацыі і кантэкст арфавай нагрузкі.
- `src/paged.rs`: старонкі 4KB, двухузроўневая бітавая карта і збіранне на ўзроўні старонак.
- `src/ready.rs`: слаты гатоўнасці да 48 байтаў, каталог сегментаў і кэш гатоўнасці.
- `examples/slab_basic.rs`: поўны працаздольны дэма.

## Выкарыстанне і інтэрфейс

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

Поўнае дэма гл. у [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Інтэрфейс

### Інтрузіўны спіс

`LinkTarget` пазначае байтавы зрух `NODE_OFFSET` убудаванага `LinkNode`; пасля дадання значэння ў спіс яно павінна захоўваць фіксаваны адрас; у дэма гэта дасягаецца `Box` з pin.

`IntrusiveList<T>` не валодае элементамі і перапісвае толькі ўказальнікі вузлоў.

- `new` / `is_empty`: стварыць пусты спіс і праверыць пустату.
- `push_back` / `push_front`: даданне ў канец або пачатак спісу; выклікальнік гарантуе, што мэта фіксаваная і не ўключана ў іншыя спісы.
- `peek_front` / `peek_back`: прачытаць першую або апошнюю мэту, не вымаючы яе са спісу.
- `pop_front` / `pop_back`: выняць са спісу і вярнуць мэту.
- `remove`: за пастаянны час выняць указаную мэту; калі яна не ў спісе, вяртае `false`.
- `detach_all`: за пастаянны час забраць увесь спіс; зыходны спіс ачышчаецца.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сентрынел у канцы спісу пазначае мяжу бягучага вычарпання; вымаюцца толькі элементы перад сентрынелам.

`DrainGuard::new` замацоўвае сентрынел у канец спісу, `pop_next` па чарзе вяртае элементы перад сентрынелам; пры дэструкцыі вартаўнік здымае сентрынел. Падчас вычарпання зваротны выклік можа толькі `push_back` або `remove`; новыя элементы трапляюць пасля сентрынела і не падаўжаюць бягучы раўнд.

### Слоты ў працэсе

`SlotState` мае значэнні `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` і `OrphanNotif`.

`InFlightSlot` мае фіксаваны памер 64 байты; стан і прыкмета арфавасці спакаваны ў адзін байт.

- `new`: стварыць свабодны слот з указанай генерацыяй.
- `arm`: слот пераходзіць са свабоднага стану ў `Submitted`, запісваючы тып аперацыі і дапаможную прыкмету.
- `register_waker` / `complete` / `complete_notif`: зарэгістраваць абуджальнік і прымяніць завяршэнне; двухфазавая аперацыя спачатку пераходзіць у `PendingNotif`, а пасля завяршэння другой фазы абуджае.
- `take_result`: пасля завяршэння забраць код выніку і прыкмету завяршэння.
- `abandon`: пры адкіданні задання перадае нагрузку; нагрузка памерам не больш за 24 байты і з выраўноўваннем не больш за 8 байтаў захоўваецца ўбудавана, астатняя — у боксе; дэструкцыя адбываецца толькі пасля прыходу завяршэння; вяртанне `true` азначае, што слот можна неадкладна вызваліць.
- `abandon_keep_ctx`: калі ядро яшчэ ўтрымлівае структуру перакрыцця кантэксту, змяняецца толькі стан, а нагрузка не запісваецца.
- `reset_free`: ачысціць слот і прасунуць генерацыю; калі генерацыя вычарпана, паведамляе, што слот нельга паўторна выкарыстоўваць.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: чытанне стану, прыкмет і генерацыі.
- `ctx_raw_ptr` / `raw_ctx_ptr`: атрымаць сыры адрас кантэксту; `gen_raw` / `is_free_raw` чытаюць генерацыю і стан свабоды без стварэння спасылкі.

`SlotCtx` — 32-байтавы аб'яднанне (union), зрух 0 супадае з адрасам слота.

- `empty` / `is_inline`: стварыць пусты кантэкст, вызначыць, ці можа нагрузка быць убудаванай.
- `raw_ptr`: сыры 32-байтавы від, які перадаецца платформе.
- `store_orphan` / `drop_orphan`: запісаць арфавую нагрузку і ўсталяваць дэструктар або вызваліць яе на ядры-ўладальніку.

`SlotKey` складаецца з `idx` і `r#gen`; `encode` / `decode` пераўтвараюць паміж 64-бітным словам і ключом. `CompleteAction` — гэта `None`, `Wake` і `ReleaseSlot`.

### Пастаронкавы слэб

`PagedSlab` кіруе 64 слоты ў працэсе праз старонкі па 4KB; `SLOT_PER_PAGE` — колькасць слотаў на старонку; `Page` — тып размяшчэння старонкі, які на этапе кампіляцыі сцвярджаецца як 4096 байтаў і выраўноўванне 4096.

- `new` / `with_min_keep_page`: стварыць табліцу і задаць мінімальную колькасць старонак, якія захоўваюцца.
- `alloc` / `free`: выдзеліць ужо загружаны слот і вярнуць ключ або вызваліць па ключы; слот з вычарпанай генерацыяй выходзіць з эксплуатацыі і больш не вяртаецца ў бітавую карту свабодных.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: па ключы атрымаць сыры ўказальнік, агульнае прадстаўленне або выключнае прадстаўленне; састарэлы ключ вяртае `None`.
- `reclaim_idle`: прымае манатонны гадзіннік у нанасекундах, вызваляе цалкам пустыя старонкі паводле мэтавага значэння EWMA і вяртае колькасць старонак.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: колькасць актыўных слотаў, колькасць актыўных старонак, занятыя байты і пачатковая генерацыя новых старонак.

### Табліца гатоўнасці

`ReadyTable` захоўвае стан дэскрыптараў у сегментах па 64 слаты; `READY_PER_SEG` — колькасць слотаў на сегмент.

- `new` / `with_min_keep_seg`: стварыць табліцу і задаць мінімальную колькасць сегментаў, якія захоўваюцца.
- `register` / `unregister`: зарэгістраваць дэскрыптар і вярнуць `ReadyKey` або зняць рэгістрацыю па ключы і прасунуць генерацыю; нядаўна вызваленыя слаты выдаюцца ў першую чаргу, астатнія бяруцца з найніжэйшага свабоднага слота.
- `mark_ready`: аб'ядноўвае біты гатоўнасці і падказку аб колькасці байтаў для чытання, вяртае абуджальнікі, абуджаныя на баках чытання і запісу.
- `take_rd_hint` / `peek_rd_hint`: забраць або прачытаць падказку аб байтах для чытання; састарэлы ключ вяртае `None`.
- `poll_read` / `poll_write`: калі ўжо гатова, вяртае кэшаваную маску; інакш рэгіструе бягучы абуджальнік і вяртае `Pending`; састарэлы ключ вяртае `Ready(None)`.
- `clear_ready`: выдаліць указаны біт гатоўнасці; пры ачыстцы біта чытання адначасова адкідаецца падказка аб байтах.
- `reclaim_idle`: вызваляе цалкам пустыя сегменты і вяртае колькасць сегментаў; сегменты з выведзенымі з эксплуатацыі слотамі захоўваюцца.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: сыры ўказальнік і статыстыка актыўнасці.

`ReadyMask` — закрытае мноства з 4 бітаў (захоўваецца ў `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` і `ERR` — фіксаваныя біты; `from_raw` адкідае невядомыя біты; `raw`, `is_empty`, `has`, `has_any`, `union` і `without` забяспечваюць бітавыя аперацыі; акрамя таго, рэалізаваны `BitOr`, `BitOrAssign` і `BitAnd`.

`ReadyKey` складаецца з `idx` і `r#gen`; `encode` / `decode` пераўтвараюць паміж 64-бітным словам і ключом. Генерацыя не перавышае `GEN_MAX` (2³¹ − 1); слаты, якія дасягнулі верхняй мяжы, пасля вываду з эксплуатацыі больш не выдаюцца. `ReadySlot` прадастаўляе `new`, `r#gen`, `rd_hint` і `ready_mask`.
