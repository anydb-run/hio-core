# hio_queue

Komponen antrean tanpa kunci dan memori bersama lintas proses untuk runtime hio. Menyediakan cincin terbatas, serah terima kapasitas 1, antrean tersegmentasi tanpa batas, serta cincin dan slab berhalaman pada pemetaan memori bersama. Sisi pembangkitan menyediakan flag tiga status, penghindaran yang sadar topologi, penantian alamat dalam proses, serta pendorong futex dan wait-on-address lintas proses.

Antrean itu sendiri hanya menggunakan operasi atomik; penghentian dan pembangkitan menggunakan syscall platform, dan pada sistem yang tidak memiliki primitif penantian alamat, beralih ke tabel bucket variabel kondisi dalam proses. Antrean cincin, slot tunggal, dan tersegmentasi dalam proses semuanya terpadu ke antarmuka `RawQueue`, sehingga pemilih dan logika penantian tidak perlu membedakan jenis antrean spesifiknya.

## Evaluasi kinerja

${ ./bench.md }

## Fitur inti

- Isolasi baris cache: `CachePad` menyelaraskan diri dengan baris cache arsitektur target (128 byte untuk x86_64, aarch64, arm64ec, dan powerpc64), sehingga kursor produsen dan konsumen berada di baris yang berbeda dan menghindari pseudo-sharing.
- Cincin terbatas: array slot `SpscRing`, `MpscRing`, dan `MpmcRing` disusun berdasarkan kapasitas logis; nomor tiket melewati posisi ekor yang tidak terpakai di setiap putaran, dan produsen tidak membaca kursor konsumen pada jalur cepat. `SpscRing` dan `LazySpscRing` mendukung penekanan dan penarikan massal, sedangkan `MpscRing` mendukung penarikan massal; `LazySpscRing` tidak mengalokasikan memori slot sebelum penulisan pertama.
- Serah terima slot tunggal: `OneSpsc` menggunakan satu slot dan kata status atomik, sedangkan `OneMpsc` dan `OneMpmc` menggunakan dua slot dan nomor tiket; kapasitas logisnya tetap 1, penyimpanannya inline, dan tidak mengalokasikan memori heap.
- Antrean tersegmentasi: kapasitas `SpscSeg`, `MpscSeg`, dan `MpmcSeg` tidak memiliki batas atas; pesan disusun dalam blok, dan blok yang telah dibaca masuk ke pool cadangan, sehingga pada kondisi stabil tidak perlu berulang kali memanggil alokator.

  Setiap slot dalam blok memiliki status `WRITE`, `READ`, dan `DESTROY`, dan seluruh blok direklamasi oleh pembaca terakhir.

  Produsen menggunakan CAS untuk mengklaim nomor tiket; produsen yang berhasil mengklaim slot terakhir yang tersedia di dalam blok memasang blok berikutnya sebelum menulis nilai, sehingga konsumen tidak akan melewati blok yang telah direklamasi saat mencari blok berikutnya.

  Konsumen `MpscSeg` hanya membaca slot yang telah dipublikasikan; konsumen `MpmcSeg` mengklaim nomor tiket terlebih dahulu, lalu menunggu produsen terkait menulis nilainya.

  MPMC tanpa batas juga memiliki `MpmcShardSeg` yang memisahkan jalur berdasarkan thread produsen: setiap jalur merupakan antrean tersegmentasi independen yang menyimpan seluruh protokol reklamasi secara terpisah, sehingga produsen dan konsumen tidak lagi bersaing pada baris nomor tiket yang sama, dan konsumen hanya memindai jalur yang terpakai berdasarkan bitmap `used`.

  Jalur dipasang sesuai kebutuhan, dan setiap jalur hanya menyimpan sejumlah kecil blok cadangan; jalur yang tidak terpakai tidak mengalokasikan blok pesan.
- Flag pembangkitan: `AwakeFlag` mengelola tiga status, yaitu `IDLE`, `NOTIFIED`, dan `AWAKE`; `mark_notified` langsung kembali jika target sudah bangun, menunggu hingga klaim pembangkitan pihak lain selesai jika terdeteksi masih dalam proses, dan jika pembangkitan ditarik, melakukan klaim ulang serta memulai syscall; `reset_to_idle` bersaing untuk mendapatkan kembali pembangkitan saat kembali ke mode tidur, sehingga tidak kehilangan sinyal pembangkitan.
- Pintu tidur terpadu: `SleepGate` menggabungkan status gerbang, padding baris cache, serta `light_barrier` / `heavy_barrier` menjadi satu tempat untuk digunakan bersama oleh pemilih, inti runtime, dan loop UI. Statusnya adalah `IDLE`, `ARMED`, `PENDING`, dan `SIGNALED`: setelah mengklaim, status pertama kali berhenti di `PENDING`, baru diubah menjadi `SIGNALED` jika pembangkitan berhasil; jika gagal, kembali ke `ARMED`. Dengan demikian, pihak yang melihat klaim sedang berlangsung akan menunggunya sampai selesai, alih-alih menganggap pembangkitan yang belum terkirim sebagai notifikasi yang sudah diterima. `AwakeFlag` menarik kembali bit `NOTIFIED` saat pembangkitan gagal, sehingga upaya pengulangan tidak terhalang oleh penanda dari percobaan sebelumnya.
- Serah terima sekali jalan: `oneshot` menggunakan satu `fetch_or` untuk memublikasikan nilai dan membangkitkan penerima, sehingga penerima cukup membacanya sekali; waker asinkron disimpan secara inline dan tidak dikloning ulang saat polling berulang, serta mendukung polling asinkron, penerimaan nonblokir, pembatalan di sisi penerima, dan penutupan berbasis drop.
- Penghindaran dan penghentian: `Backoff` dan `BackoffCfg` maju berdasarkan anggaran dua tingkat, yaitu spin dan melepaskan CPU; nilai defaultnya dipilih berdasarkan arsitektur dan jumlah CPU yang tersedia, sedangkan `set_cfg` dapat menimpa konfigurasi global. Modul `park` menyediakan `wait`, `wait_timeout`, `wake_one`, dan `wake_all` dalam proses, serta `Doorbell` yang dipasangkan dengan barrier asimetris.
- Antarmuka antrean mentah: `RawQueue` menyatukan operasi penekanan, penarikan, serta pemeriksaan panjang dan kapasitas; `RawSelectQueue` menggunakan `try_select` untuk mengambil token dan `read_token` untuk memindahkan elemen, sedangkan implementasi MPMC menempati slot pada tahap select.
- Sidik jari tata letak header memori bersama dihitung dengan FNV-1a lokal; cincin dan slab bersama tidak menggunakan pustaka hash; `ihash` hanya digunakan untuk caching tabel penantian semaphore bernama di Windows.
- Penantian lintas proses: `OsSharedPark` mengimplementasikan `SharedPark` dari [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS menggunakan `os_sync_wait_on_address`, sedangkan Linux menggunakan `FUTEX_WAIT_BITSET` beserta batas waktu jam monoton. `ShmParkTable` dan `ShmParkCtx` menempatkan tabel hitungan penantian ke dalam pemetaan bersama dan menghitung offset berdasarkan alamat dasar pemetaan.
- Cincin dan slab memori bersama: `ShmSpscRing` dan `ShmMpscRing` merepresentasikan pointer internal sebagai offset byte relatif terhadap alamat dasar pemetaan, sehingga dapat dilampirkan pada alamat virtual yang berbeda di proses yang berbeda; `ShmPagedSlab` menyediakan pembacaan snapshot menggunakan halaman tetap, bitmap, dan seqlock generasi.

## Gerbang fitur

- `default`: mengaktifkan `std` dan `shm` secara bersamaan.
- `std`: sekaligus mengaktifkan `hio_trait/std`, `thiserror?/std`, `libc`, dan (hanya untuk target Windows) `ihash`. Menambahkan penantian alamat dalam proses dan doorbell (`park`, `Doorbell`, `OsSharedPark`), serah terima sekali jalan `oneshot`, konversi `ShmError` ke `std::io::Error`, serta konfigurasi penghindaran yang dideteksi berdasarkan jumlah CPU; tabel penantian semaphore bernama di Windows menggunakan `ihash`.
- `shm`: memperkenalkan `thiserror`. Menambahkan `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` serta `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: mengaktifkan `std` secara bersamaan. Menambahkan penghitung backoff thread-lokal dan penghitung baca inflight (`spin_stat::Stats`, `take` serta `record_*`), agar alat pengukuran dapat mengaitkan tunggu ke thread; penghitung pemilih berada di `hio_chan::spin_stat`. Nonaktif secara bawaan; setelah diaktifkan, setiap langkah backoff menambah beberapa instruksi.

Saat `std` dinonaktifkan (`--no-default-features`), seluruh paket dikompilasi dengan `#![no_std]` + `alloc`: ring in-process, antrean slot-tunggal, antrean bersegmen, `Backoff`, `AwakeFlag` serta `ShmParkTable`/`ShmParkCtx` tetap tersedia; fase yield dari backoff mereduksi menjadi `core::hint::spin_loop()`, barrier menggunakan `fence` hardware murni; `park`, `Doorbell`, `OsSharedPark` serta konversi `std::io::Error` dihapus. Menonaktifkan `shm` juga menghapus ring shared-memory, slab shared-memory, `ShmError` dan dependensi `thiserror`, sehingga pohon dependensi tidak lagi memuat `std`, `libc` dan `windows-sys`.

## Tata Letak File

Hanya modul yang diimplementasikan dan dirujuk via path dari luar yang mempertahankan `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); modul lainnya privat, dan item publik diekspor secara datar dari akar crate.

- `src/lib.rs`: deklarasi modul, gating fitur, dan ekspor publik.
- `src/raw.rs`: trait `RawQueue` dan `RawSelectQueue`.
- `src/pad.rs`: pembungkus alignment cache-line `CachePad`.
- `src/lap.rs`: operasi nomor tiket dan pemetaan slot untuk ring berbatas.
- `src/heap.rs`: pengelompokan pengembalian memori heap di bawah glibc, menghindari `malloc_trim` pada setiap pembebasan.
- `src/shm_util.rs`: utilitas alignment, perhitungan layout, dan validasi batas untuk area shared.
- `src/spsc_ring.rs`: ring SPSC berbatas dan varian alokasi malas.
- `src/mpsc_ring.rs`: ring MPSC berbatas.
- `src/mpmc_ring.rs`: ring MPMC berbatas.
- `src/turn_ring.rs`: ring nomor tiket bersama untuk `MpscRing` dan `MpmcRing`, tipe internal, tidak diekspor.
- `src/seg_spare.rs`: kolam blok cadangan `SparePool` dan protokol blok `SpareBlock` untuk antrean bersegmen, tipe internal.
- `src/one.rs`: antrean SPSC, MPSC, MPMC berkapasitas 1.
- `src/seg_spsc.rs`: antrean bersegmen SPSC tanpa batas.
- `src/seg_mpsc.rs`: antrean bersegmen MPSC tanpa batas, rantai nomor tiket tunggal, FIFO global lintas produsen.
- `src/seg_shard.rs`: mekanisme lane bersama untuk antrean sharded MPSC dan MPMC: cache lane thread, tabel instalasi lazy, persaingan instalasi pertama, daur ulang blok cadangan, pindai bitmap, dan penghancuran (fitur `std`).
- `src/seg_mpsc_shard.rs`: varian sharded per thread produsen untuk MPSC tanpa batas, setiap lane memiliki `MpscSeg` independen, FIFO dalam thread yang sama, tanpa urutan lintas thread (fitur `std`).
- `src/seg_mpmc.rs`: antrean bersegmen MPMC tanpa batas, rantai nomor tiket tunggal, FIFO global lintas produsen.
- `src/seg_mpmc_shard.rs`: varian sharded per thread produsen untuk MPMC tanpa batas, setiap lane memiliki `MpmcSeg` independen, konsumen memindai seluruh lane; FIFO dalam thread yang sama, tanpa urutan lintas thread (fitur `std`).
- `src/awake.rs`: flag wake-up tiga state.
- `src/sleep_gate.rs`: gerbang tidur `SleepGate`, mencakup state klaim inflight `PENDING`.
- `src/oneshot.rs`: serah terima satu kali untuk nilai tunggal `OneshotTx`, `OneshotRx` dan `oneshot` (fitur `std`).
- `src/backoff.rs`: backoff spin dan yield.
- `src/park.rs`: parkir alamat in-process, wake-up, dan doorbell (fitur `std`).
- `src/barrier.rs`: barrier memori di batas wake-up, dibagi menjadi empat kelompok.
  - Pasangan asimetris: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Saat Linux mendaftarkan `membarrier` expedited, path panas nol pagar hardware; Windows menggunakan `compiler_fence` ditambah path dingin `FlushProcessWriteBuffers`. `light_barrier_free` melaporkan apakah separuh ringan di mesin ini bebas dari pagar hardware, sehingga pemanggil dapat memilih salah satu dari dua protokol.
  - SC simetris: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Utilitas deteksi setelah RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Pagar parkir (parking): `park_fence`.
- `src/park_shared.rs`: driver `SharedPark` lintas proses (fitur `std`) dan tabel tunggu shared yang tersedia tanpa `std`.
- `src/shm_ring.rs`: ring SPSC dan MPSC shared-memory (fitur `shm`).
- `src/shm_slab.rs`: slab berpagina shared-memory (fitur `shm`).
- `src/spin_stat.rs`: penghitung backoff thread-lokal dan baca inflight (fitur `spin-stats`).
- `src/error.rs`: `ShmError` (fitur `shm`).

## Penggunaan dan Antarmuka

Antarmuka lingkaran, antrean slot tunggal, dan antrean tersegmentasi dalam proses semuanya mengimplementasikan `hio_queue::RawQueue`. Metode titik akhir untuk memasukkan dan mengeluarkan elemen bersifat `unsafe`: pemanggil harus memastikan bahwa setiap antrean hanya memiliki jumlah produsen dan konsumen yang diizinkan—SPSC satu produsen satu konsumen, MPSC banyak produsen satu konsumen, MPMC bebas. `len`, `cap`, `is_empty`, dan `is_full` adalah kursor baca-saja yang dapat dibagikan secara aman. `MultiProducer` dan `MultiConsumer` menandai antrean yang mengizinkan banyak produsen atau konsumen; saluran tingkat atas menggunakannya untuk membatasi pengklonan handle titik akhir. `LazySpscRing` hanya mengimplementasikan `RawQueue`; antarmuka lingkaran terbatas, antrean slot tunggal, dan antrean tersegmentasi lainnya juga mengimplementasikan `RawSelectQueue` agar pemilih dapat mengambil data dalam dua tahap.

### Antarmuka lingkaran terbatas

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// KEAMANAN: Contoh ini hanya memiliki satu produsen dan satu konsumen.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Versi lengkap yang dapat dijalankan tersedia di `examples/queue_basic.rs` (juga mendemonstrasikan serah-terima slot tunggal dan antrean tersegmentasi).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, dan `MpmcRing::new(cap)` membuat antrean dengan kapasitas logis `cap`.

`SpscRing` dan `LazySpscRing` menyediakan `unsafe push_batch` dan `unsafe pop_batch`, sedangkan `MpscRing` menyediakan `unsafe pop_batch` (pemanggil harus menjadi satu-satunya konsumen). `unsafe pop_batch_mapped` pada SPSC tetap memajukan kursor konsumen meskipun penutup pemetaan mengalami panic; slot yang telah diambil tidak akan dibaca lagi. Penutup pemetaan tidak boleh memanggil kembali antarmuka lingkaran yang sama. `LazySpscRing` tidak mengalokasikan array slot sebelum penulisan pertama; `is_allocated` melaporkan status tersebut.

`MpscRing` dan `MpmcRing` berbagi antarmuka lingkaran nomor tiket internal `TurnRing` untuk menentukan posisi slot berdasarkan nomor tiket. Mereka menggunakan stempel slot `Release` untuk merilis elemen dan dilengkapi penghalang asimetris (penghalang ringan untuk produsen, penghalang berat untuk konsumen yang tertahan), yang dipadukan dengan deteksi antrean kosong oleh pemilih. Sisi konsumen `MpscRing` hanya menulis ke kata cache miliknya sendiri dan tidak melakukan CAS.

### Serah-terima slot tunggal dan antrean tersegmentasi

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// KEAMANAN: Contoh ini hanya memiliki satu produsen dan satu konsumen.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, dan `OneMpmc::new()` tidak menerima kapasitas; kapasitas logisnya tetap 1, dengan status dan slot disematkan langsung dalam struktur.

`SpscSeg::new()`, `MpscSeg::new()`, dan `MpmcSeg::new()` membuat antrean tak terbatas. `push` tidak mengembalikan kegagalan, tetapi bersifat `unsafe`; pemanggil harus menjadi satu-satunya produsen. `try_pop` juga mengharuskan satu-satunya konsumen. `trim_spare` melepaskan blok dari kumpulan cadangan dan mengembalikan jumlahnya.

### Pembangkitan, Pengunduran Diri, dan Park

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pengirim: mengembalikan true jika target sudah aktif, sehingga tidak memerlukan panggilan sistem; jika pembangkitan yang sedang dalam perjalanan belum selesai, pengirim memulai panggilan sistem sendiri
let already_awake = flag.mark_notified();
// Siklus target: merilis IDLE dan mengembalikan apakah terdapat pembangkitan yang bersaing
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Versi lengkap yang dapat dijalankan tersedia di `examples/wake_backoff.rs`.

`new` pada `AwakeFlag` mengembalikan status `AWAKE`; `set_awake` membersihkan notifikasi yang tertunda, sedangkan `reset_to_idle` merilis `IDLE` sebelum target masuk mode tidur. `mark_notified` mencatat pembangkitan dan melaporkan apakah panggilan sistem diperlukan kali ini: mengembalikan true jika target sudah aktif; jika hanya bit `NOTIFIED` yang terpasang, berarti panggilan dari pengirim lain masih dalam perjalanan. Metode ini pertama-tama melakukan putaran terbatas untuk memberikan giliran menunggu penyelesaian panggilan tersebut. Jika target beralih ke `AWAKE`, pembangkitan dianggap telah terkirim; jika klaim ditarik kembali, klaim diulang dan mengembalikan false, sehingga pemanggil harus memulai panggilan sistem.

`BackoffCfg::new(spin_limit, yield_limit)` menetapkan anggaran; `Backoff::new` menggunakan konfigurasi global saat ini, `with_cfg` menggunakan konfigurasi eksplisit, `with_profile` menerima kedalaman putaran dan penundaan yang diturunkan dari `HardwareProfile`, sedangkan `for_selector_wait` digunakan untuk penundaan blok pemilih. `spin`, `snooze`, dan `yield_now` memajukan urutan; `is_done` melaporkan anggaran telah habis, sedangkan `reset` memulai ulang. `set_cfg` menimpa konfigurasi tingkat proses, sedangkan `active_cfg` mengembalikan konfigurasi yang sedang berlaku.

Modul `hio_queue::park` menyediakan `wait`, `wait_timeout`, `wake_one`, dan `wake_all` yang mengoperasikan `AtomicU32`. `Doorbell` menyediakan `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed`, dan `park_until`.

### Antarmuka antrean mentah

`RawQueue` mendefinisikan `Item` dan `IS_BOUNDED`, serta menyediakan metode berikut:

- `unsafe try_push_ptr`: memindahkan satu elemen dari pointer; jika berhasil, kepemilikan elemen diserahkan kepada antrean.
- `unsafe try_push` dan `unsafe try_push_one`: memasukkan elemen berdasarkan nilai; jika gagal, nilai asli dikembalikan. Pemanggil harus merupakan produsen yang diizinkan untuk antrean tersebut. `try_push_one` hanya melakukan satu kali pemeriksaan: jika antarmuka lingkaran penuh, operasi langsung gagal tanpa menjalankan putaran toleransi penuh untuk pengirim yang memblokir. Metode ini digunakan oleh pengiriman asinkron dan `try_send` untuk mengelola anggaran pengulangan sendiri.
- `unsafe try_pop` dan `unsafe try_pop_final`: mengeluarkan elemen; pemanggil harus merupakan konsumen yang diizinkan untuk antrean tersebut. Versi kedua digunakan untuk pemeriksaan ulang pada jalur penantian dan pemilihan.
- `len`, `cap`, `is_empty`, dan `is_full`: memeriksa panjang dan kapasitas. Untuk antrean tak terbatas, `cap` mengembalikan `None`.

`RawSelectQueue` menambahkan `Token` dan `CLAIM_ON_SELECT`, serta menyediakan:

- `unsafe try_select`: mencoba memilih elemen berikutnya yang dapat dibaca dan mengembalikan token; jika `CLAIM_ON_SELECT` bernilai true, slot juga langsung diklaim.
- `unsafe read_token`: mengeluarkan elemen berdasarkan token.
- `unsafe drop_token`: membuang token yang menempati slot tetapi belum dibaca; perlu dipanggil saat `CLAIM_ON_SELECT` bernilai true.

`MpmcRing`, `OneMpmc`, `MpmcSeg`, dan `MpmcShardSeg` memiliki `CLAIM_ON_SELECT` bernilai true, sedangkan implementasi lainnya bernilai false.

`CachePad<T>` menyelaraskan nilai sesuai baris cache, dibuat dengan `CachePad::new`, dan medan publiknya langsung membawa nilai internal.

### Penantian antarpemroses

`OsSharedPark` mengimplementasikan `wait_u32`, `wake_one`, dan `wake_all` dari `hio_trait::SharedPark`. macOS menggunakan `dlsym` untuk mencari `os_sync_wait_on_address`, Linux menggunakan `FUTEX_WAIT_BITSET` bersama batas waktu jam monoton, sedangkan Miri menggunakan tabel dalam proses; sistem lain mengembalikan `Unsupported`. Tabel dalam proses membagi bucket berdasarkan hash alamat; `wake_one` membangunkan seluruh bucket, lalu penunggu lain di dalam bucket tersebut memeriksa kembali nilai masing-masing dan berhenti lagi. Alamat yang bertabrakan tidak akan kehilangan panggilan bangun.

`ShmParkTable<BUCKET>` adalah tabel hitungan penantian yang berada di bagian awal area bersama, berisi `magic`, `region_hash`, dan `wait_cnt_li`, serta diinisialisasi dengan `init_in_place(region_hash)`. Pada setiap bucket, epoch yang sedang bergilir disimpan di 16 bit atas, sedangkan jumlah penantian pada epoch saat ini disimpan di 16 bit bawah. Penantian antarpemroses di Windows menggunakan 16 semaphore bernama yang digilir berdasarkan `epoch & 15`; alamat berbeda dalam bucket yang sama tidak akan saling merebut panggilan bangun.

`ShmParkCtx::new(table, base_addr)` mengikat tabel penantian dengan alamat dasar pemetaan proses saat ini; `rel_offset` mengubah alamat atomik menjadi offset di dalam pemetaan. Di Windows, konteks ini memegang handle semaphore bernama yang dibuka untuk penantian antarpemroses, lalu semua handle tersebut ditutup secara serentak melalui `CloseHandle` saat konteks dihancurkan, sehingga tidak ada lagi cache permanen tingkat proses.

### Struktur cincin memori bersama dan paging

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Versi lengkap yang dapat dijalankan tersedia di `examples/shm_ring.rs`.

Alamat dasar area bersama `ShmSpscRing` dan `ShmMpscRing` harus diselaraskan minimal 128 byte; `ShmRingHdr`, `ShmProducerLine`, dan `ShmConsumerLine` masing-masing berada pada offset 0, 128, dan 256. Tipe elemen kedua cincin harus mengimplementasikan `Copy`; `ShmPagedSlab` mengharuskan `ShmPlain`, yaitu tipe `Copy` tanpa padding, tanpa pointer, dan valid untuk semua pola bit. Skalar dan array sudah mendukungnya. `usize` dan `isize` digunakan dengan lebar kata yang sama di kedua sisi; saat berbagi lintas arsitektur, tipe dengan lebar tetap harus digunakan.

Struktur kustom dengan `#[repr(C)]` dapat diimplementasikan sendiri selama medannya tidak memiliki padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Medan disusun rapat tanpa padding, dan semua pola bit integer valid.
unsafe impl ShmPlain for Row {}
```

Pembuatan dan penyertaan:

- `required_byte_len(cap)` mengembalikan jumlah byte yang tepat.
- `init_in_slice` melakukan inisialisasi di dalam slice yang dapat ditulis.
- `unsafe init_raw` melakukan inisialisasi pada pointer pemetaan mentah.
- `unsafe attach_raw` dan `unsafe attach_shm` melakukan penyertaan pada pemetaan yang sudah diinisialisasi; `attach_shm` menerima `hio_trait::ShmRegion`.

`ShmSpscRing` menyediakan `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, dan `cap`. `ShmMpscRing` menyediakan `try_push`, `try_pop`, `len`, `is_empty`, dan `cap`.

Cincin SPSC memisahkan status produsen dan konsumen, sehingga cocok untuk menggunakan satu cincin per PID proses kerja. Cincin MPSC mengasumsikan produsen saling percaya: jika produsen crash setelah mengambil `tail` tetapi sebelum mempublikasikan `slot.turn`, konsumen akan tertahan pada slot yang belum selesai tersebut.

`ShmPagedSlab<T: ShmPlain>` mengalokasikan slot di dalam area yang telah dipetakan sebelumnya, serta menyediakan `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot`, dan `for_each_live`.

Jika closure pada `update` memicu panic, slot akan dikembalikan ke status `TAG_LIVE` sebelum pembaruan. Muatannya tidak ditulis ulang dan handle lama tetap valid. Slot yang sudah dialokasikan akan memperbaiki bit bitmap yang keliru dihapus oleh `free` yang terlambat.

Jika pihak penulisan crash di tengah `alloc` atau `update`, slot tersebut akan tertahan secara permanen dalam status penulisan: `free`, `update`, dan `try_read_snapshot` semuanya akan gagal padanya, dan slot tersebut tidak akan dialokasikan lagi. Batas crash di sisi cincin dijelaskan dalam dokumentasi modul `src/shm_ring.rs`, sedangkan yang ini menjelaskan sisi slab.

Status slot ditandai dengan `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, dan `TAG_RETIRED`. Setelah generasi mencapai `SHM_GEN_MAX`, slot akan dipensiunkan secara permanen. `ShmHandle` mengemas nomor halaman, nomor slot, dan generasi, serta menyediakan `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64`, dan `from_u64`.

`ShmError` berisi `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap`, dan `SlabFull`. `ShmSlabHdr` adalah struktur header slab yang diekspor; struktur slot tidak diekspor ke luar.

## Rincian evaluasi kinerja

${ ./bench/detail.md }
