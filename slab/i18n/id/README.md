# hio_slab

Lapisan dasar memori rendah untuk runtime hio, menyediakan rantai penantian invasif, slot dalam transit berbasis paging, kunci kesiapan yang dibagikan di backend tepi, serta tabel slot langganan sinyal untuk event loop single-core.

Panggilan sistem tipe completion memegang buffer dan struktur platform hingga sebelum kembali, tetapi tugasnya mungkin sudah dibatalkan lebih dulu; penjadwal juga harus mengosongkan waker sesuai urutan FIFO, serta mempertahankan event tepi yang hanya dilaporkan sekali oleh kernel di sisi pengguna. Semua struktur ini hanya milik satu core dan tidak dibagikan antartread.

## Evalu

${ ./bench.md }

## Ciri Utama

- Daftar tunggu intrusif: `LinkNode` berukuran 16 byte, diposisikan oleh penunjuk depan-belakang dan offset tetap; daftar tidak memiliki elemen, `DrainGuard` menggunakan sentinel untuk pengurasan FIFO yang aman dari re-entrancy, callback dapat terus memasukkan elemen setelah sentinel.
- Slot in-flight: `InFlightSlot` tepat 64 byte, `SlotCtx` berada di offset 0, struktur overlay platform dapat menyerahkan alamat slot langsung ke kernel.
- Beatan yatim: saat pembatalan, beban dengan ukuran tidak melebihi 24 byte dan alignment tidak melebihi 8 byte disimpan inline, sisanya dibungkus (boxed); keduanya baru dilepas saat completion tiba, destruksi tetap di core pemilik.
- Paged slab: setiap halaman 4KB, menampung 64 slot; `hio_trait::BitDir` meng-inline kata bitmap pertama, masing-masing memakai sekali `trailing_zeros` untuk menemukan halaman kosong dan slot kosong.
- Pemulihan adaptif: `PagedSlab::reclaim_idle` menggunakan `hio_trait::EwmaWatermark` untuk memperkirakan jumlah slot aktif, hanya membebaskan halaman yang maskernya penuh.
- Pencegahan ABA: saat memulihkan halaman, `gen_floor` maju sesuai aturan wraparound; halaman baru dimulai dari generasi yang lebih baru sehingga penyelesaian terlambat tidak akan mengenai slot yang digunakan kembali.
- Tabel slot padat generasional: `GenSlab<T>` menyimpan nilai secara padat melalui `entry_li`, indeks bebas diuntaikan sebagai linked list ke slot kosong itu sendiri; untuk beban `u64`, setiap slot hanya menempati 16 byte; resolusi O(1) per kunci. `iter` / `iter_mut` melakukan iterasi dengan kunci; setelah kode mencapai batas atas, ia berputar kembali ke 1, slot selalu dapat digunakan kembali, `reset` / `drain` menyimpan generasi berikutnya secara terpisah untuk setiap indeks, dan kunci lama menjadi tidak valid saat dibangun ulang.
- Tabel slot datar: `Slab<T>` menggunakan indeks `u32` untuk pengalamatan, nilai disimpan secara berurutan, indeks bebas diuntaikan ke slot kosong itu sendiri, penyisipan menggunakan kembali lubang terdekat; handle tidak membawa kode, diserahkan kepada pemilik yang sudah dilindungi penghitungan referensi, tanpa alokasi dalam kondisi stabil.
- Tabel hook lemah: `WeakHookList<T>` meningkatkan hook lemah menjadi buffer handle kuat yang dapat digunakan kembali, tanpa alokasi pada putaran stabil; `take_live` / `give_back` memungkinkan callback dieksekusi di luar peminjaman, `has_reclaim` memungkinkan siklus pengosongan menentukan apakah masih perlu membangunkan.
- Pelindung pemulihan buffer: `RawGuard` dan berbagai pelindung bertipe berada di `hio_trait`, membangun kembali token saat destruktor atau pemulihan eks
- Antrean kerja tertunda: `DeferQueue<O, T>` menggunakan `RefCell` untuk menyimpan item yang menunggu eksekusi di inti ini; jika handle di-drop saat loop sedang meminjam, pekerjaan pelepasan dijadwalkan ke putaran berikutnya; saat mengosongkan, antrean diambil secara keseluruhan terlebih dahulu, dan callback dapat masuk ke antrean secara reentrant.
- Kunci siap: `ReadyKey` memuatkan indeks slot dan kode ke dalam satu kata 64-bit; `encode` / `decode` adalah ABI yang dibagikan oleh `udata` epoll, `udata` kqueue, dan kunci penyelesaian; `GEN_MAX` dan `READY_PER_SEG` menetapkan batas atas kode dan jumlah slot per segmen.
- Tabel slot sinyal: `SignalTable` menggunakan `ReadyKey` 8-byte untuk mereplikasi slot, mempertahankan penghitung arm per inti berdasarkan jenis sinyal, serta menyimpan sinyal yang menunggu pengiriman, kesalahan, dan waker; pelepasan hanya membutuhkan satu kali pencarian.
- Basis portabel: dikompilasi dengan `#![no_std]` + `alloc`, tidak memperkenalkan jenis lock, atomik, atau berbagi lintas-inti apa pun selain `hio_trait`; hanya Unix dan Windows yang menggunakan alokasi platform dan komitmen memori virtual, sedangkan target tanpa sistem operasi akan kembali ke alokator global.
- Tabel slot objek generasi berhalaman: `PagedGenSlab<T>` menyimpan nilai `T` apa pun dengan `[MaybeUninit<T>; 64]`, bitmap okupansi 64-bit `occ`, dan bitmap hierarki `hole` (`BitDir`), sehingga menghilangkan overhead diskriminator `Option<T>`; `reclaim_idle` berbagi airan EWMA dengan `PagedSlab`, sehingga setelah beban lonjakan, halaman dipertahankan alih-alih segera dibuka-tutup berulang kali.
- Layout waktu kompilasi: struktur kunci dikunci ukuran byte dan alignment-nya oleh `assert_size!` dan `assert_align!`.

## Gerbang fitur

- `std` (default): hanya meneruskan `hio_trait/std`, perilaku build host tidak berubah.
- Setelah fitur default dinonaktifkan, crate dikompilasi dengan `#![no_std]` + `alloc` dan dapat digunakan kembali di `target_os = "none"`; komitmen memori virtual platform akan berkurang menjadi alokator global.

## Tata Letak File

- `src/lib.rs`: ekspor modul, semua tipe publik diimpor dari akar crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, dan `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 byte, kunci gen, dan konteks beban yatim.
- `src/paged.rs`: halaman 4KB, bitmap dua level, dan reclaim level halaman.
- `src/paged_gen.rs`: tabel slot generasi berhalaman `PagedGenSlab<T>` dengan 64 slot `[MaybeUninit<T>; 64]` serta `SlabKey`.
- `src/gen_slab.rs`: tabel slot padat generasi `GenSlab<T>`.
- `src/slab.rs`: tabel slot datar `Slab<T>` yang dialamatkan dengan indeks `u32`.
- `src/defer.rs`: antrean kerja tertunda per inti `DeferQueue` dan penentuan pemilik `DeferOwner`.
- `src/weak_hook.rs`: daftar hook lemah `WeakHookList` dan ambang batas kapasitas idle `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX`, dan `READY_PER_SEG`.
- `src/signal.rs`: tabel slot langganan sinyal `SignalTable` dan hasil polling `SignalPoll`.
- `src/waker.rs`: waker slot tunggal `WakerSlot`, yang menggunakan `Cell<Option<Waker>>` sepenuhnya aman sehingga node yang menunggu di tumpukan dapat mengganti dan mengambil kembali waker di luar masa pinjam.
- `src/weak_hook.rs`: `WeakHookList<T>` registrasi hook lemah, mendukung pemotongan, pengosongan, dan pemulihan kapasitas menganggur.
- `examples/slab_basic.rs`: demo lengkap yang dapat dijalankan.

## Penggunaan dan Antarmuka

```rust
//! Mendemonstrasikan komponen dasar `hio_slab`: rantai penunggu invasif dan slot in-flight terbagi halaman.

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

/// Batas atas anak yatim inline dengan muatan melebihi 24 byte, dan membuatnya menjadi `!Send` melalui `Rc`.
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

/// Penunggu yang menyematkan simpul tautan pada offset tetap.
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

// SAFETY: Selama seluruh masa hidup `Waiter`, `node` selalu mempertahankan offset byte tersebut,
// dan setiap penunggu yang telah dihubungkan ditempatkan di dalam `Box` tetap sehingga tidak akan berpindah.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Rantai invasif: penunggu tetap masuk ke antrean dari ujung belakang, penjaga mengosongkannya sesuai urutan FIFO,
  // dan saat destruktor, sentinel dilepaskan dari rantai.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: Penunggu yang dikotakkan tetap berada di posisi tetap selama seluruh proses pengosongan,
    // dan hanya dihubungkan ke rantai ini sekali saja.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: Sentinel tetap berada di posisi tetap selama penjaga masih hidup, pada awalnya tidak terhubung,
  // dan saat penjaga didestruksikan, daftar tautan tidak sedang dipinjam.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: Penunggu yang telah dikeluarkan masih dipegang oleh `waiter_li`, yang masa hidupnya lebih panjang daripada perulangan,
    // dan menjaganya tetap berada di posisi tetap.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Slot in-flight: slot independen mendemonstrasikan `arm`; tabel slot terbagi halaman mengeluarkan kunci dengan perlindungan generasi,
  // dan memulihkan halaman yang benar-benar menganggur.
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

  // future yang dibuang menyerahkan muatan yang lebih besar dari buffer inline. Slot akan membungkusnya,
  // dan baru melepaskannya saat penyelesaian kernel tiba.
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

Untuk demonstrasi lengkap, lihat [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Antarmuka

### Daftar Taut Intrusif

`LinkTarget` menentukan offset byte `NODE_OFFSET` dari `LinkNode` yang tertanam; nilai setelah masuk daftar harus mempertahankan alamat tetap, demo mencapainya dengan `Box` plus pin.

`IntrusiveList<T>` tidak memiliki elemen, hanya menulis ulang penunjuk node.

- `new` / `is_empty`: membuat daftar kosong dan cek kosong.
- `push_back` / `push_front`: memasukkan ke ekor atau kepala, pemanggil menjamin target tetap dan belum masuk daftar lain.
- `peek_front`: membaca target di kepala rantai tanpa melepaskannya dari rantai.
- `pop_front` / `pop_back`: melepas dan mengembalikan target.
- `remove`: melepas target tertentu dalam waktu konstan, mengembalikan `false` jika belum masuk daftar.
- `detach_all`: mengambil seluruh daftar dalam waktu konstan, daftar asli dikosongkan.

`DrainGuard::new` menggantung sentinel di ekor daftar, `pop_next` mengembalikan elemen sebelum sentinel satu per satu; saat guard di-destruksi, sentinel dilepas. Selama pengurasan, callback hanya boleh `push_back` atau `remove`, elemen baru jatuh setelah sentinel, tidak memperpanjang ronde saat ini.

### Slot In-Flight

`SlotState` berupa `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, dan `OrphanNotif`.

`InFlightSlot` tetap 64 byte, status dan penanda yatim ditekan ke satu byte.

- `new`: membuat slot kosong dengan gen tertentu.
- `arm`: slot dari kosong masuk `Submitted`, mencatat jenis operasi dan penanda bantu.
- `register_waker` / `complete` / `complete_notif`: mendaftarkan waker, menerapkan completion; operasi dua tahap masuk `PendingNotif` dulu, tahap kedua selesai baru membangunkan.
- `take_result`: setelah selesai, mengambil kode hasil dan flag completion.
- `abandon`: menyerahkan muatan saat tugas dibuang; muatan berukuran tidak lebih dari 24 byte dan perpadanan tidak lebih dari 8 byte disimpan secara inline, sisanya dibungkus dan baru dihancurkan saat penyelesaian tiba. Mengembalikan `(dapat segera dilepaskan, waker yang diparkir)`; waker dikembalikan ke pemanggil untuk dihancurkan di luar peminjaman.
- `abandon_keep_ctx`: saat kernel masih memegang struktur penutup konteks, hanya status yang diubah dan muatan tidak ditulis; juga mengembalikan `(dapat segera dilepaskan, waker yang diparkir)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: membaca status, penanda, dan gen.
- `ctx_raw_ptr` / `raw_ctx_ptr`: memperoleh alamat mentah konteks; `gen_raw` membaca pengganti tanpa membentuk referensi.

`SlotCtx` adalah union berukuran 32 byte, dengan offset 0 berimpit dengan alamat slot. Penulisan muatan, penghancuran, dan tampilan penutup platform semuanya diselesaikan secara internal oleh `InFlightSlot`.

- `is_inline`: menentukan apakah muatan dapat disimpan secara inline.

`SlotKey` terdiri dari `idx` dan `r#gen`, `encode` / `decode` mengonversi antara kata 64-bit dan kunci. `CompleteAction` berupa `None`, `Wake`, dan `ReleaseSlot`.

### Papan Berhalaman

`PagedSlab` mengelola 64 slot in-flight dalam halaman 4KB, `SLOT_PER_PAGE` adalah jumlah slot per halaman, `Page` adalah tipe layout halaman, di-assert waktu kompilasi sebesar 4096 byte dengan alignment 4096.

- `new` / `with_min_keep_page`: membuat tabel, dan menetapkan jumlah halaman minimum yang dipertahankan.
- `alloc` / `free` / `free_take_waker`: mengalokasikan slot yang sudah dimuat dan mengembalikan kunci, atau melepaskan berdasarkan kunci; untuk jalur pembatalan, gunakan `free_take_waker` untuk mengambil waker yang diparkir dan menghancurkannya di luar peminjaman. Setelah pelepasan, nomor generasi diputar maju, dan slot selalu kembali ke bitmap slot kosong.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: mendapatkan pointer mentah, view bersama, atau view eksklusif berdasarkan kunci; kunci kedaluwarsa mengembalikan `None`.
- `reclaim_idle`: menerima clock nanosecond monotonik, membebaskan halaman kosong berdasarkan target EWMA dan mengembalikan jumlah halaman.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: jumlah slot aktif, jumlah halaman aktif, dan titik awal nomor generasi halaman baru.

### Tabel slot objek generasi berpemformatan halaman

`PagedGenSlab<T>` menggunakan `[MaybeUninit<T>; 64]` bersama bitmap `occ`, pelindung penghancuran `Page::drop`, dan bitmap hierarkis `hole` (`BitDir`) untuk mengelola objek `T` apa pun, serta secara otomatis melepaskan seluruh halaman kosong saat pemulihan tingkat halaman.

- `new`: membuat tabel kosong.
- `insert` / `try_insert_with`: mengalokasikan slot dan menghasilkan kunci perlindungan generasi `SlabKey`; yang terakhir mendukung pengikatan sumber daya eksternal berdasarkan kunci yang telah ditentukan selama konstruksi dan melakukan rollback tanpa kebocoran jika gagal.
- `remove` / `get` / `get_mut`: memverifikasi generasi berdasarkan kunci lalu mengeluarkan atau meminjam nilai; kunci generasi lama mengembalikan `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: melepaskan halaman kosong yang melebihi kebutuhan yang telah dihaluskan berdasarkan tingkat air EWMA, memajukan `gen_floor` sesuai aturan putaran untuk mencegah ABA; yang terakhir juga memberitahukan indeks halaman yang telah dikembalikan ke pemanggil.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: menelusuri nilai aktif, menanyakan ukuran, dan jumlah halaman dasar.

### Tabel slot padat berbasis generasi

`GenSlab<T>` menyimpan nilai secara padat berdasarkan indeks, dengan indeks kosong dirangkai ke dalam slot kosong itu sendiri; pencarian hanya melakukan satu pemeriksaan batas nomor generasi dan satu perbandingan status.

- `new` / `with_gen` / `with_gen_max`: membuat tabel, dengan opsi menetapkan batas bawah generasi atau batas atas putaran untuk slot baru; jika batas bawah atau batas atas tidak berada dalam `1..=GEN_MAX`, atau jika batas bawah lebih tinggi dari batas atas, akan terjadi panic di lokasi pemanggilan; pemanggilan konstan akan menghasilkan kesalahan saat kompilasi.
- `insert` / `remove`: menyisipkan nilai yang dikembalikan dan kunci, atau mengambil nilai berdasarkan kunci; jika nomor generasi kunci tidak cocok, `remove` mengembalikan `None`.
- `get` / `get_mut` / `contains`: menguraikan nilai aktif berdasarkan kunci; kunci kedaluwarsa dan indeks di luar tabel sama-sama mengembalikan `None`.
- `iter` / `iter_mut`: menelusuri nilai aktif beserta kuncinya.
- `len` / `is_empty` / `slot_cnt`: jumlah nilai aktif, pemeriksaan kekosongan, dan jumlah slot yang telah dialokasikan.
- `reset` / `drain`: mengosongkan dan melepaskan array slot, sekaligus mencatat generasi berikutnya secara terpisah untuk setiap indeks (menggunakan indeks untuk pengambilan, bagian ekor yang belum dibangun kembali dipertahankan hingga indeks tersebut dibangun kembali); kunci yang masih valid sebelum pengaturan ulang akan menjadi tidak valid saat indeks terkait dibangun kembali untuk pertama kalinya.

Setelah nomor generasi mencapai `GEN_MAX`, ia akan berputar kembali ke 1; slot selalu dapat digunakan kembali dan tidak akan bocor karena kehabisan generasi.

### Tabel slot datar

`Slab<T>` menyimpan nilai secara padat berdasarkan indeks `u32`, dengan indeks kosong dirangkai ke dalam slot kosong itu sendiri; handle tidak membawa nomor generasi, dan keamanan penggunaan kembali dijamin oleh hitungan referensi milik pemiliknya sendiri.

- `new`: membuat tabel kosong.
- `insert` / `remove`: mengikat nilai dan mengembalikan indeks, atau mengambil nilai berdasarkan indeks; indeks yang tidak valid mengembalikan `None`.
- `get` / `get_mut`: menguraikan nilai aktif berdasarkan indeks.
- `clear`: melepaskan semua nilai dan mengembalikan slot ke tabel slot kosong.
- `len` / `is_empty` / `slot_cnt`: jumlah nilai aktif, pemeriksaan kekosongan, dan jumlah slot yang telah dialokasikan.

### Antrean kerja tertunda

`DeferOwner` menentukan pemilik item antrean: `Weak<T>` menjadi tidak valid setelah hitungan referensi kuat mencapai nol, `Rc<T>` selalu aktif, dan `()` berarti tidak membedakan pemilik; `is_alive` / `same_owner` digunakan untuk pemotongan dan pengosongan.

`DeferQueue<O, T>` menyimpan `(pemilik, item)`, dengan `Cell<bool>` yang mencerminkan status tidak kosong, sehingga pemeriksaan kekosongan tidak perlu meminjam antrean.

- `new`: membuat antrean kosong tanpa alokasi.
- `push`: menambahkan satu item untuk pemilik yang ditentukan.
- `is_empty` / `len`: memeriksa apakah antrean kosong dan jumlah item aktual.
- `retain_other`: membuang item milik pemilik yang ditentukan, sambil mempertahankan item dari siklus lain pada thread yang sama; digunakan saat penutupan siklus.
- `drain_with`: mengambil seluruh antrean, dan menjalankan callback untuk setiap item milik pemilik yang masih aktif; callback dapat memanggil `push` lagi, dan item baru akan tertahan untuk putaran berikutnya.
- `take_all`: mengambil semua item (termasuk yang pemiliknya sudah tidak valid).

### Tabel hook lemah

`WeakHookList<T: ?Sized>` mendaftarkan hook menggunakan `Weak`, mendukung `Weak<dyn Trait>`, dan tidak memperpanjang masa hidup pemilik; buffer handle kuat digunakan kembali lintas putaran, dan hanya dilepaskan saat daftar kosong dan kapasitasnya melebihi `IDLE_CAP` (8).

- `new`: membuat tabel kosong tanpa alokasi.
- `register` / `register_rc`: mendaftarkan dari `Weak<T>` atau `&Rc<T>` masing-masing.
- `is_empty` / `len`: jumlah pendaftaran, termasuk item yang sudah tidak valid.
- `take_live` / `give_back`: Menaikkan kait yang masih aktif ke penyangga sementara, lalu mengembalikannya setelah peminjaman berakhir; callback dapat dengan aman masuk kembali ke loop di antara kedua langkah ini.
- `drain_with`: Menyelesaikan peningkatan, eksekusi, dan pengembalian secara internal; callback tidak boleh melakukan re-entry selama berlangsung.
- `has_reclaim` (memerlukan `T: ReclaimHook`): Apakah masih ada kait aktif yang memegang memori yang dapat direklamasi, agar loop pengosongan dapat memutuskan apakah melanjutkan penjadwalan reklamasi.
- `has_idle_capacity` / `reclaim_idle`: Melaporkan dan melepaskan penyangga berlebih sesuai `IDLE_CAP`; `has_idle_capacity_with` dan `reclaim_idle_with` menerima ambang batas kustom.
- `clear`: Membuang semua kait dan penyangga.

### Kunci siap

`ReadyKey` terdiri dari `idx` dan `r#gen`; `encode` / `decode` mengonversi antara kata 64 bit dan kunci, dan merupakan ABI yang digunakan bersama oleh `udata` epoll, `udata` kqueue, serta kunci penyelesaian.

- `new`: Mengemas indeks slot dan kode identitas.
- `encode` / `decode`: Mengonversi antara `u64` dan kunci, dengan kode identitas ditempatkan di 32 bit atas.
- `GEN_MAX`: Batas atas kode identitas (2³¹ − 1); setelah mencapai batas tersebut, nilai melingkar kembali ke 1 untuk melanjutkan pengiriman, slot tidak dinonaktifkan.
- `READY_PER_SEG`: Setiap segmen memiliki 64 slot siap, yang dapat digunakan oleh komponen belakang untuk mengalokasikan larik slot secara mandiri.

`SignalTable` menyimpan slot langganan sinyal; `open` / `release` / `poll_next` / `clear_waker` semuanya menggunakan `ReadyKey` 8 byte secara seragam; `release` menyelesaikan verifikasi dan pelepasan dalam satu pencarian; `poll_next` terlebih dahulu mengirimkan sinyal yang ter-cache, kemudian mengirimkan kesalahan, lalu mendaftarkan pemanggil bangun dan mengembalikan `Pending`.

## Rincian evaluasi kinerja

${ ./bench/detail.md }
