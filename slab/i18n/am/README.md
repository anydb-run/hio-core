# hio_slab

የhio የሚሠራ መዋቅር የዝቅተኛ ሜሞሪ መሠረታዊ ንብርብር፤ ለአንድ-ኮር ኢቨንት ሉፕ ጣልቃ-ገብ የመጠበቂ ሰንሰለት፣ በገጽ ማከፋፈል የሚያስተዳድሩ በመንገድ ላይ ያሉ ስሎቶች፣ በዳርቻ የሚሠሩ የኋላ-ወገን የጋራ ዝግጁነት ቁልፎች እና የሲግናል ምዝገባ ስሎት ሰንጠረዥ ይሰጣል።

የተጠናቀቁ የስርዓት ጥሪዎች ከመመለሳቸው በፊት ባፈሩንና የፕላትፎም መዋቅሮችን ይይዛሉ፤ ተግባሩ ግን ከዚያ በፊት ሊሰረዝ ይችላል። ሰርጦቹም የሚነቃቁትን በመጀመሪያ-ገቢ-መጀመሪያ-ወጪ ሥርዓት ማጥራትና ከርከል አንድ ጊዜ ብቻ የሚዘገበውን የዳርቻ ኢቨንት በተጠቃሚው ወገን ማቆየት አለባቸው። እነዚህ መዋቅሮች ሁሉ ለአንድ ኮር ብቻ የሚመደቡ ሲሆን በቲራድዎች መካከል አይካፈሉም።

## የአፈጻጸም ግምገማ

${ ./bench.md }

## ዋና ባሕሪያት

- ገባር የመጠባበቂያ ሰንሰለት፡ `LinkNode` 16 ባይቶችን ይይዛል፤ አቀማመጡ በፊትና በኋላ ጠቋሚዎችና በቋሚ ኦፍሰት ይወሰናል፤ ሰንሰለቱ ንጥሎችን አይይዝም፣ `DrainGuard` ደግሞ ሰንቲነል በመጠቀም ለዳግም መግባት ደህንነቱ የተጠበቀ፣ በመጀመሪያ-የገባ-መጀመሪያ-የሚወጣ ቅደም ተከተል ማሟጠጥ ያደርጋል፤ መላሽ ጥሪዎች ከሰንቲነሉ በኋላ ማስገባትን መቀጠል ይችላሉ。
- በሂደት ላይ ያለ ስሎት፡ `InFlightSlot` በትክክል 64 ባይት ነው፣ `SlotCtx` በኦፍሰት 0 ይገኛል፤ የመድረክ ኦቨርሌይ አወቃቀሩ የስሎቱን አድራሻ በቀጥታ ለኮርነሉ መስጠት ይችላል。
- ወላጅ-አልባ ጭነቶች፡ ሲሰረዝ፣ መጠናቸው ከ24 ባይት እና አሰላለፋቸው ከ8 ባይት የማይበልጡ ጭነቶች ኢንላይን ይቀመጣሉ፣ ቀሪዎቹ ደግሞ በሳጥን ውስጥ ይቀመጣሉ፤ ሁለቱም ማጠናቀቂያው ሲደርስ ብቻ ይለቀቃሉ፤ ማጥፋታቸውም አሁን በባለቤቱ ኮር ላይ ይከናወናል。
- የገጽ ሰሌዳ፦ እያንዳንዱ ገጽ 4KB ሲሆን 64 ስሎቶችን ይይዛል፤ `hio_trait::BitDir` የመጀመሪያውን ቢትማፕ በቀጥታ ያካትታል፣ እናም ባዶ ገጽንና ባዶ ስሎትን ለማግኘት `trailing_zeros`ን በየጊዜው ይጠቀማል።
- ራስን ለማላመድ የሚመለስ ማገገሚያ፦ `PagedSlab::reclaim_idle` የሚንቀሳቀሱ ስሎቶችን ብዛት ለመገመት `hio_trait::EwmaWatermark`ን ይጠቀማል፣ ማስክ ሙሉ የሆኑ ገጾችን ብቻ ይለቃል።
- ከABA መከላከያ፦ ባዶ የሆኑ ገጾችን ሲያገግም `gen_floor`ን በዞር ሕግ መሠረት ወደፊት ያስገፋል፤ አዳዲስ ገጾችም ከተዘመነው ኮድ ጀምረው ይጀምራሉ፣ ስለዚህ የዘገየ የማጠናቀቂያ ሂደት የተጠቀሰውን ስሎት አይመታም።
- በዘርፍ የተከፋፈለ ጥቅጥቅ ያለ ስሎት ሰንጠረዥ፦ `GenSlab<T>` እሴቶችን ጥቅጥቅ ለማከማቸት `entry_li`ን ይጠቀማል፤ ባዶ ኢንዴክሶችም እንደ ሰንሰለት በባዶ ስሎቶቹ ውስጥ ይገናኛሉ። የ`u64` ጭነት ሲሆን በእያንዳንዱ ስሎት 16 ባይቶች ብቻ ይወስዳል፤ ቁልፎችንም በO(1) ጊዜ ይተነትናል። `iter` / `iter_mut` ቁልፎቹን ጨምሮ ይዘርጋሉ፤ ኮዱ ከከፍተኛው ደረጃ ሲያልፍ ወደ 1 ይዞራል፣ ስሎቶቹም ሁልጊዜ እንደገና ሊጠቀሙ ይችላሉ። `reset` / `drain` ለእያንዳንዱ ኢንዴክስ የተለየ ቀጣይ ዘርፍ ይጠብቃሉ፤ እንደገና ሲገነባ የቀድሞው ቁልፍ ይሰረዛል።
- ጠፍጣፋ ስሎት ሰንጠረዥ፦ `Slab<T>` ለአድራሻ `u32` ኢንዴክሶችን ይጠቀማል፣ እሴቶቹም ተከታታይ ሆነው ይከማቻሉ፤ ባዶ ኢንዴክሶች በባዶ ስሎቶቹ ውስጥ እንደ ሰንሰለት ይገናኛሉ፣ ሲካተትም ቀረባውን ባዶ ቦታ ደጋግሞ ይጠቀማል። ሃንድል ኮድ አይይዝም፤ በከዚያ በፊት በሚኖር የማጣሪያ ቆጠራ የሚጠበቀውን ባለቤት ይሰጣል፣ በተረጋጋ ሁኔታም አዲስ ማከማቻ አይፈጥርም።
- ደካማ ሆክ ሰንጠረዥ፦ `WeakHookList<T>` ደካማ ሆኮችን ወደ ደጋግሞ ለመጠቀም የሚዘጋጁ ጠንካራ ሃንድል ባፈሮች ይለውጣቸዋል፤ በተረጋጋ የዙር ሁኔታ ማከማቻ አይፈጥርም። `take_live` / `give_back` ኮልባኮቹን ከማግዘት ውጭ እንዲሠሩ ያስችላሉ፤ `has_reclaim`ም ባዶው ዑደት አሁንም ማነቃቂያ መላክ እንዳለበት እንዲወስን ያደርጋል።
- የባፈር ማገገሚያ ጠባቂ፦ `RawGuard` እና የተለያዩ የዓይነት ጠባቂዎች በ`hio_trait` ውስጥ ይገኛሉ፤ በዲስትራክተር ወይም በግልጽ ማገገሚያ ጊዜ ቶከኑን እንደገና ይገነባሉ። ስሎት ሰንጠረዡ ራሱ በባፈር ውሎች ላይ የተመሠረተ አፈጻጸም አይፈልግም።
- የተዘገየ የሥራ ተራ፦ `DeferQueue<O, T>` በዚህ ኮር ለመስራት ለቀረቡት ነገሮች `RefCell`ን ይጠቀማል፤ ሃንድሉ በሉፑ ውስጥ ሲያገኘው ሲወድቅ የማስለቀቂያ ሥራውን ወደ ቀጣዩ ዙር ይላካል። ሲጣራ መጀመሪያ መላው ተራ ይወሰዳል፤ ኮልባኩም እንደገና ወደ ተራው ሊካተት ይችላል።
- ዝግጁነት ቁልፍ፦ `ReadyKey` የስሎት ኢንዴክስንና ኮዱን በአንድ 64-ቢት ቃል ውስጥ ይጫናል፤ `encode` / `decode` በepoll `udata`፣ kqueue `udata` እና የማጠናቀቂያ ቁልፎች መካከል የሚካፈል ABI ነው። `GEN_MAX` እና `READY_PER_SEG` የኮዱን ከፍተኛ ወሰን እና በእያንዳንዱ ክፍል ያሉትን የስሎት ብዛት ይወስናሉ።
- የሲግናል ስሎት ሰንጠረዥ፦ `SignalTable` ባዶ ስሎቶችን ለመጠቀም 8-ባይት `ReadyKey`ን ይጠቀማል፤ በሲግናል ዓይነት መሠረት በዚህ ኮር ላይ የarm ቆጠራን ይይዛል፣ እንዲሁም ለመላክ ለቀረቡ ሲግናሎች፣ ስህተቶችና አነቃቂዎችን ያስቀምጣል። ለማስለቀቅ አንድ ፍለጋ ብቻ ይበቃል።
- ለመሸከም የሚችል መሠረት፦ `#![no_std]` + `alloc` በመጠቀም ይኮዳል፤ ከ`hio_trait` በስተቀር ምንም መቆለፊያ፣ አቶሚክ ወይም በኮሮች መካከል የሚካፈል ዓይነት አያስገባም። Unix እና Windows ብቻ የፕላትፎም ማከማቻና የቫርቹዋል ሜሞሪ ማቅረብ ይጠቀማሉ፤ ኦፕሬቲንግ ሲስተም የሌለው ግብ ግን ወደ አጠቃላይ ማከማቻ ይመለሳል።
- በገጽ የተከፋፈለ የዘርፍ ኦብጀክት ስሎት ሰንጠረዥ፦ `PagedGenSlab<T>` የማንኛውም ዓይነት `T`ን ለማከማቸት `[MaybeUninit<T>; 64]`፣ 64-ቢት የመጠቀም ቢትማፕ `occ` እና የደረጃ ቢትማፕ `hole`（`BitDir`）ይጠቀማል፤ ይህም የ`Option<T>` ልዩነት መወሰኛ ወጪን ያስወግዳል። `reclaim_idle` ከ`PagedSlab` ጋር EWMA የውሃ ደረጃን ይካፈላል፤ በድንገተኛ ጫና በኋላም ገጾችን ወዲያውኑ ደጋግሞ ሳይከፍትና ሳይዘጋ ይጠብቃቸዋል።
- የኮምፓይል ጊዜ አቀማመጥ፡ የቁልፍ አወቃቀሮች የባይት መጠናቸውና አሰላለፋቸው በ `assert_size!` እና በ `assert_align!` ቋሚ ይደረጋል。

## የባህሪያት መቆለፊያዎች

- `std`（የነባሪ）፦ `hio_trait/std`ን ብቻ ያስተላልፋል፤ የአስተናጋጁ የግንባታ ባህሪያት አይለወጡም።
- የነባሪ ባህሪያትን ከዘጋ በኋላ፣ crateው `#![no_std]` + `alloc` በመጠቀም ይኮዳል፤ በ`target_os = "none"` ላይም እንደገና ሊጠቀም ይችላል። የፕላትፎም የቫርቹዋል ሜሞሪ ማቅረብ ወደ አጠቃላይ ማከማቻ ይመለሳል።

## የፋይል አቀማመጥ

- `src/lib.rs`፡ የሞጁል ውጭ መላኪያዎች፤ ሁሉም ሕዝባዊ ዓይነቶች ከ crate ሥር ይገባሉ。
- `src/list.rs`፡ `LinkNode`፣ `IntrusiveList` እና `DrainGuard`。
- `src/slot.rs`፡ 64 ባይት `InFlightSlot`፣ የትውልድ ቁልፍና የወላጅ-አልባ ጭነት አውድ。
- `src/paged.rs`፡ 4KB ገጾች፣ ሁለት-ደረጃ ቢትካርታና በገጽ ደረጃ መልሶ ማግኘት。
- `src/paged_gen.rs`፦ 64 ስሎቶች ያሉት `[MaybeUninit<T>; 64]` የገጽ-ዘርፍ ስሎት ሰንጠረዥ `PagedGenSlab<T>` እና `SlabKey`።
- `src/gen_slab.rs`፦ የዘርፍ ጥቅጥቅ ያለ ስሎት ሰንጠረዥ `GenSlab<T>`።
- `src/slab.rs`፦ በ`u32` ኢንዴክሶች የሚዳረሰው ጠፍጣፋ ስሎት ሰንጠረዥ `Slab<T>`።
- `src/defer.rs`፦ በዚህ ኮር የሚከናወኑ የተዘገዩ ሥራዎች ተራ `DeferQueue` እና የባለቤትነት ምርመራ `DeferOwner`።
- `src/weak_hook.rs`፦ ደካማ ሆክ ምዝገባ `WeakHookList` እና የባዶ አቅም ደረጃ `IDLE_CAP`።
- `src/ready_key.rs`፦ `ReadyKey`፣ `GEN_MAX` እና `READY_PER_SEG`።
- `src/signal.rs`፦ የሲግናል ምዝገባ ስሎት ሰንጠረዥ `SignalTable` እና የፖሊንግ ውጤት `SignalPoll`።
- `src/waker.rs`፦ በአንድ ስሎት የሚሠራ አነቃቂ `WakerSlot`፤ በጥራት ውስጥ ለሚጠብቁ ነጥቦች ኮልባኮችን ከማግዘት ውጭ እንዲቀይሩና እንዲመልሱ በሙሉ ደህና የሆነ `Cell<Option<Waker>>`ን ይጠቀማል።
- `src/weak_hook.rs`፦ `WeakHookList<T>` ደካማ ሆክ ምዝገባ፤ ማስወገድ፣ ማጥራት እና የባዶ አቅም ማገገሚያን ይደግፋል።
- `examples/slab_basic.rs`፡ ሙሉ፣ ሊሠራ የሚችል ማሳያ。

## አጠቃቀምና በይነገጽ

```rust
//! ! የ`hio_slab` መሠረታዊ ክፍሎችን ማሳየት፦ ጣልቃ-ገብ የመጠበቂ ሰንሰለት እና በገጽ የተከፋፈሉ በመንገድ ላይ ያሉ ስሎቶች።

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

/// ከ24 ባይቶች በላይ ጭነት ለያዙ የቀጥታ ማከማቻ ግድግዳዎች፣ እናም በ`Rc` ምክንያት `!Send` ይሆናሉ።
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

/// በቋሚ ማፈንገጫ ላይ የተካተተ የመያያዣ ነጥብ ያለው የሚጠብቅ።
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

// SAFETY: `Waiter` በሚኖርበት ሁሉ `node` የዚያን የባይት ማፈንገጫ ይጠብቃል፣
// እንዲሁም የተያያዘ ሁሉም የሚጠብቅ በቋሚ `Box` ውስጥ ስለሚቀመጥ አይንቀሳቀስም።
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // ጣልቃ-ገብ ሰንሰለት፦ ቋሚ የሚጠብቁ ከኋላው ይገባሉ፣ ጠባቂዎቹም በመጀመሪያ-ገቢ-መጀመሪያ-ወጪ ሥርዓት ያጥራሉ፤
  // በዲስትራክተር ጊዜ ሰንጠረዡን ከሰንሰለቱ ያስወግዳሉ።
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: በBox ውስጥ ያሉት የሚጠብቁ በመላው የማጥራት ጊዜ ቋሚ ይቆያሉ፣
    // እንዲሁም በዚህ ሰንሰለት ውስጥ አንድ ጊዜ ብቻ ይያያዛሉ።
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: ሰንጠረዡ እስካለ ድረስ ቋሚ ይቆያል፤ መጀመሪያ ላይ አልተያያዘም፣
  // ጠባቂው ሲወድቅም ሰንሰለቱ አይያዙም።
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: የተወጣው የሚጠብቅ አሁንም በ`waiter_li` ይይዛል፤ የሕይወት ጊዜው ከሉፑ የረዘመ ስለሆነም
    // ቋሚ እንዲቆይ ያደርጋል።
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // በመንገድ ላይ ያሉ ስሎቶች፦ ለይተው የሚገኙ ስሎቶች `arm`ን ያሳያሉ፤ የገጽ ስሎት ሰንጠረዡም በዘርፍ ጥበቃ የተጠበቁ ቁልፎችን ይሰጣል፣
  // ሙሉ በሙሉ ባዶ የሆኑ ገጾችንም ይያገግማል።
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

  // የተወጣ future ከእንላይን ቆጣቢ ይዘት በላይ የሆነ ክብደት ያስገልጋል። ስሶቱ በኳስ ውስጥ ይገባል፣
  // ኬርኔል ሙሉ ስጋት ከደረሰ በኋላ ብቻ የሚለቀቅ።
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

ሙሉ ማሳያ [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) ላይ ይመልከቱ።

## በይነገጽ

### ገባር የተያያዘ ዝርዝር

`LinkTarget` የተካተተውን `LinkNode` የባይት ኦፍሰት `NODE_OFFSET` ይገልጣል፤ እሴቱ አንዴ ወደ ሰንሰለቱ ከገባ በኋላ ቋሚ አድራሻ መያዝ አለበት፤ ማሳያው ይህንን `Box`ና pin በመጠቀም ያደርጋል。

`IntrusiveList<T>` ንጥሎችን አይይዝም፤ የኖድ ጠቋሚዎችን ብቻ ይቀይራል。

- `new` / `is_empty`፡ ከንቱ ሰንሰለት መፍጠርና ከንቱ መሆኑን መፈተሽ。
- `push_back` / `push_front`፡ በጫፍ ወይም በፊት ወደ ሰንሰለቱ ያስገባል፤ አጥሪው ዒላማው ቋሚ መሆኑንና ወደ ሌላ ሰንሰለት ያለመገባቱን ዋስትና ይሰጣል。
- `peek_front`፡ የመስመር መጀመሪያ ግብ ያነግፍ ይሁንግን ማሳቀሻን አያጥርም።
- `pop_front` / `pop_back`፡ ከሰንሰለቱ ያወጣሉና ዒላማውን ይመልሳሉ。
- `remove`፡ የተገለጠለውን ዒላማ በቋሚ ጊዜ ያወጣል፤ ወደ ሰንሰለቱ ካልገባ `false` ይመልሳል。
- `detach_all`፡ መላውን ሰንሰለት በቋሚ ጊዜ ይወስዳል፤ የቀደመው ሰንሰለት ከንቱ ይሆናል。

`DrainGuard::new` በሰንሰለቱ ጫፍ ሰንቲነል ይያዛል፣ `pop_next` ደግሞ ከሰንቲነሉ በፊት ያሉትን ንጥሎች በተከታታይ ይመልሳል፤ ጠባቂው ሲጠፋ ሰንቲነሉን ያወጣል። ማሟጠጥ በሚካሄድበት ጊዜ መላሽ ጥሪዎች `push_back` ወይም `remove` ብቻ ማድረግ ይችላሉ፤ አዲስ ንጥሎች ከሰንቲነሉ በኋላ ይውላሉ፣ የዚህን ዙር አያራዝሙም。

### በሂደት ላይ ያለ ስሎት

`SlotState` `Free`፣ `Submitted`፣ `Waiting`፣ `PendingNotif`፣ `Completed`፣ `Orphan` እና `OrphanNotif` ናቸው。

`InFlightSlot` ቋሚ 64 ባይት ነው፤ ሁኔታውና የወላጅ-አልባ ምልክቱ በአንድ ባይት ውስጥ ተጭነው ይቀመጣሉ。

- `new`፡ የተሰጠ ትውልድ ያለው ከንቱ ስሎት ይፈጥራል。
- `arm`፡ ስሎቱ ከከንቱ ወደ `Submitted` ይሸጋገራል፤ የኦፕሬሽኑን ዓይነትና የተረዳዳሢ ምልክቶችን ይመዘግባል。
- `register_waker` / `complete` / `complete_notif`፡ ማነቃቂያውን መመዝገብና ማጠናቀቂያውን መተግበር፤ ሁለት-ደረጃ ኦፕሬሽኖች መጀመሪያ ወደ `PendingNotif` ይገባሉ፣ ሁለተኛው ደረጃ ሲያበቃ ነው የሚያነቁት。
- `take_result`፡ ከተጠናቀቀ በኋላ የውጤቱን ኮድና የማጠናቀቂያ ምልክቶችን ይወስዳል。
- `abandon`፡ ተግባር ከተወጠ የክብደቱን ያስገልጋል፤ መጠኑ ከ24 ባይት ያልገጸ እና ማስገባቱ ከ8 ባይት ያልገጸ ክብደቶች በእንላይን ይቀመጣሉ፣ ሌሎቹ በኳስ ውስጥ ይገቡና ሙሉ ስጋት ከደረሰ በኋላ ብቻ ይበላሉ። `(ወዲያውኑ የሚለቀቅ, የተቆመ ወክር)` ይመልሳል፣ ወክሩ ወደ ጋሂ አገልክቶ ከላካት ውጭ ይበላል።
- `abandon_keep_ctx`፡ ኬርኔል የአውደ አሽከርካሪ ሁሉን ጊዜ ከተይዘ በኋላ ያልቀረ ሁኔታን ብቻ ያወጣል፣ ክብደት አያጻፍም፤ ተመሳሳይ ለሚከተለው `(ወዲያውኑ የሚለቀቅ, የተቆመ ወክር)` ይመልሳል።
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`፡ ሁኔታውን፣ ምልክቶቹንና ትውልዱን ያነባሉ。
- `ctx_raw_ptr` / `raw_ctx_ptr`፡ የአውደ መጀመሪያ አድራሻን ያገኛል፤ `gen_raw` ማጣጣም ሳይፈጥር የውጤት ቁጥርን ያነግፋል።

`SlotCtx` 32 ባይት ይዋጪ (union) ነው፣ ልዩነት 0 ከስሶ አድራሻ ጋር ይጣጣማል። የክብደት መጻፀፍ፣ መበላት እና የመሬታ ላይ ያለው አሽከርካሪ ሁሉም በ `InFlightSlot` ውስጥ ይጠናሉ።

- `is_inline`፡ ክብደት በእንላይን ሊቀመጥ እንደሚችል ያወሳሰባል።

`SlotKey` ከ `idx` እና `r#gen` የተ formed ነው፣ `encode` / `decode` በ64-ቢት ቃልና በቁልፍ መካከል ይለውጣሉ። `CompleteAction` `None`፣ `Wake` እና `ReleaseSlot` ናቸው。

### የገጽ ስላብ

`PagedSlab` በ4KB ገጾች 64 በሂደት ላይ ያሉ ስሎቶችን ያስተዳድራል፣ `SLOT_PER_PAGE` በአንድ ገጽ ያለውን የስሎቶች ብዛት ይገልጣል፣ `Page` ደግሞ የገጽ አቀማመጥ ዓይነት ነው፤ በኮምፓይል ጊዜ 4096 ባይት መሆኑንና አሰላለፉ 4096 መሆኑን በማረጋገጫ ያረጋግጣል。

- `new` / `with_min_keep_page`፡ ሠንጠረዥ መፍጠርና ቢያንስ መቆየት ያለባቸውን ገጾች ብዛት መወሰን。
- `alloc` / `free` / `free_take_waker`፡ ተጫኝ ስሶን ያቀናል መስጫን ይመልሳል፣ ወይም በመስጫ ይለቀቃል፤ የመሰረዝ መንገድ `free_take_waker` በመጠቀም የተቆመ ወክርን ይመለሳል፣ ከላካት ውጭ ይበላል። ከመለቀቅ በኋላ የውጤት ቁጥር ወደ ኋላ ይሸጋገላል፣ ስሶ ቦታ ሁልጊዜ ወደ ክፍት አወቃቀር ይመለሳል።
- `get_ptr_checked` / `get_checked` / `get_checked_mut`፡ በቁልፍ ጥሬ ጠቋሚ፣ የጋራ እይታ ወይም ልዩ እይታ ማግኘት፤ ጊዜያቸው ያለፈባቸው ቁልፎች `None` ይመልሳሉ。
- `reclaim_idle`፡ ሞኖቶኒክ የናኖሰከንድ ሰዓት ይቀበላል፤ በ EWMA ዒላማ መሠረት ሙሉ በሙሉ ከንቱ የሆኑ ገጾችን ይለቃልና የገጾቹን ብዛት ይመልሳል。
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`፡ አስተጓጋሚ ስሶ ቁጥር፣ አስተጓጋሚ ገጽ ቁጥር እና የአዲስ ገጽ የውጤት መነሻ።

### የገጽ ዘገባ የውጤት ነገር ስሶ መጻጫ

`PagedGenSlab<T>` በ `[MaybeUninit<T>; 64]` ከአወቃቀር `occ`፣ `Page::drop` የመፍጠር ጥብቅ እና የደረጃ አወቃቀር `hole` (`BitDir`) ጋር በማጣመር ማንኛውንም ነገር `T` ያስተዳድራል፣ እና በገጽ ደረጃ ንፅፅሽ ሁኔታ ሁሉም ክፍት ገጾችን በራስ-ሰር ይለቀቃል።

- `new`፡ ክፍት መጻጫ ይፍጠራል።
- `insert` / `try_insert_with`፡ ስሶን ያቀናል እና የውጤት ጥበቃ መስጫ `SlabKey` ይፈጥራል፤ ሁለተኛው በመገንባት ሂደት ውስጥ በቅድመ-ተጠርባዝ መስጫ የውጭን ጥገኛ ማዕከላት ማያያዝ እና ከጥፋት ጊዜ ዜሮ-ፍሰት መመለስ ይደግፋል።
- `remove` / `get` / `get_mut`፡ በመስጫ የውጤት ጊዜ ከተረጋገጠ በኋላ ዋጋውን ያውጣ ወይም ይያዝ፣ ሲሞክረ የውጤት መስጫ `None` ይመልሳል።
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`፡ በ EWMA ውሃ መጠን ሳምን የሚፈጣረውን በጣም ክፍት ገጾችን ይለቀቃል፣ በመተንፈስ ሕግ `gen_floor`ን ያስገዝፍ ABAን ለመከላከል፣ ሁለተኛው ተጨማሪ ለጋሂ አገልክቶ የተመለሱ ገጾችን መለያ ያስታወሳል።
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`፡ አስተጓጋሚ ዋጋዎችን መጋዘን፣ መጠንን እና ዝቅተኛ ገጽ ቁጥርን ማጥያቀስ።

### የውጤት ጊዜ ጠቋጭ ስሶ መጻጫ

`GenSlab<T>` ዋጋዎችን በመለያ ጠቋጭ ያስቀምጣል፣ ክፍት መለያዎች ወደ ክፍት ስሶዎች ራሳቸው ይገጣጠማሉ፣ ፍለጋ አንድ የውጤት ላይኛ ገደብ ምርጫ እና አንድ ሁኔታ ማነፃፀፍ ብቻ ያደርጋል።

- `new` / `with_gen` / `with_gen_max`፡ መጻጫ ይፍጠራል፣ አዲስ ስሶ የውጤት ዝቅተኛ ገደብ ወይም መተንፈስ ላይኛ ገደብ ማስገባት ይቻላል፤ ዝቅተኛ ገደብ ወይም ላይኛ ገደብ ከ `1..=GEN_MAX` ውጭ ከሆነ፣ ወይም ዝቅተኛ ገደብ ከላይኛ ገደብ ከሰፋ በማጣቀሻ ነጥብ panic ይፈጠራል፣ የሚፈጁ ጠላቶች በመገንባት ጊዜ ጆሮ ይሰጣሉ።
- `insert` / `remove`፡ ዋጋ እና መስጫ ይመልሳል፣ ወይም በመስጫ ዋጋ ይመለሳል፤ የመስጫው የውጤት ቁጥር ካልተጣጣመ `remove` `None` ይመልሳል።
- `get` / `get_mut` / `contains`፡ በመስጫ ወደ አስተጓጋሚ ዋጋ ይፈታል፤ ቀሪ መስጫ እና ከመጻጫ ውጭ መለያ ሁለቱም `None` ይመልሳሉ።
- `iter` / `iter_mut`፡ ከመስጫ ጋር አስተጓጋሚ ዋጋዎችን መጋዘን።
- `len` / `is_empty` / `slot_cnt`፡ አስተጓጋሚ ዋጋ ቁጥር፣ ክፍትነት ምርጫ እና የተከፈተ ስሶ ቁጥር።
- `reset` / `drain`፡ ስሶ ማውጫን ከጥገኛ አወጣጥ አጽዒ እና ለእያንዳንዱ መለያ ጋራ የመጪ ዘገባ ይመዘግባል (በመለያ ይወሰዳል፣ ያልተገነባ መጨረሻ እስከ ሁሉም መለያ የተገነባ ጊዜ ይጠበቃል)፣ ከመደረቅ በፊት እስኪሰሩ የሚሰሩ መስጫዎች በተገላጭ መለያ ሲገነባ በመጀመሪያ ይጠፋሉ።

የውጤት ቁጥር `GEN_MAX` ሲደርስ ወደ 1 ይተንፋል፣ ስሶ ቦታ ሁልጊዜ ጋራ ሊሆን ይችላል፣ በውጤት ጊዜ መጨረሻ ጥገኛ አይፈስስም።

### ጠፍጣፋ ስሶ መጻጫ

`Slab<T>` ዋጋዎችን በ `u32` መለያ ጠቋጭ ያስቀምጣል፣ ክፍት መለያዎች ወደ ክፍት ስሶዎች ራሳቸው ይገጣጠማሉ፤ ሹፎቹ የውጤት ቁጥር አይዘዋትም፣ ጥገኛ ጥበቃ በሚቆጥረው የአቅጣጫ ሽጁግ ሊቆጣጠር ይችላል።

- `new`፡ ክፍት መጻጫ ይፍጠራል።
- `insert` / `remove`፡ ዋጋን በመያዝ መለያን ይመልሳል፣ ወይም በመለያ ዋጋ ይመለሳል፤ ያልተረጋገጠ መለያ `None` ይመልሳል።
- `get` / `get_mut`፡ በመለያ ወደ አስተጓጋሚ ዋጋ ይፈታል።
- `clear`፡ ሁሉንም ዋጋዎች ይለቀቃል እና ስሶዎችን ወደ ክፍት ዝርዝር ይመልሳል።
- `len` / `is_empty` / `slot_cnt`፡ አስተጓጋሚ ዋጋ ቁጥር፣ ክፍትነት ምርጫ እና የተከፈተ ስሶ ቁጥር።

### የተዘገየ ሥራ ዝርዝር

`DeferOwner` የዝርዝር ንጥረ ነገር የሚቆጣጠረውን አቅጣጫ ይወስናል፡ `Weak<T>` ሲጠቀስ ሽጁግ ከዜሮ ጋር ሲወጣ ይጠፋል፣ `Rc<T>` ሁልጊዜ አስተጓጋሚ ነው፣ `()` አቅጣጫን አይለይም፤ `is_alive` / `same_owner` ለመቀበሪያ እና ለመቋኘት ያገለግላሉ።

`DeferQueue<O, T>` `(አቅጣጫ, ንጥረ ነገር)` ያስቀምጣል፣ `Cell<bool>` በመጠቀም ከክፍት የተለየ ሁኔታን ይተምራል፣ ክፍትነት ምርጫ ዝርዝሩን አይያዝም።

- `new`፡ ያልተከፈተ ክፍት ዝርዝር ይፍጠራል።
- `push`፡ ለተመዘገበ አቅጣጫ አንድ ንጥረ ነገር ይጨምራል።
- `is_empty` / `len`፡ ዝርዝሩ ክፍት መሆኑ እና የትኬት ንጥረ ነገር ቁጥር።
- `retain_other`፡ ለተመዘገበ አቅጣጫ ንጥረ ነገሮችን ያጥፋል፣ በተመሳሳይ ጥብቅ ላይ ያሉ ሌሎች ዙሪያዎች ንጥረ ነገሮችን ይጠብቃል፣ ለዙሪያ መዝጊያ ጊዜ ያገለግላል።
- `drain_with`፡ ዝርዝሩን በጠቅላላ ወስዶ፣ ለአስተጓጋሚ አቅጣጫ ንጥረ ነገር በንጥረ ነገር ወደኪዳ ያስገናዛል፤ በወደኪዳ ውስጥ እንደገና `push` ማድረግ ይቻላል፣ አዳዲስ ንጥረ ነገሮች ለቀጣይ ዙሪያ ይቀራሉ።
- `take_all`፡ ሁሉንም ንጥረ ነገሮች ይወስዳል (አቅጣጫው ያጠፋ ከሆነ ይካተታል)።

### ደክማ ሁክ መጻጫ

`WeakHookList<T: ?Sized>` በ `Weak` ሁኮችን ይመዝግባል፣ `Weak<dyn Trait>` ይደግፋል፣ የአቅጣጫ ዕድሜን አይረግጥም፤ ሲጠቀስ ሹፎ ቆጣቢ በዙሪያዎች ላይ ይድገፋል፣ ዝርዝሩ ክፍት ሲሆን እና ችሎታ ከ `IDLE_CAP` (8) ሲልቅ ብቻ ይለቀቃል።

- `new`፡ ያልተከፈተ ክፍት መጻጫ ይፍጠራል።
- `register` / `register_rc`፡ ለተለየ ከ `Weak<T>` ወይም ከ `&Rc<T>` ይመዘገባሉ።
- `is_empty` / `len`፡ የመመዝገቢያ ቁጥር፣ የጠፉ ንጥረ ነገሮችን ጨምሮ።
- `take_live` / `give_back`：የቀሩ ሆክዎችን ወደ ጊዜያዊ ቡፈር ያሳድጉና ብድሩ ከተጠናቀቀ በኋላ ይመልሱ፤ ካልባክ በእነዚህ ሁለት እርምጃዎች መካከል ወደ ሉፑ በሰላም እንደገና ሊገባ ይችላል።
- `drain_with`：ማሳደግን፣ አፈጻጸምንና መመለስን በውስጥ ያጠናቅቃል፤ በካልባክ ወቅት እንደገና መግባት አይቻልም።
- `has_reclaim`（`T: ReclaimHook` ይፈልጋል）：ማንኛውም የቀረ ሆክ አሁንም ሊመለስ የሚችል ሜሞሪ ይዟል፤ የነፃ ሉፑ መልሶ ማዋጣትን ማቀጣጠል ቀጥሎ ወይም አለመቀጠሉን ለመወሰን ያገለግላል።
- `has_idle_capacity` / `reclaim_idle`：በ`IDLE_CAP` መሠረት ትርፍ ቡፈርን ያሳውቁና ይለቁ፤ `has_idle_capacity_with` እና `reclaim_idle_with` ብጁ ገደብ ይቀበላሉ።
- ሁሉንም ሆክዎችና ቡፈሮች ይወግዳል።

### የዝግጁነት ቁልፎች

`ReadyKey` ከ `idx` እና `r#gen` የተገኘ ሲሆን፣ `encode` / `decode` በ64-ቢት ቃል እና በቁልፍ መካከል የመቀየሪያ ነው፣ የepoll `udata`፣ የkqueue `udata` እና የተጠናቀቀ ቁልፍ የሚጋሩበት ABI ነው።

- `new`፦ የቦታ ኢንዴክስንና የመለያ ኮዱን ይጠቅላል።
- `encode` / `decode`፦ በ `u64` እና በቁልፍ መካከል ይቀያይራል፤ መለያ ኮዱ በከፍተኛዎቹ 32 ቢቶች ውስጥ ይቆያል።
- `GEN_MAX`፦ የመለያ ኮድ ከፍተኛ ወሰን (2³¹ − 1)፤ ወሰኑ ሲደርስ ወደ 1 ተመልሶ ማቅረብን ይቀጥላል፣ ቦታዎች ግን አይወገዱም።
- `READY_PER_SEG`፦ በየክፍሉ 64 የተዘጋጁ ቦታዎች፤ የኋላ ሥርዓቱ የቦታ ሰንጠረዥን በራሱ ሲመድብ ይጠቀማል።

`SignalTable` የሲግናል ምዝገባ ቦታዎችን ይጠብቃል፤ `open` / `release` / `poll_next` / `clear_waker` ሁሉም 8-ባይት `ReadyKey`ን ይጠቀማሉ። `release` በአንድ ማግኘት ውስጥ ማረጋገጫንና ማሰናበቱን ያጠናክራል፤ `poll_next` መጀመሪያ በካሽ ያሉትን ሲግናሎች ያቀርባል፣ ከዚያ ስህተቶችን ያቀርባል፣ በመጨረሻም ማንቆችን ይመዘግባል እና `Pending`ን ይመልሳል።

## የአፈጻጸም ግምገማ ዝርዝር

${ ./bench/detail.md }
