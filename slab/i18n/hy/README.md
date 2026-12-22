[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ռաունթայմի ցածր-հիշողության հիմնաշերտ, որն մեկ սոլի իվենտ-ցիկլի համար տրամադրում է երեք կառույց՝ թափանցիկ սպասման շղթա, էջային կառավարմամբ in-flight փորոքներ և դեսկրիպտորի պատրաստի վիճակի քեշ-աղյուսակ։

Ավարտի տիպի համակարգային կանչը վերադարձից առաջ ամբողջ ընթացքում պահում է բուֆերը և պլատֆորմային կառույցը, բայց ֆունկցիան կարող է նախ չեղարկվել. սխադարուհին պետք է նաև FIFO հերթականությամբ դատարկի արթունացուցիչները և անջրմղի կողմից միայն մեկ անգամ հաղորդվող եզրային իվենտները պահի օգտատիրոջ կողմում։ Երեք կառույցն էլ պատկանում են մեկ սոլի և չեն բաժանվում նույթերի միջև։

## Գլխավոր առանձնահատկություններ

- Թափանցիկ սպասման շղթա՝ `LinkNode`-ը զբաղեցնում է 16 բայթ, իմաստական/հետևի նշաններով և ֆիքսված շեղումով դիրքորոշվում է. շղթան չի պահում տարրերը, `DrainGuard`-ը սենտինելի միջոցով իրականացնում է վերստին ներթափանցման անվտանգ FIFO դատարկում, հրավերը կարող է շարունակել ցանցում սենտինելից հետո։
- In-flight փորոքներ՝ `InFlightSlot`-ը ճիշտ 64 բայթ է, `SlotCtx`-ը գտնվում է 0 շեղման վրա, պլատֆորմային ծածկիչ կառույցը կարող է փորոքի հասցեն ուղիղ անցնել անջրմղին։
- Օրֆան բեռնվածք՝ չեղարկման ժամանակ չափսը 24 բայթից և հարթեցումը 8 բայթից չանցնող բեռնվածքները ներդիրվում են, մնացածները փաթեթավորվում են. երկուսն էլ ազատվում են միայն ավարտի ժամանակ, փչեցումը մնում է տիրույթի սոլում։
- Էջային տախտակ՝ յուրաքանչյուր էջը 4KB է, ընդունում է 64 փորոք, երկշարքային `u64` բիտային քարտեզը մեկական `trailing_zeros`-ով գտնում է թափուր էջն ու թափուր փորոքը։
- Ինքնարտադար կտուգում՝ `PagedSlab::reclaim_idle`-ը ամբողջական թվային EWMA-ով գնահատում է ակտիվ փորոքների թիվը, ազատում է միայն լից մասկ ունեցող էջերը։
- ABA-ից պաշտպանություն՝ կտուգված էջերի ամենամեծ կոդը բարձրացնում է մոնոտոնական `gen_floor`-ը, նոր էջերը սկսվում են ավելի բարձր կոդերից, ուշ ավարտները չեն զարկում վերաօգտագործված փորոքները։
- Պատրաստի քեշ՝ `ReadySlot`-ը չի անցնում 48 բայթ, պահում է `ReadyMask`-ը, ընթեցվող բայթերի թիվն ու ընթերցման/գրվման կողմերի արթունացուցիչները. բաժնի կտուգումը նույնպես պահանջում է փորոքների ամբողջական թափուրություն։
- Մեկ համեմատությամբ կենսունակության որոշում՝ փորոքը կոդը սկզբնական տեսքով դնում է 64-բիտանի թվի ներքին 32 բիտերում, ամենաբարձր բիտը հատկացված է թափուր նշանի համար. `GEN_MAX`-ից անցնող գլխավորները նախ բացարձակվում են, մեկ համեմատությամբ որոշվում է կենսունակությունը, թափուր փորոքները, թոթափված փորոքները և թափուր հղանակի մուտքը չեն համապատասխանում ևս ոչ մի գլխավորի, ուշ իվենտներն ու կեղծ գլխավորները չեն ընդունվում։
- Վերջին փորոքների քեշ՝ վերջին հանձնված կամ ազատված փորոքը հասցեով ու գլխավորով մնում է աղյուսակում, նրա գրանցումը և ջնջումը չի կարդում հղանակը, չի հպվում բիտային քարտեզին. կապի փակման ժամանակ զարկում է ճիշտ այն քեշի տողը, որը նախապես տաքացվել է կապի ընդունման ժամանակ։
- Զրկված արտաքին կախվածություններ՝ օգտագործվում է միայն ստանդարտ գրադարանը և `hio_trait`-ի ձևաչափի պնդումները, չի ներմուծվում փական, ատոմային կամ ինտեր-սոլ բաժանվող տիպ։
- Գործարկման ժամանակի ձևաչափ՝ հիմնական կառույցների բայթային չափսն ու հարթեցումը ֆիքսված են `assert_size!` և `assert_align!`-ով։

## Ֆայլերի ձևաչափ

- `src/lib.rs`՝ մոդուլների արտահանում, հանրային տիպերը ամբողջությամբ import-վում են crate-ի արմատից։
- `src/list.rs`՝ `LinkNode`, `IntrusiveList` և `DrainGuard`։
- `src/slot.rs`՝ 64 բայթանի `InFlightSlot`, ֆունկցիոնալ կոդի գլխավորներ և Օրֆան բեռնվածքի համատեքստ։
- `src/paged.rs`՝ 4KB էջեր, երկշարքային բիտային քարտեզ և էջային կտուգում։
- `src/ready.rs`՝ 48 բայթ մինչև պատրաստի փորոք, բաժնային հղանակ և պատրաստի քեշ։
- `examples/slab_basic.rs`՝ ամբողջական աշխատող ցուցադրություն։

## Օգտագործում և ինտերֆեյս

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

Ամբողջական ցուցադրությունը տես [examples/slab_basic.rs](../../examples/slab_basic.rs)։

## Ինտերֆեյս

### Թափանցիկ շղթա

`LinkTarget`-ը ցույց է տալիս ներդիրված `LinkNode`-ի բայթային շեղումը `NODE_OFFSET`. Տարրը մուտքից հետո պետք է պահպանի ֆիքսված հասցե, ցուցադրությունը սա ապահովում է `Box` + pin-ով։

`IntrusiveList<T>`-ը չի ապրում տարրերը, միայն փոխում է հանգույցների նշանները։

- `new` / `is_empty`՝ ստեղծում է թափուր շղթա և ստուգում թափուրությունը։
- `push_back` / `push_front`՝ ավելացնում է շղթայի ավարտում կամ սկզբում, կանչողը ապահովում է, որ նպատակը ֆիքսված է և չի ներդիրված այլ շղթայում։
- `peek_front` / `peek_back`՝ կարդում է առաջին և վերջին նպատակները առանց շղթայից հեռացնելու։
- `pop_front` / `pop_back`՝ հեռացնում շղթայից և վերադարձնում է նպատակը։
- `remove`՝ հաստատուն ժամանակով հեռացնում է նշված նպատակը, չներդիրված դեպքում վերադարձնում է `false`։
- `detach_all`՝ հաստատուն ժամանակով վերցնում է ամբողջ շղթան, բնօրինակ շղթան դառնում է թափուր։
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`՝ սենտինելը շղթայի ավարտին նշում է այս փուլի դատարկման սահմանը, խլում է միայն սենտինելից առաջ տարրերը։

`DrainGuard::new`-ը շղթայի ավարտին զգալիս է սենտինել, `pop_next`-ը հերթականությամբ վերադարձնում է սենտինելից առաջ տարրերը. պաշտպանի փչեցումից հետո սենտինելը հեռացվում է։ Դատարկման ընթացքում հրավերը կարող է միայն `push_back` կամ `remove` կատարել, նոր տարրերը դնվում են սենտինելից հետո և չեն երկարեցնում այս փուլը։

### In-flight փորոքներ

`SlotState`-ը՝ `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` և `OrphanNotif`։

`InFlightSlot`-ը ֆիքսված 64 բայթ է, վիճակն ու Օրֆան նշանը սեղմված են մեկ բայթում։

- `new`՝ ստեղծում է նշված ֆունկցիոնալ կոդի թափուր փորոք։
- `arm`՝ փորոքը թափուրից անցնում է `Submitted`, գրանցում է օպերացիայի տիպն ու օգնական նշանը։
- `register_waker` / `complete` / `complete_notif`՝ գրանցում են արթունացուցիչ, կիրառում են ավարտ. երկժամային օպերացիան նախ անցնում է `PendingNotif`, երկրորդ փուլի ավարտից հետո արթունացնում է։
- `take_result`՝ ավարտից հետո հանում է արդյունքի կոդն ու ավարտի նշանը։
- `abandon`՝ ֆունկցիայի թուրքմանության ժամանակ փոխանցում է բեռնվածքը. չափսը 24 բայթից և հարթեցումը 8 բայթից չանցնող բեռնվածքները ներդիրվում են, մնացածները փաթեթավորվում են, փչեցումը տեղի է ունենում միայն ավարտի ժամանակ, վերադարձված `true`-ը նշում է, որ փորոքը կարող է անմիջապես ազատվել։
- `abandon_keep_ctx`՝ անջրմղի կողմից համատեքստի ծածկիչ կառույցը դեռ պահվում է, միայն փոխում է վիճակը, չի գրում բեռնվածքը։
- `reset_free`՝ ջնջում է փորոքն ու առաջ է տանում ֆունկցիոնալ կոդը. կոդերի ծախսի դեպքում հաղորդում է վերաօգտագործման անհնարություն։
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`՝ կարդում են վիճակը, նշանը և ֆունկցիոնալ կոդը։
- `ctx_raw_ptr` / `raw_ctx_ptr`՝ ստանում են համատեքստի իրական հասցեն. `gen_raw` / `is_free_raw` առանց հղումներ ստեղծելու կարդում են ֆունկցիոնալ կոդն ու թափուր վիճակը։

`SlotCtx`-ը 32 բայթանի կցույց (union) է, 0 շեղումը համընկնում է փորոքի հասցեի հետ։

- `empty` / `is_inline`՝ ստեղծում են թափուր համատեքստ, որոշում են, արդյուք բեռնվածքը կարո՞ղ է ներդիրվել։
- `raw_ptr`՝ տալիս է պլատֆորմի իրական 32 բայթանի տեսարանը։
- `store_orphan` / `drop_orphan`՝ գրում են Օրֆան բեռնվածքն ու տեղադրում փչեցում, կամ ազատում են տիրույթի սոլում։

`SlotKey`-ը բաղկացած է `idx` և `r#gen`-ից, `encode` / `decode` փոխանցում են 64-բիտանի թվի ու գլխավորի միջև։ `CompleteAction`-ը՝ `None`, `Wake` և `ReleaseSlot`։

### Էջային տախտակ

`PagedSlab`-ը 4KB էջերով կառավարում է 64 in-flight փորոք, `SLOT_PER_PAGE`-ը՝ էջի փորոքների թիվն է, `Page`-ը՝ էջի ձևաչափի տիպն է, գործարկման ժամանակի պնդումով՝ 4096 բայթ և 4096 հարթեցում։

- `new` / `with_min_keep_seg`՝ ստեղծում են աղյուսակն ու դնում նվազագույն պահված էջերի թիվը։
- `alloc` / `free`՝ հատում են բեռնված փորոք և վերադարձնում գլխավոր, կամ գլխավորով ազատում են. ֆունկցիոնալ կոդի ծախսի դեպքում փորոքը թոթափվում է և չի վերադառնում թափուր բիտային քարտեզ։
- `get_ptr_checked` / `get_checked` / `get_checked_mut`՝ գլխավորով ստանում են իրական հասցե, ընդհանուր տեսարան կամ մենատիրական տեսարան. ընթացքից դուրս գլխավորները վերադարձնում են `None`։
- `reclaim_idle`՝ ստանում է մոնոտոնան նանովայրկյանային ժամացույց, EWMA-ի միացմամբ ազատում է լիովին թափուր էջերը և վերադարձնում էջերի թիվը։
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`՝ ակտիվ փորոքների թիվը, ակտիվ էջերի թիվը, զբաղեցված բայթեր և նոր էջերի ֆունկցիոնալ կոդի սկզբնակետը։

### Պատրաստի աղյուսակ

`ReadyTable`-ը 64 փորոք բաժիններով պահում է դեսկրիպտորների վիճակը, `READY_PER_SEG`-ը՝ բաժնի փորոքների թիվն է։

- `new` / `with_min_keep_seg`՝ ստեղծում են աղյուսակն ու դնում նվազագույն պահված բաժինների թիվը։
- `register` / `unregister`՝ գրանցում են դեսկրիպտոր և վերադարձնում `ReadyKey`, կամ գլխավորով ջնջում և առաջ են տանում ֆունկցիոնալ կոդը. վերջին ազատված փորոքը նախապես հանձնվում է, մնացածները՝ ամենացածր թափուր փորոքը։
- `mark_ready`՝ միավորում է պատրաստի բիտերն ու ընթեցվող բայթերի ցուցումը, վերադարձնում է ընթերցման/գրվման կողմերի արթունացված արթունացուցիչները։
- `take_rd_hint` / `peek_rd_hint`՝ վերցնում կամ կարդում են ընթեցվող բայթերի ցուցումը, ընթացքից դուրս գլխավորները վերադարձնում են `None`։
- `poll_read` / `poll_write`՝ պատրաստ լինելիս վերադարձնում են քեշավորված մասկը, իսկ այլապես գրանցում են ընթացիկ արթունացուցիչը և վերադարձնում `Pending`. Ձգձգված գլխավորները վերադարձնում են `Ready(None)`։
- `clear_ready`՝ հեռացնում է նշված պատրաստի բիտը. ընթեցվող բիտի մաքրման դեպքում միաժամանակ թափում է բայթերի ցուցումը։
- `reclaim_idle`՝ ազատում է լիովին թափուր բաժինները և վերադարձնում բաժինների թիվը, թոթափված փորոքներ ունեցող բաժինները պահվում են։
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`՝ իրական հասցե և ակտիվ վիճակագրություններ։

`ReadyMask`-ը փակված 4-բիտանի բազմություն է (պահվում է `u8`-ով), `EMPTY`, `READ`, `WRITE`, `EOF` և `ERR`-ը ֆիքսված բիտեր են. `from_raw`-ը թափում է անհայտ բիտերը, `raw`, `is_empty`, `has`, `has_any`, `union` և `without`-ը տրամադրում են բիտային օպերացիաներ, ինչպես նաև փոխանցված են `BitOr`, `BitOrAssign` և `BitAnd`։

`ReadyKey`-ը բաղկացած է `idx` և `r#gen`-ից, `encode` / `decode` փոխանցում են 64-բիտանի թվի ու գլխավորի միջև։ Ֆունկցիոնալ կոդը չի անցնում `GEN_MAX`-ը (2³¹ − 1), սահմանին հասած փորոքները թոթափվում են և չեն հանձնվում։ `ReadySlot`-ը տրամադրում է `new`, `r#gen`, `rd_hint` և `ready_mask`։
