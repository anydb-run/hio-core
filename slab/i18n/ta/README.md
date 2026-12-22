# hio_slab

hio இயங்குகாலத்தின் குறைந்த-நினைவக அடித்தள அடுக்கு; ஒற்றை-கோர் நிகழ்வு வளையத்திற்கு ஆக்கிரமிப்பு காத்திருப்புச் சங்கிலிகள், பக்கப்படுத்தல்-மேலா

முடிவு வடிவ முறை அழைப்புகள் திரும்புவதற்கு முன் பாஃபரையும் தள கட்டமைப்புகளையும் தொடர்ந்தும் கையிருப்பில் வைக்கின்றன, ஆனால் பணி முன்கூட்டியே ரத்து செய்யப்படலாம்; அடுக்குப்பொறி FIFO வரிசையில் விழிப்பூட்டிகளை காலிப்படுத்த வேண்டும், மேலும் கெர்னல் ஒருமுறை மட்டுமே அறிவிக்கும் விளிம்பு நிகழ்வுகளை பயனர் பக்கத்தில் வைக்க வேண்டும். இந்த கட்டமைப்புகள் அனைத்தும் ஒரு மையத்திற்கு மட்டுமே சொந்தமானவை, நூல்கள் அருமாறு பகிரப்படுவதில்லை.

## செயல்திறன் மதிப்பீடு

${ ./bench.md }

## முக்கிய அம்சங்கள்

- நுழைவுக் காத்திருப்பு பட்டியல்: `LinkNode` 16 பைட், முன்-பின் குறிப்பான்கள் மற்றும் நிலையான நகர்வு மூலம் தன் இடத்தைத் தீர்மானிக்கும்; பட்டியல் உருவகங்களை வைத்திருக்காது, `DrainGuard` சென்டெல் மூலம் மீள்நுழைவு-பாதுகாப்பான FIFO தூணியலைச் செயல்படுத்துகிறது, அமைவுகள் சென்டெல்லின் பின்னரும் அடுத்த அடுக்கில் இடம்பெறலாம்.
- இன்-ஃப்லைட் ஸ்ளாட்: `InFlightSlot` உறுதியாக 64 பைட், `SlotCtx` நகர்வு 0-இல் அமைந்துள்ளது; தொகுப்பு மேலூட்டி கட்டமைப்புகள் ஸ்ளாட் முகவரியை நேரடியாக கர்னுக்கு அளிக்கலாம்.
- மகேசிரி பதிவு: ரத்து செய்யும்போது அளவு 24 பைட்-தையும் அளவீடு 8 பைட்-தையும் விட அதிகமல்லாத பதிவுகள் ஒன்றிணைப்பில் வைக்கப்படுகின்றன; மற்ற பதிவுகள் பெட்டியில் வைக்கப்படுகின்றன; இருவகையுமும் முடிவு அடைந்தால் மட்டுமே விடுவிக்கப்படுகின்றன, அழிவுகள் சொந்தம் கோரில் மட்டுமே வைக்கப்படுகின்றன.
- பக்கவாரி கோயில்: ஒவ்வொரு பக்கமும் 4KB, 64 இடங்கள் தங்கும், `hio_trait::BitDir` முதல் பிட்மேப் வார்த்தையை நேரடியாக வைக்கிறது, இரண்டும் `trailing_zeros`-ஐ ஒருமுறை பயன்படுத்தி காலி பக்கமும் காலி இடத்தையும் கண்டறியும்.
- தகுதிறன் மீட்பு: `PagedSlab::reclaim_idle` `hio_trait::EwmaWatermark`-ஐ பயன்படுத்தி செயலில் உள்ள இடங்களின் எண்ணிக்கையைக் கணிக்கிறது, மாஸ்க் முழுமையாக நிரம்பிய பக்கங்களை மட்டுமே வெளியிடுகிறது.
- ABA தடுப்பு: பக்கங்களை மீட்கும்போது பின்செயல் விதிகளின்படி `gen_floor`-ஐ முன்னேற்றுகிறது, புதிய பக்கங்கள் புதுப்பிக்கப்பட்ட தலைமுறையிலிருந்து தொடங்குகின்றன, தாமதமான முடிவுகள் மீண்டும் பயன்படுத்தப்படும் இடங்களை துப்பாக்கவில்லை.
- தலைமுறை நெருக்கமான இடப் பட்டி: `GenSlab<T>` `entry_li` மூலம் நெருக்கமாக மதிப்புகளை சேமிக்கிறது, காலி அடையாள எண்கள் இணைச்சங்கிலையில் காலி இடங்களில் இணைக்கப்படுகின்றன, `u64` சுமை ஒவ்வொரு இடத்திற்கும் 16 பைட்கள் மட்டுமே; பொறியால் O(1) தீர்வு. `iter` / `iter_mut` பொறியுடன் பயணம்; தலைமுறை உச்சியை அடைந்த பின் 1-க்கு பின்செயல், இடங்கள் என்றும் மீண்டும் பயன்படுத்தப்படும், `reset` / `drain` ஒவ்வொரு அடையாள எண்ணிற்கும் தனி அடுத்த தலைமுறையை வைத்திருக்கும், மீட்பதுபோது பழைய பொறிகள் பிறழும்.
- சமதள இடப் பட்டி: `Slab<T>` `u32` அடையாள எண்களால் அணுகுகிறது, மதிப்புகள் தொடர்ச்சியாக வைக்கப்படுகின்றன, காலி அடையாள எண்கள் இணைச்சங்கிலையில் காலி இடங்களில் இணைக்கப்படுகின்றன, செருகல் சமீபத்திய துளைகளை மீண்டும் பயன்படுத்துகிறது; கையாளிகள் தலைமுறையின்றி, ஏற்கனவே குறிப்பெண் கவர்பாதுகாப்பு கொண்ட சொந்தங்களுக்கு வழங்கப்படுகின்றன, நிலையான நிலையில் Alloca இல்லை.
- பலவீனமான hooks பட்டி: `WeakHookList<T>` பலவீனமான hooks-களை மீண்டும் பயன்படுத்தப்படும் strong handle பாஃபரில் மேம்படுத்துகிறது, நிலையான சுற்றுகளில் Alloca இல்லை; `take_live` / `give_back` callback-கள் குழுவில் வெளியே செயல்படுவதற்கு அனுமதிக்கிறது, `has_reclaim` காலி சுற்றுகள் தொடர்ந்து விழிப்பூட்ட வேண்டுமா என பரிசீலிக்கிறது.
- பாஃபர் மீட்பு காவல்: `RawGuard` மற்றும் வகைப்படுத்தப்பட்ட காவல்கள் `hio_trait`-இல் உள்ளன, சிதைவு அல்லது தெளிவான மீட்டமைப்பில் டோக்கனை மீட்டெடுக்கிறது; இடப் பட்டி எப்போதும் பாஃபர் ஒப்பந்தத்தின் நடைமுறையை நம்புவதில்லை.
- ஒத்திப்போக்கு பணி வரிசை: `DeferQueue<O, T>` `RefCell` மூலம் இந்த மையத்தின் நிரவுத்தக்க செயல்களை சேமிக்கிறது, கையாளிகள் சுற்றில் குழுப்படுத்தப்படும்போது சிதைகிறது, வெளியீடு பணிகளை அடுத்த சுற்றுக்கு ஒத்திப்போக்குகிறது; காலிப்படுத்தல் முதலில் முழு வரிசையையும் எடுக்கிறது, callback-கள் மீண்டும் வரிசையில் செருகலாம்.
- தயார் பொறி: `ReadyKey` இட அடையாள எண்ணையும் தலைமுறையையும் ஒரு 64-பிட் வார்த்தையில் சேர்க்கிறது, `encode` / `decode` epoll `udata`, kqueue `udata` மற்றும் முடிவு பொறிகளிடம் பகிரப்படும் ABI; `GEN_MAX` மற்றும் `READY_PER_SEG` தலைமுறை உச்சியையும் ஒரு பகுதியில் உள்ள இடங்களின் எண்ணிக்கையையும் நிலையாக வைக்கின்றன.
- சிگ्नல் இடப் பட்டி: `SignalTable` 8-பைட் `ReadyKey` மூலம் இடங்களை மீண்டும் பயன்படுத்துகிறது, சிக்னல் வகைகள் அடிப்படையில் இந்த மையத்தின் arm எண்ணிக்கைகளை வைத்திருக்கிறது, மேலும் அனுப்பப்பட காத்திருக்கும் சிக்னல்கள், பிழைகள் மற்றும் விழிப்பூட்டிகளை கேஷ் செய்யும்; வெளியீடு ஒரு தேடல் மட்டுமே.
- எடுத்துப்போகக்கூடிய அடிப்படை: `#![no_std]` + `alloc` மூலம் கட்டுப்படுத்தப்படுகிறது, `hio_trait`-ஐ தவிர வேறு எந்த உரையாடல்களும், அணுகல்களும் அல்லது மையங்களுக்கு இடையே பகிரப்படும் வகைகளும் இல்லை; Unix மற்றும் Windows மட்டுமே தள Alloca மற்றும் மென்மையான நினைவு கொடுப்பை பயன்படுத்துகின்றன, ஆபரேட்டிங் சிஸ்டம் இலக்கில்லாதவை உலகளாவிய Alloca இல் மீண்டும் செல்கின்றன.
- பக்கவாரி தலைமுறை பொருள் இடப் பட்டி: `PagedGenSlab<T>` `[MaybeUninit<T>; 64]`, 64-பிட் நிரப்பு பிட்மேப் `occ` மற்றும் மூலப்பரவல் பிட்மேப் `hole` (`BitDir`) மூலம் எந்த `T` மதிப்புகளையும் சேமிக்கிறது, `Option<T>` கண்டுபிடிப்பு சுமைகளை மீண்டும் சேமிக்கிறது; `reclaim_idle` `PagedSlab`-உடன் EWMA நீர்மட்டத்தை பகிரக்கிறது, திடீர் சுமைகளுக்கு பின் பக்கங்களை வைத்திருக்கிறது, உடனடியாக திறந்தெடுத்தும் மூடினும் மீண்டும் மீண்டும் செயல்படவில்லை.
- தொகுப்பு-நேர வடிவமைப்பு: முக்கியமான கட்டமைப்புகளின் பைட் அளவு மற்றும் அளவீடு `assert_size!` மற்றும் `assert_align!` மூலம் நிலைநிறுத்தப்படுகிறது.

## அம்ச கட்டுப்பாடு

- `std` (இயல்புநிலை): `hio_trait/std`-ஐ மட்டுமே வழிப்படுத்தும், ஹோஸ்ட் கட்டுப்பாட்டு நடத்தை மாறாது.
- இயல்புநிலை அம்சங்கள் முடக்கப்பட்ட பின், crate `#![no_std]` + `alloc` மூலம் கட்டுப்படுத்தப்படுகிறது, `target_os = "none"`-ல் மீண்டும் பயன்படுத்தலாம்; தள மென்மையான நினைவு கொடுப்பு உலகளாவிய Alloca இல் மீண்டும் செல்கிறது.

## கோப்பு வடிவமைப்பு

- `src/lib.rs`: மூலக ஏற்றுகள்; திறந்த வகைகள் அனைத்தும் crate மூலத்திலிருந்து இறக்குவரம்.
- `src/list.rs`: `LinkNode`, `IntrusiveList` மற்றும் `DrainGuard`.
- `src/slot.rs`: 64 பைட் `InFlightSlot`, தலைமொழி விசை மற்றும் மகேசிரி பதிவு சூழல்.
- `src/paged.rs`: 4KB பக்கங்கள், இருநிலை பிட்ட-மேப் மற்றும் பக்க-நிலை மீட்பு.
- `src/paged_gen.rs`: 64 இடங்கள் `[MaybeUninit<T>; 64]` பக்கவாரி தலைமுறை இடப் பட்டி `PagedGenSlab<T>` மற்றும் `SlabKey`.
- `src/gen_slab.rs`: தலைமுறை நெருக்கமான இடப் பட்டி `GenSlab<T>`.
- `src/slab.rs`: `u32` அடையாள எண் அணுகலுடன் சமதள இடப் பட்டி `Slab<T>`.
- `src/defer.rs`: இந்த மையத்தின் ஒத்திப்போக்கு பணி வரிசை `DeferQueue` மற்றும் சொந்த முடிவு `DeferOwner`.
- `src/weak_hook.rs`: பலவீனமான hooks பட்டி `WeakHookList` மற்றும் காலி கொள்ளளவு வரம்பு `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` மற்றும் `READY_PER_SEG`.
- `src/signal.rs`: சிக்னல் சேர்வை இடப் பட்டி `SignalTable` மற்றும் கண்காணிப்பு முடிவு `SignalPoll`.
- `src/waker.rs`: ஒற்றை இட விழிப்பூட்டி `WakerSlot`, தூள் பாதுகாப்பான `Cell<Option<Waker>>` மூலம் ஸ்டேக்கில் காத்திருப்பாளர்கள் குழுப்படுத்தல் வெளியில் விழிப்பூட்டிகளை மாற்றவும் எடுக்கவும் அனுமதிக்கிறது.
- `src/weak_hook.rs`: `WeakHookList<T>` பலவீனமான hooks பதிவேடு, வெட்டல், காலிப்படுத்தல் மற்றும் காலி கொள்ளளவு மீட்பு ஆகியவற்றை ஆதரிக்கிறது.
- `examples/slab_basic.rs`: முழுமையான இயக்கக்கூடிய விளக்கம்.

## பயன்பாடு மற்றும் இடைமுகம்

```rust
//! `hio_slab`-இன் அடிப்படை உருப்படிகளை பயிற்சி செய்கிறது: நுழைவு காத்திருப்பு சங்கிலிகள் மற்றும் பக்கவாரி இயக்கில் உள்ள இடங்கள்.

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

/// சுமை 24 பைட்களுக்கு மேல் இருந்தால் நேரடியாக உள்ள ஒதுங்கல் வரம்பு, மற்றும் `Rc` மூலம் `!Send` ஆக மாற்றுகிறது.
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

/// நிலையான இடத்தில் உள்ள இணைப்பு நோட்களுடன் நுழைவு காத்திருப்பாளர்.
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

// SAFETY: `Waiter`-ன் முழு சுழற்சி வாழ்வில் `node` இந்த பைட் இடத்தை வைத்திருக்கிறது,
// மேலும் ஒவ்வொரு இணைக்கப்பட்ட காத்திருப்பாளரும் நிலையான `Box`-இல் வைக்கப்பட்டு, நகர்த்தப்படுவதில்லை.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // நுழைவு சங்கிலி: நிலையான காத்திருப்பாளர்கள் தலைப்பில் வரிசையில் செல்கிறார்கள், காவல் FIFO வரிசையில் காலிப்படுத்துகிறது,
  // சிதைவில் சென்டின்யலை சங்கிலியில் இருந்து நீக்கிறது.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: தூக்கிய காத்திருப்பாளர்கள் முழு காலிப்படுத்தல் காலத்தில் நிலையாக உள்ளன,
    // மேலும் இந்த சங்கிலியில் ஒருமுறை மட்டுமே இணைக்கப்படுகின்றன.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: சென்டின்யல் காவல் வாழ்ந்திருக்கும்போது நிலையாக உள்ளது, முதலில் இணைக்கப்படவில்லை,
  // மேலும் காவல் சிதைவில் சங்கிலி குழுப்படுத்தப்படுவதில்லை.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: வெளியே எடுக்கப்பட்ட காத்திருப்பாளர் இன்னும் `waiter_li`-ல் சேமிக்கப்பட்டுள்ளது, அதன் வாழ்வு சுற்றை விட நீளமானது,
    // மேலும் அதை நிலையாக வைத்திருக்கிறது.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // இயக்கில் உள்ள இடங்கள்: தனித்த இடம் `arm`-ஐ பூட்டம் செய்கிறது; பக்கவாரி இடப் பட்டி தலைமுறை பாதுகாப்புடன் பொறிகளை வழங்குகிறது,
  // மேலும் முழுமையாக காலியான பக்கங்களை மீட்கிறது.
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

  // நிராகரிக்கப்பட்ட future, inline buffer-ஐ விடப் பெரிய payload-ஐக் கொடுக்கிறது. slot அது box செய்கிறது,
  // கர்னல் completion எட்டினால் மட்டுமே free செய்யப்படும்.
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

முழு demo [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs)-ல் காண்க.

## இடைமுகம்

### நுழைவு பட்டியல்

`LinkTarget` அமைப்பான `LinkNode`-இன் பைட் நகர்வு `NODE_OFFSET`-ஐ குறிக்கிறது; மதிப்பு பட்டியலில் இணைந்தவுடன் நிலையான முகவரியை வைத்திருக்க வேண்டும்; விளக்கம் `Box` மற்றும் pin மூலம் இதைச் செய்கிறது.

`IntrusiveList<T>` உருவகங்களை வைத்திருக்காது; குறிப்பு-சுட்டிகளை மட்டுமே மாற்றுகிறது.

- `new` / `is_empty`: காலி பட்டியலை உருவாக்குதல் மற்றும் காலி பரிசோதனை.
- `push_back` / `push_front`: பின் அல்லது முன் பட்டியலில் இணைத்தல்; அழைப்பாளர் நோக்கமானது நிலையானது மற்றும் மற்ற பட்டியல்களில் இணைக்கப்படாதது என்று உறுதிப்படுத்த வேண்டும்.
- `peek_front`: chain-இன் முதல் target-ஐ unlink செய்யாமல் படிக்கிறது.
- `pop_front` / `pop_back`: பட்டியலில் இருந்து நீக்கி நோக்கத்தை மீட்டமைத்தல்.
- `remove`: குறிப்பிட்ட நோக்கத்தை நிலையான நேரத்தில் அகற்றல்; பட்டியலில் இல்லையெனில் `false` மீட்டமை.
- `detach_all`: நிலையான நேரத்தில் முழு பட்டியலை எடுத்தல்; மூல பட்டியல் காலியாகிறது.

`DrainGuard::new` பட்டியல் முடியில் சென்டெல் தொங்கவிடுகிறது; `pop_next` சென்டெல்லுக்கு முன் உள்ள உருவகங்களை தொடர்ச்சியாக மீட்டமைக்கிறது; காப்பு அழிக்கப்படும்போது சென்டெல் அகற்றப்படுகிறது. தூணி உருப்பயன்பாட்டு அமைவுகள் `push_back` அல்லது `remove` மட்டுமே செய்யலாம்; புதிய உருவகங்கள் சென்டெல் பின்னே அமையும், இந்தத் தூணியலை நீட்டிப்பதில்லை.

### இன்-ஃப்லைட் ஸ்ளாட்

`SlotState` `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` மற்றும் `OrphanNotif` ஆகும்.

`InFlightSlot` நிலையான 64 பைட்; நிலை மற்றும் மகேசிரி குறியீடு ஒரே ஒரு பைட்-இல் அழுத்தப்பட்டுள்ளது.

- `new`: குறிப்பிட்ட தலைமொழியுடன் காலி ஸ்ளாட்டை உருவாக்கு.
- `arm`: ஸ்ளாட் காலியிலிருந்து `Submitted`-க்கு நகரும்; சலுகை வகை மற்றும் ஆதரவு குறியீட்டை பதிவு செய்கிறது.
- `register_waker` / `complete` / `complete_notif`: விழிப்பூட்டியை பதிவு செய்தல், முடிவை எண்ணப்படல்; இரு-பகுதி சலுகைகள் முதலில் `PendingNotif`-க்கு நுழைகின்றன, இரண்டாவது பகுதி முடிவில் விழிக்கப்படுகிறது.
- `take_result`: முடிவுக்குப் பிறகு முடிவு குறியீடு மற்றும் முடிவு குறியீட்டை எடு.
- `abandon`: task நிராகரிக்கப்பட்டபோது payload-ஐப் பரிமாற்றம் செய்க; அளவு 24 பைட் அல்லது குறைவு மற்றும் alignment 8 பைட் அல்லது குறைவான payload inline-ல் வைக்கப்படுகிறது, மற்றவை box செய்யப்படுகின்றன, completion எட்டினால் மட்டுமே destruct செய்யப்படும். `(தொடர்ச்சியாக free, parked waker)` திருப்பித் தருகிறது, waker caller-க்கு borrow வெளியில் destruct செய்ய கொடுக்கப்படுகிறது.
- `abandon_keep_ctx`: கர்னல் context overlay structure-ஐ இன்னும் தாங்கிக்கொண்டிருக்கும்போது status-ஐ மட்டுமே மாற்றுகிறது, payload-ஐ எழுதுவதில்லை; இதேபோல் `(உடனடியாக free செய்யக்கூடியது, நிறுத்தப்பட்ட waker)` என்று திருப்பித் தருகிறது.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: நிலை, குறியீடு மற்றும் தலைமொழியை வாசிக்க.
- `ctx_raw_ptr` / `raw_ctx_ptr`: context-இன் raw address-ஐப் பெறுகிறது; `gen_raw` reference-ஐ உருவாக்காமல் generation எண்ணைப் படிக்கிறது.

`SlotCtx` என்பது 32 பைட் union ஆகும்; offset 0, slot address-உடன் மோதுகிறது. Payload எழுதுதல், destruct செய்தல் மற்றும் platform overlay view அனைத்தும் `InFlightSlot`-இன் உள்ளேயே முடிக்கப்படுகின்றன.

- `is_inline`: payload-ஐ inline-ல் வைக்க முடியுமா என்பதைத் தீர்மானிக்கிறது.

`SlotKey` `idx` மற்றும் `r#gen` ஆகியவற்றால் ஆகும்; `encode` / `decode` 64-பிட் வார்த்தை மற்றும் விசைக்கு இடையே மாற்றுகிறது. `CompleteAction` `None`, `Wake` மற்றும் `ReleaseSlot` ஆகும்.

### பக்க பலகை

`PagedSlab` 4KB பக்கங்களால் 64 இன்-ஃப்லைட் ஸ்ளாட்டுகளை மேலாண்மை செய்கிறது; `SLOT_PER_PAGE` ஒவ்வொரு பக்கத்திலும் ஸ்ளாட் எண்ணிக்கை; `Page` பக்க வடிவமைப்பு வகை; தொகுப்பு-நேர உறுதிப்படுத்தல் 4096 பைட் மற்றும் 4096 அளவீடு என்று இருக்க வேண்டும்.

- `new` / `with_min_keep_page`: அட்டவணையை உருவாக்குதல்; மற்றும் குறைந்தபட்சமாக வைத்திருக்க வேண்டிய பக்க எண்ணிக்கையை அமைத்தல்.
- `alloc` / `free` / `free_take_waker`: loaded slot-ஐ ஒதுக்கி key-ஐத் திருப்பித் தருகிறது, அல்லது key-ஐ வைத்து free செய்கிறது; cancel பாதையில் `free_take_waker` மூலம் நிறுத்தப்பட்ட waker-ஐப் பெற்று, borrow-க்கு வெளியே destruct செய்கிறது. free செய்த பிறகு generation எண் wrap-around ஆகி முன்னேறும்; slot எப்போதும் free bitmap-க்குத் திரும்பும்.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: விசை அடிப்படையில் மூல குறிப்பான், பகிர்ந்த விவரம் அல்லது தனித்த விவரம்; வயதாகிய விசைகள் `None` மீட்டமை.
- `reclaim_idle`: ஒரு-நோக்கிய நானோசெக்கண்ட் கடிகாரத்தை ஏற்கிறது; EWMA குறிப்பை அடிப்படையாகக் கொண்டு முழுமையான பக்கங்களை விடுவிக்கிறது மற்றும் பக்க எண்ணிக்கையை மீட்டமைக்கிறது.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: active slots எண், active pages எண் மற்றும் புதிய page-இன் generation எண் தொடக்கம்.

### Page-பிரிப்பு generation object slot table

`PagedGenSlab<T>` `[MaybeUninit<T>; 64]`-ஐ bitmap `occ`, `Page::drop` destruct guard மற்றும் hierarchical bitmap `hole` (`BitDir`) ஆகியவற்றுடன் பயன்படுத்தி, எந்த `T` object-ஐயும் நிர்வாகம் செய்கிறது; page-தளம் அளவிலான reclamation-உடன் fully empty pages-ஐ தானாகவே free செய்கிறது.

- `new`: empty table-ஐ உருவாக்குகிறது.
- `insert` / `try_insert_with`: slot-ஐ ஒதுக்கி generation-காப்பு key `SlabKey`-ஐ உருவாக்குகிறது; பின்னது construct காலத்தில் preset key-ஐ வைத்து external resource-ஐ bind செய்து, தோல்வி ஏற்பட்டால் zero-leak rollback செய்ய ஆதரிக்கிறது.
- `remove` / `get` / `get_mut`: key-ஐ வைத்து generation-ஐச் சரிபார்த்த பிறகு value-ஐ அகற்றுகிறது அல்லது borrow செய்கிறது; பழைய generation key `None` என்று திருப்பித் தருகிறது.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: EWMA watermark அளவுக்கு ஏற்ப, smooth demand-ஐ விஞ்சும் fully empty pages-ஐ free செய்கிறது; wrap-around விதிப்படி `gen_floor`-ஐ முன்னேற்றி ABA-ஐத் தடுக்கிறது; பின்னது caller-க்கு திருப்பப்பட்ட page indices-ஐ கூடுதலாகத் தெரிவிக்கிறது.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: live values-ஐ iterate செய்கிறது, size மற்றும் அடிப்படை page count-ஐக் கேட்கிறது.

### தலைமுறை அடர்த்தி ஸ்லாட் அட்டவணை

`GenSlab<T>` index அடிப்படையில் dense-ாக values-ஐ வைக்கிறது; free indices empty slot-இன் உடலில் link செய்யப்படுகின்றன; lookup-ல் generation upper-bound check ஒரு முறையும் status comparison ஒரு முறையும் மட்டுமே நடக்கிறது.

- `new` / `with_gen` / `with_gen_max`: table-ஐ உருவாக்குகிறது; புதிய slot-க்கான generation lower-bound அல்லது wrap-around upper-limit-ஐ set செய்யலாம்; lower-bound அல்லது upper-limit `1..=GEN_MAX`-இல் இல்லையெனில், lower-bound upper-limit-ஐ விட அதிகமாக இருந்தால் call site-ல் panic, constant calls compile-time-ல் error.
- `insert` / `remove`: value மற்றும் key-ஐ insert செய்கிறது, அல்லது key-ஐ வைத்து value-ஐப் பெறுகிறது; key-இன் generation எண் match ஆகவில்லை எனில் `remove` `None` என்று திருப்பித் தருகிறது.
- `get` / `get_mut` / `contains`: key-ஐ வைத்து live value-க்கு resolve செய்கிறது; expired keys மற்றும் table-க்கு வெளியே உள்ள indices அனைத்தும் `None` என்று திருப்பித் தருகின்றன.
- `iter` / `iter_mut`: keys-ஐக் கொண்டு live values-ஐ iterate செய்கிறது.
- `len` / `is_empty` / `slot_cnt`: live values எண், empty check மற்றும் allocated slots எண்.
- `reset` / `drain`: clear செய்து slot array-ஐ free செய்கிறது; ஒவ்வொரு index-க்கும் independent next generation-ஐ record செய்கிறது (index அடிப்படையில் use, rebuild ஆகாத tail அந்த index rebuild ஆகும் வரை hold), reset-க்கு முன்பு valid ஆக இருந்த keys, தொடர்புடைய index முதன்முறையாக rebuild ஆகும்போது invalidate ஆகின்றன.

`GEN_MAX`-ஐ generation எண் எட்டிய பிறகு 1-க்கு wrap around ஆகிறது; slots எப்போதும் reuse செய்ய முடியும், generation-கள் தீர்ந்தால் leak ஆவதில்லை.

### Flat slot table

`Slab<T>` `u32` index அடிப்படையில் dense-ாக values-ஐ வைக்கிறது; free indices empty slots-இன் உடலில் link செய்யப்படுகின்றன; handles-ல் generation எண் இல்லை, owner-இன் own reference counting reuse safety-ஐ உறுதிசெய்கிறது.

- `new`: empty table-ஐ உருவாக்குகிறது.
- `insert` / `remove`: value-ஐ bind செய்து index-ஐத் திருப்பித் தருகிறது, அல்லது index மூலம் value-ஐப் பெறுகிறது; stale index `None` என்று திருப்பித் தருகிறது.
- `get` / `get_mut`: index அடிப்படையில் live value-க்கு resolve செய்கிறது.
- `clear`: அனைத்து values-ஐயும் free செய்து slots-ஐ free list-க்குத் திருப்புகிறது.
- `len` / `is_empty` / `slot_cnt`: live values எண், empty check மற்றும் allocated slots எண்.

### தாமதப்படுத்தப்பட்ட பணி வரிசை

`DeferOwner` queue item-இன் owner-ஐ அடையாளம் காண்கிறது: `Weak<T>` strong count zero ஆன பிறகு invalidate ஆகிறது, `Rc<T>` எப்போதும் alive, `()` owner-ஐ வேறுபடுத்தாமல் இருப்பதைக் குறிக்கிறது; `is_alive` / `same_owner` pruning மற்றும் drain-க்குப் பயன்படுத்தப்படுகின்றன.

`DeferQueue<O, T>` `(owner, item)`-ஐச் சேமிக்கிறது, `Cell<bool>` மூலம் non-empty status-ஐ mirror செய்கிறது; empty check queue-ஐ borrow செய்வதில்லை.

- `new`: allocation இல்லாத empty queue-ஐ உருவாக்குகிறது.
- `push`: குறிப்பிட்ட owner-க்கு ஒரு item-ஐ add செய்கிறது.
- `is_empty` / `len`: queue empty ஆக உள்ளதா மற்றும் actual item count.
- `retain_other`: குறிப்பிட்ட owner-இன் items-ஐ நிராகரிக்கிறது, same thread-இல் உள்ள மற்ற loops-இன் items-ஐ hold செய்கிறது; loop close ஆகும்போது பயன்படுத்த.
- `drain_with`: queue-ஐ முழுவதுமாக எடுக்கிறது, alive owner-களுக்கு item-wise callback செயல்படுத்துகிறது; callback-இன் உள்ளே மீண்டும் `push` செய்யலாம், புதிய items அடுத்த round-க்கு hold செய்யப்படுகின்றன.
- `take_all`: அனைத்து items-ஐயும் எடுத்துக்கொள்கிறது (owner-கள் invalidate ஆனவையும் சேர்த்து).

### Weak hook table

`WeakHookList<T: ?Sized>` `Weak` மூலம் hooks-ஐ register செய்கிறது, `Weak<dyn Trait>`-ஐ support செய்கிறது, owner-இன் lifetime-ஐ extend செய்வதில்லை; strong handle buffer cross-round reuse செய்யப்படுகிறது, list empty ஆகி capacity `IDLE_CAP` (8)-ஐ விஞ்சினால் மட்டுமே free செய்யப்படுகிறது.

- `new`: allocation இல்லாத empty table-ஐ உருவாக்குகிறது.
- `register` / `register_rc`: முறையே `Weak<T>` அல்லது `&Rc<T>`-லிருந்து register செய்கிறது.
- `is_empty` / `len`: registered count, invalidated items-மும் சேர்த்து.
- `take_live` / `give_back`：உயிர்வாழும் ஹுக்குகளை தற்காலிகப் பஃபருக்கு மேம்படுத்தி, கடன் வாங்கல் முடியும்போது திருப்பி அளிக்கும்; இந்த இரு படிகளுக்கு இடையில் இடைவினைகள் பாதுகாப்பாக மீண்டும் சுழற்சியில் நுழையலாம்.
- `drain_with`：உள்ளே மேம்படுத்துதல், செயல்படுத்துதல் மற்றும் திருப்பி அளித்தல் ஆகியவற்றை முடிக்கும்; இடைவினையின் போது மீள்நுழைவு அனுமதிக்கப்படாது.
- `has_reclaim` (`T: ReclaimHook` தேவை): உயிர்வாழும் ஹுக்குகளில் எதுவாகவும் மீட்கக்கூடிய நினைவகத்தை இன்னும் வைத்திருக்கிறது; வெற்று சுழற்சி மீட்கலைத் தொடர்ந்து ஏற்பாடு செய்ய வேண்டுமா என்பதை இது முடிவடைய உதவும்.
- `has_idle_capacity` / `reclaim_idle`: `IDLE_CAP` அடிப்படையில் கூடுதல் பஃபர்களை அறிவித்து வெளியேற்றும்; `has_idle_capacity_with` மற்றும் `reclaim_idle_with` ஆகியவை தனிப்பயன் உடலை ஏற்கும்.
- `clear`: அனைத்து ஹுக்குகளையும் பஃபர்களையும் அழிக்கும்.

### தயார் சாவி

`ReadyKey` என்பது `idx` மற்றும் `r#gen` ஆகியவற்றால் ஆனது; `encode` / `decode` ஆகியவை 64-பிட் வார்டு மற்றும் சாவி இடையே மாற்றுகின்றன; epoll-இன் `udata`, kqueue-இன் `udata` மற்றும் முடிவுச் சாவி ஆகியவை பகிர்ந்துகொள்ளும் ABI ஆகும்.

- `new`: துணுக்கு இடக்குறியீடு மற்றும் தலைமுறை எண்ணைப் பொதிசெய்யும்.
- `encode` / `decode`: `u64` மற்றும் சாவி இடையே மாற்றும்; தலைமுறை எண் மேல் 32 பிட்களில் இருக்கும்.
- `GEN_MAX`: தலைமுறை எண்ணின் மேல்வரம்பு (2³¹ − 1); இதை எட்டியதும் 1-க்கு மீண்டும் திரும்பி வழங்கலைத் தொடரும்; துணுக்கு ஓய்வுபெறாது.
- `READY_PER_SEG`: ஒவ்வொரு பகுதியிலும் 64 தயார் துணுக்குகள்; பின்னிலை தனியாக துணுக்கு அணிகளைப் பிரித்துக்கொள்ள இது பயன்படும்.

`SignalTable` சிக்னல் சந்தா துணுக்குகளை வைத்திருக்கும்; `open` / `release` / `poll_next` / `clear_waker` ஆகியவை அனைத்தும் 8-பைட் `ReadyKey`-ஐ ஒரே மாதிரியாகப் பயன்படுத்தும்; `release` ஒரே தேடலில் சரிபார்ப்பையும் வெளியேற்றலையும் முடிக்கும்; `poll_next` முதலில் கேஷ் செய்யப்பட்ட சிக்னல்களை வழங்கி, பிறகு பிழைகளை வழங்கி, இறுதியாக விழிப்பூட்டியைப் பதிவு செய்து `Pending`-ஐத் திருப்பி அளிக்கும்.

## செயல்திறன் பரிசோதனை விவரங்கள்

${ ./bench/detail.md }
