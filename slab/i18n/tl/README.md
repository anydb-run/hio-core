# hio_slab

Ang low-memory base layer ng hio habang tumatakbo, na nagbibigay ng invasive wait chain para sa single-core event loop, mga in-flight slot na may page management, shared ready keys para sa edge backends, at isang signal subscription slot table.

Pinapanatili ng mga completion-style system call ang buffer at platform structure hanggang sa bago mag-return, pero maaaring kanselahin muna ang task; kailangan ding ubusin ng scheduler ang mga waker ayon sa FIFO order, at iwanan sa user side ang mga edge event na isang beses lang iniuulat ng kernel. Ang bawat isa sa mga structure na ito ay para lang sa isang core at hindi ibinabahagi sa pagitan ng mga thread.

## Pagsusuri sa performance

${ ./bench.md }

## Pangunahing Tampok

- Intrusive na wait chain: 16 byte ang `LinkNode`, at matatagpuan ito sa pamamagitan ng mga pointer paharap at pabalik at ng fixed offset; hindi pag-aari ng listahan ang mga elemento. Gumagamit ang `DrainGuard` ng sentinel para sa reentrancy-safe na first-in, first-out na pag-drain, at maaaring magpatuloy ang mga callback sa pag-queue pagkatapos ng sentinel.
- In-flight slot: eksaktong 64 byte ang `InFlightSlot`, nasa offset 0 ang `SlotCtx`, at maaaring direktang ibigay ng overlay structure ng platform ang address ng slot sa kernel.
- Orphan payload: sa pagkansela, inline na iniimbak ang mga payload na hindi hihigit sa 24 byte ang laki at hindi hihigit sa 8 byte ang alignment, habang naka-box ang iba pang payload; parehong inilalabas lamang ang mga ito kapag dumating ang completion, at nananatili pa rin sa may-aring core ang destruction.
- Paged slab: 4KB bawat page at kasya ang 64 na slot; isinasama ng `hio_trait::BitDir` ang unang bitmap word, at ginagamit ang `trailing_zeros` nang isang beses para mahanap ang bakanteng page at bakanteng slot.
- Adaptive reclaim: Tinatantiya ng `PagedSlab::reclaim_idle` ang bilang ng mga aktibong slot gamit ang `hio_trait::EwmaWatermark`, at mga page lang na puno ang lahat ng bit sa mask ang pinapalaya.
- Pag-iwas sa ABA: Kapag nire-reclaim ang mga page, itinataas ang `gen_floor` ayon sa wraparound rule; magsisimula ang mga bagong page sa na-update na generation, kaya hindi tatama ang mga nahuling completion sa mga muling ginamit na slot.
- Generational dense slot table: Ginagamit ng `GenSlab<T>` ang `entry_li` para siksik na mag-imbak ng mga value, at ginagawang linked list ng mga bakanteng index ang mga ito para ikabit sa mismong mga slot; kapag 16-byte lang ang `u64` payload, 16 bytes lang ang kinakain ng bawat slot, at O(1) ang pag-parse ng key. Sinusuportahan ng `iter` / `iter_mut` ang pag-traverse na may key; pagdating sa pinakamataas na generation, magwa-wraparound ito pabalik sa 1, kaya palaging muling magagamit ang mga slot. Nagpapanatili ang `reset` / `drain` ng hiwalay na susunod na generation para sa bawat index, at nawawalan ng bisa ang mga lumang key kapag muling binuo.
- Flat slot table: Gumagamit ang `Slab<T>` ng `u32` index para sa addressing, magkakasunod ang mga value, at ginagawang linked list ng mga bakanteng index ang mga ito para ikabit sa mismong mga slot; sa pag-insert, ginagamit muli ang pinakamalapit na butas. Walang generation number ang mga handle at ipinapasa sa may-ari na protektado na ng reference counting; walang allocation sa steady state.
- Weak hook table: Itinataas ng `WeakHookList<T>` ang mga weak hook sa isang muling ginagamit na strong-handle buffer, kaya walang allocation sa steady-state round; pinapatakbo ng `take_live` / `give_back` ang mga callback nang hindi nanghihiram, at tinutukoy ng `has_reclaim` kung kailangan pa ring mag-wake sa idle loop.
- Buffer-recovery guard: Nasa `hio_trait` ang `RawGuard` at iba't ibang typed guard, at muling binubuo nito ang token sa destruction o sa hayagang pag-recover; hindi umaasa ang slot table mismo sa implementasyon ng buffer contract.
- Deferred work queue: Iniimbak ng `DeferQueue<O, T>` gamit ang `RefCell` ang mga item na dapat isagawa sa kasalukuyang core; kapag na-dereference ang handle habang hiniram sa loop, inililipat nito ang trabahong pag-release sa susunod na round. Para ubusin ang queue, kinukuha muna ito nang buo, at maaaring mag-enqueue nang reentrantly ang mga callback.
- Ready key: Pinagsasama ng `ReadyKey` ang slot index at generation sa isang 64-bit word; ang `encode` / `decode` ay ang ABI na pinagsasaluhan ng epoll `udata`, kqueue `udata`, at completion key. Itinatakda ng `GEN_MAX` at `READY_PER_SEG` ang maximum na generation at bilang ng slot bawat segment.
- Signal slot table: Ginagamit muli ng `SignalTable` ang mga slot gamit ang 8-byte na `ReadyKey`, nagpapanatili ng per-core arm count ayon sa uri ng signal, at nagca-cache ng mga signal na dapat i-deliver, error, at waker; isang lookup lang ang kailangan para mag-release.
- Portable base: Kinocompile gamit ang `#![no_std]` + `alloc`, at maliban sa `hio_trait`, walang anumang lock, atomic, o cross-core shared type na ini-import. Sa Unix at Windows lang ginagamit ang platform allocation at virtual-memory commit; para sa mga target na walang operating system, bumabalik ito sa global allocator.
- Paged generational object slot table: Iniimbak ng `PagedGenSlab<T>` ang anumang value na `T` gamit ang `[MaybeUninit<T>; 64]`, isang 64-bit occupancy bitmap na `occ`, at isang hierarchical bitmap na `hole` (`BitDir`), kaya hindi na kailangan ang overhead ng `Option<T>` discriminator. Pinagsasaluhan ng `reclaim_idle` at `PagedSlab` ang EWMA watermark; pagkatapos ng biglaang load, pinapanatili nito ang mga page sa halip na paulit-ulit itong buksan at isara.
- Layout sa compile time: itinatakda ng `assert_size!` at `assert_align!` ang laki sa byte at alignment ng mahahalagang istruktura.

## Feature gating

- `std` (default): Ipinapasa lang ang `hio_trait/std`, kaya hindi nagbabago ang build behavior ng host.
- Kapag naka-off ang default feature, kinocompile ang crate gamit ang `#![no_std]` + `alloc` at maaaring muling gamitin sa `target_os = "none"`; ang platform virtual-memory commit ay babalik sa global allocator.

## Ayos ng mga File

- `src/lib.rs`: mga export ng module; lahat ng pampublikong type ay ini-import mula sa crate root.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, at `DrainGuard`.
- `src/slot.rs`: 64-byte na `InFlightSlot`, mga gen key, at orphan payload context.
- `src/paged.rs`: mga 4KB na pahina, two-level na bitmap, at page-level na pag-reclaim.
- `src/paged_gen.rs`: Ang 64-slot na `[MaybeUninit<T>; 64]` paged generational slot table na `PagedGenSlab<T>` at ang `SlabKey`.
- `src/gen_slab.rs`: Ang generational dense slot table na `GenSlab<T>`.
- `src/slab.rs`: Ang flat slot table na `Slab<T>` na gumagamit ng `u32` index para sa addressing.
- `src/defer.rs`: Ang per-core deferred work queue na `DeferQueue` at ang `DeferOwner` para matukoy ang may-ari.
- `src/weak_hook.rs`: Ang weak hook table na `WeakHookList` at ang idle-capacity threshold na `IDLE_CAP`.
- `src/ready_key.rs`: Ang `ReadyKey`, `GEN_MAX`, at `READY_PER_SEG`.
- `src/signal.rs`: Ang signal subscription slot table na `SignalTable` at ang resulta ng polling na `SignalPoll`.
- `src/waker.rs`: Ang single-slot waker na `WakerSlot`, na gumagamit ng ganap na ligtas na `Cell<Option<Waker>>` para mapalitan at makuha ng mga stack-based waiting node ang waker nang nasa labas ng borrow.
- `src/weak_hook.rs`: Ang `WeakHookList<T>` weak hook registry, na sumusuporta sa pagtanggal, pag-ubos, at pag-reclaim ng idle capacity.
- `examples/slab_basic.rs`: kumpleto at mapapatakbong demo.

## Paggamit at Interface

```rust
//! Pagsasanay sa mga pangunahing bahagi ng `hio_slab`: invasive wait chain at paged in-flight slots.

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

/// Limitasyon para sa mga inlined orphan na may payload na higit sa 24 bytes, at ginagawa itong `!Send` gamit ang `Rc`.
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

/// Isang waiter na may nakapaloob na link node sa isang fixed offset.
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

// SAFETY: Sa buong lifetime ng `Waiter`, nananatili sa parehong byte offset ang `node`,
// at bawat naka-link na waiter ay nakalagay sa isang fixed na `Box` kaya hindi ito gumagalaw.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Invasive chain: Ang mga fixed na waiter ay pumapasok sa queue mula sa dulo, at inuubos ng guard ayon sa FIFO order,
  // sa destruction, inaalis ang sentinel mula sa chain.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: Ang naka-box na waiter ay nananatiling fixed sa buong proseso ng pag-ubos,
    // at isang beses lang itong ini-link sa chain na ito.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: Ang sentinel ay nananatiling fixed habang buhay ang guard, hindi pa ito naka-link sa simula,
  // at hindi hinahiram ang listahan kapag nade-destroy ang guard.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: Ang na-pop na waiter ay hawak pa rin ng `waiter_li`, na may lifetime na mas mahaba kaysa sa loop,
    // kaya nananatili itong fixed.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slots: Ipinapakita ng hiwalay na slot ang `arm`; ang paged slot table ay nagbibigay ng mga key na may generational protection,
  // at nire-reclaim ang mga page na ganap nang walang laman.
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

  // Ang isinukbit na future ay naglilipat ng payload na malaki kaysa sa inline buffer. Ang slot ay nagkakabalot nito,
  // at pinapakawalan lamang kapag dumating na ang pagkumpleto ng kernel.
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

Para sa kumpletong demonstrasyon, tingnan ang [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interface

### Intrusive na Listahan

Tinutukoy ng `LinkTarget` ang byte offset na `NODE_OFFSET` ng naka-embed na `LinkNode`; kapag na-link na ang value, kailangang manatiling nakapirmi ang address nito, na ginagawa sa demo gamit ang `Box` at pin.

Hindi pag-aari ng `IntrusiveList<T>` ang mga elemento; binabago lamang nito ang mga pointer ng node.

- `new` / `is_empty`: lumikha ng walang lamang listahan at suriin kung walang laman ito.
- `push_back` / `push_front`: i-link sa dulo o sa simula; tinitiyak ng caller na nakapirmi ang target at hindi ito naka-link sa ibang listahan.
- `peek_front`: Binabasa ang target sa unahan ng chain nang hindi ito inaalis.
- `pop_front` / `pop_back`: alisin sa listahan at ibalik ang target.
- `remove`: alisin ang tinukoy na target sa constant time; nagbabalik ng `false` kapag hindi ito naka-link.
- `detach_all`: kunin ang buong listahan sa constant time, at lilinisin ang orihinal na listahan.

Naglalagay ang `DrainGuard::new` ng sentinel sa dulo ng listahan, at sunud-sunod na ibinabalik ng `pop_next` ang mga elemento bago ang sentinel; inaalis ang sentinel kapag na-destruct ang guard. Sa panahon ng pag-drain, maaari lamang mag-`push_back` o mag-`remove` ang mga callback; nalalagay ang mga bagong elemento pagkatapos ng sentinel at hindi pinahahaba ang kasalukuyang round.

### In-flight Slot

Ang `SlotState` ay `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, at `OrphanNotif`.

Fiksadong 64 byte ang `InFlightSlot`, at pinagsasama sa iisang byte ang state at orphan flag.

- `new`: lumikha ng bakanteng slot na may tinukoy na gen.
- `arm`: lumilipat ang slot mula sa free papunta sa `Submitted`, at itinatala ang uri ng operasyon at mga auxiliary flag.
- `register_waker` / `complete` / `complete_notif`: magrehistro ng waker at ilapat ang completion; pumapasok muna ang two-stage na operasyon sa `PendingNotif`, at gigising lamang matapos makumpleto ang ikalawang yugto.
- `take_result`: kunin ang result code at completion flag pagkatapos makumpleto.
- `abandon`: Kapag tinapon ang task, inililipat nito ang payload; ang payload na hindi lampa sa 24 bytes sa laki at hindi hihigit sa 8 bytes sa alignment ay ini-inline, ang iba ay nakakakita sa box, at dinideconstruct lamang kapag umabot ang completion. Nagbabalik ng `(puwedeng pakawalan agad, napapailing na waker)`, at ibinabalik ang waker sa caller upang dinideconstruct nito sa labas ng borrowing.
- `abandon_keep_ctx`：Kapag hawak pa rin ng kernel ang context override structure, binabago lang nito ang state at hindi nagsusulat ng payload; ibinabalik din nito ang `(maaaring palayain agad, waker na ipinahinto)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: basahin ang state, mga flag, at gen.
- `ctx_raw_ptr` / `raw_ctx_ptr`：Kinukuha ang orihinal na address ng context; binabasa ng `gen_raw` ang code nang hindi bumubuo ng reference.

Ang `SlotCtx` ay isang 32-byte union, at ang offset 0 ay kasabay ng address ng slot. Ang pagsulat ng payload, destrukksiyon, at platform override view ay isinasagawa lahat sa loob ng `InFlightSlot`.

- `is_inline`: Tinutukoy kung maaaring i-inline ang pag-imbak ng payload.

Binubuo ang `SlotKey` ng `idx` at `r#gen`, at nagko-convert ang `encode` / `decode` sa pagitan ng 64-bit na salita at key. Ang `CompleteAction` ay `None`, `Wake`, at `ReleaseSlot`.

### Paged Slab

Pinamamahalaan ng `PagedSlab` ang 64 in-flight slot gamit ang mga 4KB na pahina, ang `SLOT_PER_PAGE` ay bilang ng slot bawat pahina, at ang `Page` ay uri ng page layout na may compile-time na assertion na 4096 byte ang laki at 4096 ang alignment.

- `new` / `with_min_keep_page`: lumikha ng talahanayan at itakda ang pinakamababang bilang ng pahinang pananatilihin.
- `alloc` / `free` / `free_take_waker`: Nag-a-allocate ng na-load na slot at ibinabalik ang key, o nagpapalaya batay sa key; sa cancellation path, ginagamit ang `free_take_waker` upang makuha ang ipinahintong waker at isagawa ang destrukksiyon sa labas ng borrow. Pagkatapos palayain, iikot at uusad ang code, at laging babalik ang slot sa free bitmap.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kunin ayon sa key ang raw pointer, shared view, o exclusive view; nagbabalik ng `None` ang lipas nang key.
- `reclaim_idle`: tumatanggap ng monotonic na nanosecond clock, nagpapalaya ng mga ganap na walang lamang pahina ayon sa EWMA target, at nagbabalik ng bilang ng pahina.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Bilang ng mga aktibong slot, bilang ng mga aktibong page, at panimulang code para sa mga bagong page.

### Talaan ng mga slot ng paged generation object

Ang `PagedGenSlab<T>` ay gumagamit ng `[MaybeUninit<T>; 64]` kasama ng bitmap na `occ`, `Page::drop` destruction guard, at hierarchical bitmap na `hole` (`BitDir`) upang pamahalaan ang anumang object na `T`, at awtomatikong pinapalaya ang mga ganap na walang laman na page kasabay ng page-level reclamation.

- `new`: Lumilikha ng walang laman na talaan.
- `insert` / `try_insert_with`: Nag-a-allocate ng slot at bumubuo ng generation protection key na `SlabKey`; sinusuportahan ng huli ang pag-bind ng external resources sa isang paunang itinakdang key habang kinokonstrak, at nagro-roll back nang walang leak kapag nabigo.
- `remove` / `get` / `get_mut`: Sinusuri ang generation gamit ang key, pagkatapos ay inaalis o hinhihiram ang value; ang lumang generation key ay nagbabalik ng `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: Nagpapalaya ng mga ganap na walang laman na page na lampas sa smooth demand batay sa EWMA water level, at umuusad ang `gen_floor` ayon sa wraparound rule upang maiwasan ang ABA; ipinapaalam din ng huli sa caller ang mga index ng mga naibalik na page.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Nag-i-iterate sa mga aktibong value, at kumukuha ng sukat at bilang ng mga underlying page.

### Generation-dense slot table

Ang `GenSlab<T>` ay naglalagay ng mga value nang siksik ayon sa index; ang mga libreng index ay ikinakabit sa sarili nilang mga slot, at ang paghahanap ay nagsasagawa lamang ng isang check sa maximum code at isang paghahambing sa state.

- `new` / `with_gen` / `with_gen_max`: Lumilikha ng table at maaaring magtakda ng generation lower bound o wraparound upper bound para sa mga bagong slot; kapag ang lower o upper bound ay wala sa `1..=GEN_MAX`, o kapag mas mataas ang lower bound kaysa sa upper bound, magpi-panic ito sa call site; ang mga constant call ay magdudulot ng error sa compile time.
- `insert` / `remove`: Nagdaragdag ng value at key, o kumukuha ng value gamit ang key; kapag hindi tumutugma ang code ng key, nagbabalik ang `remove` ng `None`.
- `get` / `get_mut` / `contains`: Nagre-resolve sa aktibong value gamit ang key; parehong nagbabalik ng `None` ang mga expired na key at mga index na wala sa table.
- `iter` / `iter_mut`: Nag-i-iterate sa mga aktibong value kasama ang kanilang mga key.
- `len` / `is_empty` / `slot_cnt`: Bilang ng mga aktibong value, pagtukoy kung walang laman, at bilang ng mga na-allocate na slot.
- `reset` / `drain`: Nililinis at pinapalaya ang slot array, habang nagtatala ng hiwalay na susunod na generation para sa bawat index (ginagamit ayon sa index, at ang mga natitirang bahagi sa dulo na hindi pa muling nabuo ay pinapanatili hanggang sa muling buuin ang index na iyon); ang mga key na valid pa bago ang reset ay nagiging invalid sa unang muling pagbuo ng kaukulang index.

Kapag umabot na sa `GEN_MAX`, iikot ang code pabalik sa 1; laging maaaring muling gamitin ang mga slot at hindi magkakaroon ng leak dahil sa pagkaubos ng generation.

### Flat slot table

Ang `Slab<T>` ay naglalagay ng mga value nang siksik ayon sa `u32` index; ang mga libreng index ay ikinakabit sa sarili nilang mga slot; ang mga handle ay walang code, at ang reference counting ng mismong may-ari ang nagsisiguro sa kaligtasan ng muling paggamit.

- `new`: Lumilikha ng walang laman na table.
- `insert` / `remove`: Nagbubuklod ng value at nagbabalik ng index, o kumukuha ng value gamit ang key; ang mga invalid na index ay nagbabalik ng `None`.
- `get` / `get_mut`: Nagre-resolve sa aktibong value gamit ang index.
- `clear`: Pinapalaya ang lahat ng value at ibinabalik ang mga slot sa free table.
- `len` / `is_empty` / `slot_cnt`: Bilang ng mga aktibong value, pagtukoy kung walang laman, at bilang ng mga na-allocate na slot.

### Delayed work queue

`DeferOwner` ang tumutukoy kung kaninong may-ari nabibilang ang isang queue item: ang `Weak<T>` ay nagiging invalid kapag umabot na sa zero ang strong count, habang ang `Rc<T>` ay palaging buhay; ang `()` ay nangangahulugang hindi ito nag-iiba-iba ayon sa may-ari; ginagamit ang `is_alive` / `same_owner` para sa pagtanggal at pag-drain.

Ang `DeferQueue<O, T>` ay nag-iimbak ng `(may-ari, item)` at gumagamit ng `Cell<bool>` upang i-mirror ang non-empty state, kaya hindi kailangang hiramin ang queue para malaman kung ito ay walang laman.

- `new`: Lumilikha ng walang laman na queue na hindi nag-a-allocate.
- `push`: Nagdaragdag ng isang item para sa isang partikular na may-ari.
- `is_empty` / `len`: Sinusuri kung walang laman ang queue at kung ilan ang aktwal na item.
- `retain_other`: Tinatapon ang mga item ng isang partikular na may-ari habang pinapanatili ang mga item mula sa ibang loop sa parehong thread; ginagamit ito kapag nagsasara ang isang loop.
- `drain_with`: Kinukuha ang buong queue at isinasagawa ang isang callback sa bawat item para sa mga buhay na may-ari; maaaring mag-`push` muli sa loob ng callback, at ang mga bagong item ay maiiwan para sa susunod na round.
- `take_all`: Kinukuha ang lahat ng item (kasama ang mga may-ari na expired na).

### Weak hook table

Ang `WeakHookList<T: ?Sized>` ay nagre-register ng mga hook gamit ang `Weak`, sumusuporta sa `Weak<dyn Trait>`, at hindi nagpapahaba ng buhay ng may-ari; muling ginagamit ang buffer para sa mga strong handle sa pagitan ng mga round, at pinapalaya lamang ito kapag walang laman ang listahan at lumampas na ang kapasidad sa `IDLE_CAP` (8).

- `new`: Lumilikha ng walang laman na table na hindi nag-a-allocate.
- `register` / `register_rc`: Nagre-register mula sa `Weak<T>` o `&Rc<T>`, ayon sa pagkakasunod-sunod.
- `is_empty` / `len`: Bilang ng mga nakarehistrong item, kasama ang mga expired na.
- `take_live` / `give_back`: i-upgrade ang mga live hook papunta sa pansamantalang buffer at ibalik pagkatapos ng paghiram; ligtas na muling pumasok ang callback sa loop sa pagitan ng dalawang hakbang na ito.
- `drain_with`: kumpletuhin ang upgrade, pagpapatakbo, at pagbabalik sa loob; hindi maaaring muling pumasok ang callback habang tumatakbo.
- `has_reclaim` (nangangailangan ng `T: ReclaimHook`): may hawak pa sa isang live hook ang memoryang maaaring i-reclaim, para mapagpasyahan ng idle loop kung ipagpapatuloy ang pag-iskedyul ng reclaim.
- `has_idle_capacity` / `reclaim_idle`: i-report at pakawalan ang sobrang buffer ayon sa `IDLE_CAP`; tumatanggap ng custom threshold ang `has_idle_capacity_with` at `reclaim_idle_with`.
- `clear`: itapon ang lahat ng hook at buffer.

### Mga susi para sa pagiging handa

`ReadyKey` ay binubuo ng `idx` at `r#gen`; ang `encode` / `decode` ay nagco-convert sa pagitan ng 64-bit word at susi, at ito ang ABI na pinagsasaluhan ng `udata` ng epoll, `udata` ng kqueue, at completion key.

- `new`: i-package ang slot index at code.
- `encode` / `decode`: mag-convert sa pagitan ng `u64` at susi, inilalagay ang code sa mas mataas na 32 bit.
- `GEN_MAX`: ang pinakamataas na halaga ng code (2³¹ − 1); kapag naabot na, mag-wrap around pabalik sa 1 at ipagpatuloy ang pag-deliver, hindi inaalis ang slot.
- `READY_PER_SEG`: 64 ready slot bawat segment, para gamitin ng backend sa pag-allocate ng sarili nitong slot array.

`SignalTable` ay nag-iimbak ng mga slot para sa signal subscription; ang `open` / `release` / `poll_next` / `clear_waker` ay pare-parehong gumagamit ng 8-byte na `ReadyKey`; isinasagawa ng `release` ang verification at release sa iisang paghahanap, at inuuna ng `poll_next` ang pag-deliver ng naka-cache na signal, pagkatapos ang error, at sa huli nagpaparehistro ng waker at nagbabalik ng `Pending`.

## Detalye ng pagsusuri sa performance

${ ./bench/detail.md }
