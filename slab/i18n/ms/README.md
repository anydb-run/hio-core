[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Lapisan asas memori rendah runtime hio menyediakan tiga struktur untuk gelung peristiwa satu teras: rantaian tunggu intrusif, slot dalam proses yang diurus halaman, dan jadual yang menyimpan keadaan sedia deskriptor.

Panggilan sistem berasaskan penyelesaian memegang buffer dan struktur platform sehingga ia kembali, tetapi tugas mungkin dibatalkan terlebih dahulu; penjadual juga perlu mengosongkan pembangun mengikut tertib masuk dahulu keluar dahulu, dan mengekalkan peristiwa tepi yang dilaporkan kernel sekali sahaja di sisi pengguna. Ketiga-tiga struktur hanya dimiliki oleh satu teras dan tidak dikongsi merentas benang.

## Ciri utama

- Rantaian tunggu intrusif: `LinkNode` mengambil 16 bait, ditentukan oleh penunjuk depan dan belakang serta offset tetap; senarai berantai tidak memiliki elemen, `DrainGuard` menggunakan sentinel untuk melaksanakan pengosongan FIFO yang selamat daripada kemasukan semula, dan panggil balik boleh terus dimasukkan ke baris gilir selepas sentinel.
- Slot dalam proses: `InFlightSlot` tepat 64 bait, `SlotCtx` terletak pada offset 0, dan struktur hamparan platform boleh menyerahkan alamat slot terus kepada kernel.
- Muatan yatim: semasa pembatalan, muatan bersaiz tidak melebihi 24 bait dan penjajaran tidak melebihi 8 bait disimpan secara sebaris, manakala muatan lain dibungkus; kedua-duanya hanya dilepaskan apabila penyelesaian tiba, dan pemusnahan kekal pada teras pemilik.
- Papan halaman: setiap halaman 4KB, memuatkan 64 slot, peta bit `u64` dua peringkat masing-masing menggunakan sekali `trailing_zeros` untuk mencari halaman kosong dan slot kosong.
- Penuntutan semula adaptif: `PagedSlab::reclaim_idle` menggunakan EWMA integer untuk menganggarkan bilangan slot aktif, dan hanya melepaskan halaman yang topengnya penuh.
- Pencegahan ABA: kod generasi maksimum halaman yang dituntut semula menaikkan `gen_floor` monoton, halaman baharu bermula daripada kod generasi yang lebih tinggi, dan penyelesaian lewat tidak akan mengenai slot yang diguna semula.
- Cache sedia: `ReadySlot` tidak melebihi 48 bait, menyimpan `ReadyMask`, bilangan bait boleh dibaca serta pembangun pada sisi baca dan tulis; penuntutan semula segmen juga memerlukan semua slot kosong.
- Penentuan hidup dengan sekali perbandingan: slot meletakkan kod generasi sebagaimana adanya dalam 32 bit rendah perkataan 64 bit, dan bit tertinggi dikekalkan sebagai penanda bebas; kunci yang melebihi `GEN_MAX` ditolak terlebih dahulu, satu perbandingan sudah cukup untuk menentukan sama ada ia hidup, slot bebas, slot bersara dan entri direktori kosong tidak sepadan dengan mana-mana kunci, serta peristiwa lewat dan kunci palsu tidak dapat masuk.
- Cache slot terkini: slot yang baru dihantar atau dilepaskan, bersama alamat dan kunci, kekal dalam jadual; pendaftaran dan pembatalan pendaftarannya tidak membaca direktori dan tidak menyentuh peta bit; semasa menutup sambungan, yang dipadankan tepat ialah baris cache yang dipanaskan semasa menerima sambungan.
- Tiada kebergantungan luar: hanya menggunakan pustaka standard dan penegasan susun atur `hio_trait`, tanpa memperkenalkan kunci, atom atau jenis dikongsi merentas teras.
- Susun atur masa kompilasi: struktur kritikal ditetapkan saiz bait dan penjajarannya oleh `assert_size!` dan `assert_align!`.

## Susun atur fail

- `src/lib.rs`: eksport modul, semua jenis awam diimport dari akar crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` dan `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bait, kunci generasi dan konteks muatan yatim.
- `src/paged.rs`: halaman 4KB, peta bit dua peringkat dan penuntutan semula peringkat halaman.
- `src/ready.rs`: slot sedia dalam lingkungan 48 bait, direktori segmen dan cache sedia.
- `examples/slab_basic.rs`: demo lengkap yang boleh dijalankan.

## Penggunaan dan antara muka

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

Demo lengkap lihat [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Antara muka

### Senarai berantai intrusif

`LinkTarget` menyatakan offset bait `NODE_OFFSET` bagi `LinkNode` terbenam; sebaik nilai dimasukkan ke dalam rantaian, alamatnya mesti kekal tetap, dan demo mencapainya menggunakan `Box` serta pin.

`IntrusiveList<T>` tidak memiliki elemen, hanya menulis semula penunjuk nod.

- `new` / `is_empty`: mencipta rantaian kosong dan menyemak kekosongan.
- `push_back` / `push_front`: memasukkan ke dalam rantaian di hujung belakang atau hadapan, pemanggil menjamin sasaran kekal tetap dan tidak terangkai dalam rantaian lain.
- `peek_front` / `peek_back`: membaca sasaran hadapan dan belakang tanpa menanggalkannya daripada rantaian.
- `pop_front` / `pop_back`: menanggalkan daripada rantaian dan memulangkan sasaran.
- `remove`: menanggalkan sasaran tertentu dalam masa malar, memulangkan `false` jika belum dimasukkan ke dalam rantaian.
- `detach_all`: mengambil seluruh rantaian dalam masa malar, rantaian asal dikosongkan.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel menandakan sempadan pengosongan pusingan ini di hujung rantaian, dan hanya elemen sebelum sentinel dikeluarkan.

`DrainGuard::new` menggantung sentinel di hujung rantaian, `pop_next` memulangkan elemen sebelum sentinel secara berturutan; apabila pengawal dimusnahkan, sentinel ditanggalkan. Semasa pengosongan, panggil balik hanya boleh `push_back` atau `remove`; elemen baharu jatuh selepas sentinel dan tidak memanjangkan pusingan ini.

### Slot dalam proses

`SlotState` ialah `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` dan `OrphanNotif`.

`InFlightSlot` tetap 64 bait, keadaan dan penanda yatim dimampatkan ke dalam bait yang sama.

- `new`: mencipta slot bebas dengan kod generasi yang ditentukan.
- `arm`: slot beralih daripada bebas ke `Submitted`, merekod jenis operasi dan penanda bantu.
- `register_waker` / `complete` / `complete_notif`: mendaftar pembangun, melaksanakan penyelesaian; operasi dua peringkat memasuki `PendingNotif` terlebih dahulu, kemudian peringkat kedua melengkapkan dan membangunkan.
- `take_result`: selepas selesai, mengambil kod hasil dan penanda penyelesaian.
- `abandon`: menyerahkan muatan apabila tugas ditinggalkan; muatan bersaiz tidak melebihi 24 bait dan penjajaran tidak melebihi 8 bait disimpan secara sebaris, yang lain dibungkus, dan hanya dimusnahkan apabila penyelesaian tiba; memulangkan `true` bermaksud slot boleh dilepaskan serta-merta.
- `abandon_keep_ctx`: apabila kernel masih memegang struktur hamparan konteks, hanya keadaan diubah dan muatan tidak ditulis.
- `reset_free`: mengosongkan slot dan memajukan kod generasi; apabila kod generasi habis, melaporkan tidak boleh diguna semula.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: membaca keadaan, penanda dan kod generasi.
- `ctx_raw_ptr` / `raw_ctx_ptr`: mendapatkan alamat mentah konteks; `gen_raw` / `is_free_raw` membaca kod generasi dan keadaan bebas tanpa membentuk rujukan.

`SlotCtx` ialah kesatuan 32 bait, offset 0 bertindih dengan alamat slot.

- `empty` / `is_inline`: mencipta konteks kosong, menentukan sama ada muatan boleh disimpan secara sebaris.
- `raw_ptr`: pandangan mentah 32 bait yang diserahkan kepada platform.
- `store_orphan` / `drop_orphan`: menulis muatan yatim dan memasang pemusnah, atau melepaskannya pada teras pemilik.

`SlotKey` terdiri daripada `idx` dan `r#gen`, `encode` / `decode` menukar antara perkataan 64 bit dan kunci. `CompleteAction` ialah `None`, `Wake` dan `ReleaseSlot`.

### Papan halaman

`PagedSlab` mengurus 64 slot dalam proses dengan halaman 4KB, `SLOT_PER_PAGE` ialah bilangan slot setiap halaman, `Page` ialah jenis susun atur halaman, dengan penegasan masa kompilasi 4096 bait dan penjajaran 4096.

- `new` / `with_min_keep_page`: mencipta jadual dan menetapkan bilangan minimum halaman yang dikekalkan.
- `alloc` / `free`: memperuntukkan slot yang telah dimuatkan dan memulangkan kunci, atau melepaskan mengikut kunci; slot yang kod generasinya habis bersara dan tidak kembali ke peta bit bebas.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: mendapatkan penunjuk mentah, pandangan kongsi atau pandangan eksklusif mengikut kunci; kunci basi memulangkan `None`.
- `reclaim_idle`: menerima jam monotonik nanosaat, melepaskan halaman yang kosong sepenuhnya mengikut sasaran EWMA dan memulangkan bilangan halaman.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: bilangan slot aktif, bilangan halaman aktif, bait yang digunakan dan titik permulaan kod generasi halaman baharu.

### Jadual sedia

`ReadyTable` menyimpan keadaan deskriptor dalam segmen 64 slot, `READY_PER_SEG` ialah bilangan slot setiap segmen.

- `new` / `with_min_keep_seg`: mencipta jadual dan menetapkan bilangan minimum segmen yang dikekalkan.
- `register` / `unregister`: mendaftar deskriptor dan memulangkan `ReadyKey`, atau membatalkan pendaftaran mengikut kunci dan memajukan kod generasi; slot yang baru dilepaskan diberi keutamaan, selebihnya mengambil slot bebas terendah.
- `mark_ready`: menggabungkan bit sedia dan petunjuk bilangan bait boleh dibaca, memulangkan pembangun yang dibangunkan pada sisi baca dan tulis.
- `take_rd_hint` / `peek_rd_hint`: mengambil atau membaca petunjuk bilangan bait boleh dibaca; kunci basi memulangkan `None`.
- `poll_read` / `poll_write`: jika sudah sedia, memulangkan topeng cache; jika tidak, mendaftar pembangun semasa dan memulangkan `Pending`; kunci basi memulangkan `Ready(None)`.
- `clear_ready`: membuang bit sedia yang ditentukan; apabila bit boleh dibaca dikosongkan, petunjuk bait turut dibuang.
- `reclaim_idle`: melepaskan segmen yang kosong sepenuhnya dan memulangkan bilangan segmen; segmen yang mengandungi slot bersara dikekalkan.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: penunjuk mentah dan statistik aktif.

`ReadyMask` ialah set 4 bit tertutup (disimpan sebagai `u8`), dengan `EMPTY`, `READ`, `WRITE`, `EOF` dan `ERR` sebagai bit tetap; `from_raw` membuang bit yang tidak diketahui, `raw`, `is_empty`, `has`, `has_any`, `union` dan `without` menyediakan operasi bit, dan ia juga melaksanakan `BitOr`, `BitOrAssign` serta `BitAnd`.

`ReadyKey` terdiri daripada `idx` dan `r#gen`, `encode` / `decode` menukar antara perkataan 64 bit dan kunci. Kod generasi tidak melebihi `GEN_MAX` (2³¹ − 1); slot yang mencapai had akan bersara dan tidak lagi diserahkan. `ReadySlot` menyediakan `new`, `r#gen`, `rd_hint` dan `ready_mask`.
