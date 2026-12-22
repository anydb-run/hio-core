# hio_queue

Komponen barisan tanpa kunci dan memori bersama rentas proses untuk mod hio. Ia menyediakan gelung berhad, penghantaran kapasiti 1, barisan bersegmen tanpa had, serta gelung dan slabe berhalaman pada petikan memori bersama. Sisi pengaktifan menyediakan bendera tiga keadaan, pengunduran sedar topologi, penungguan alamat dalam proses, serta pemacu futex rentas proses dan wait-on-address.

Barisan itu sendiri hanya menggunakan operasi atom; parkir dan pengaktifan melalui panggilan sistem platform, dan pada sistem yang tidak mempunyai primitif penungguan alamat, kembali kepada jadual tong pemboleh ubah syarat dalam proses. Gelung, slot tunggal, dan barisan bersegmen dalam proses diseragamkan ke antaramuka `RawQueue`, di mana logik pengilang dan penungguan tidak perlu membezakan jenis barisan khusus.

## Penilaian Prestasi

${ ./bench.md }

## Ciri-ciri Teras

- Pemisahan baris simpanan: `CachePad` selaraskan mengikut baris simpanan seni bina sasaran (x86_64, aarch64, arm64ec, powerpc64 ialah 128 bait), kursor pengeluar dan pengguna terletak di baris berbeza, elak perkongsian palsu.
- Gelung berhad: susunan slot `SpscRing`, `MpscRing`, `MpmcRing` disusun mengikut kapasiti logik, nombor tiket melangkau kedudukan ekor tidak digunakan setiap pusingan, pengeluar tidak membaca kursor pengguna pada laluan pantas. `SpscRing` dan `LazySpscRing` menyokong dorong dan tolak beramai-ramai, `MpscRing` menyokong tolak beramai-ramai; `LazySpscRing` tidak memperuntukkan memori slot sebelum penulisan pertama.
- Penghantaran slot tunggal: `OneSpsc` menggunakan slot tunggal dan perkataan keadaan atom, `OneMpsc`, `OneMpmc` menggunakan dwi-slot dan nombor tiket; kapasiti logik ditetapkan sebagai 1, storan inline, tidak memperuntukkan memori tumpukan.
- Barisan bersegmen: kapasiti `SpscSeg`, `MpscSeg`, `MpmcSeg` tanpa had, mesej disusun mengikut blok, blok yang selesai dibaca memasuki kolam sedia, dan dalam keadaan stabil tidak memanggil peruntukan berulang kali.

  Setiap slot dalam blok membawa keadaan `WRITE`, `READ`, `DESTROY`, dan pembaca terakhir memulangkan seluruh blok.

  Pengeluar menggunakan CAS untuk menuntut nombor tiket; pengeluar yang menuntut slot terakhir yang masih boleh digunakan dalam blok memasang blok susulan sebelum menulis nilai, jadi pengguna tidak melangkau blok yang telah dipulangkan apabila mencari blok susulan.

  Pengguna `MpscSeg` hanya membaca slot yang diterbitkan; pengguna `MpmcSeg` menuntut nombor tiket terlebih dahulu, kemudian menunggu pengeluar sepadan menulis nilai.

  Barisan MPMC tanpa had turut mempunyai `MpmcShardSeg` yang dibahagikan mengikut laluan benang pengeluar: setiap laluan ialah barisan bersegmen yang bebas, masing-masing mengekalkan protokol pemulangan penuh, pengeluar dan pengguna tidak lagi bertentang untuk baris nombor tiket yang sama, dan pengguna mengimbas hanya laluan yang digunakan mengikut peta bit `used`.

  Laluan dipasang mengikut keperluan, setiap laluan hanya menyimpan sedikit blok sedia; laluan yang tidak digunakan tidak memperuntukkan blok mesej.
- Bendera pengaktifan: `AwakeFlag` mengekalkan tiga keadaan `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` terus kembali apabila sasaran telah terjaga, apabila mendapati pengaktifan pihak lain masih dalam perjalanan ia menunggu tuntutan selesai dahulu, dan apabila ditarik balik ia menuntut semula serta melancarkan panggilan sistem, `reset_to_idle` memulangkan pengaktifan yang bersaing dengan tidur, mengelakkan pengaktifan hilang.
- Gerbang tidur seragam: `SleepGate` mengumpulkan keadaan kawalan gerbang, pengisian baris simpanan, dan pasangan `light_barrier` / `heavy_barrier` di satu tempat, dikongsi oleh pengilang, teras mod, dan kitaran UI. Keadaan ialah `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: selepas menuntut, ia berhenti di `PENDING` dahulu, hanya menetapkan `SIGNALED` apabila pengaktifan berjaya, gagal kembali ke `ARMED`, jadi pihak yang melihat tuntutan dalam perjalanan akan menunggunya selesai, bukannya menganggap pengaktifan yang belum sampai sebagai telah diberitahu. `AwakeFlag` menarik balik bit `NOTIFIED` apabila pengaktifan gagal, supaya percubaan semula tidak terhalang oleh penandaan sebelumnya.
- Penghantaran sekali: `oneshot` menggunakan satu `fetch_or` untuk menerbitkan nilai dan pengaktifan, penerima hanya perlu membaca sekali untuk mengambil; pengaktif seramik disimpan inline, pengimbasan berulang tidak mengklon berulang, menyokong pengimbasan seramik, penerimaan bukan blok, pembatalan penerima, dan penutupan berdasarkan drop.
- Pengunduran dan parkir: `Backoff` dan `BackoffCfg` maju mengikut dua tahap bajet iaitu putaran dan pelepasan, nilai lalai dipilih mengikut seni bina dan bilangan CPU tersedia, `set_cfg` boleh membaiki konfigurasi global. Modul `park` menyediakan `wait`, `wait_timeout`, `wake_one`, `wake_all` dalam proses, serta `Doorbell` dengan pagar tidak simetri berpasangan.
- Antaramuka barisan mentah: `RawQueue` menyatukan dorong, tolak, pertanyaan panjang dan kapasiti; `RawSelectQueue` menggunakan `try_select` untuk mengambil token, `read_token` untuk memindahkan unsur, pelaksanaan MPMC menduduki slot pada fasa select.
- Cetakan jari susun atur kepala memori bersama dikira oleh FNV-1a tempatan, gelung bersama dan slabe tidak menggunakan perpustakaan hash; `ihash` hanya digunakan untuk cache jadual penungguan semafon bernama Windows.
- Penungguan rentas proses: `OsSharedPark` melaksanakan `SharedPark` dari [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs), macOS menggunakan `os_sync_wait_on_address`, Linux menggunakan `FUTEX_WAIT_BITSET` dan had masa jam monotonik. `ShmParkTable` dan `ShmParkCtx` meletakkan jadual kiraan penungguan ke dalam petikan bersama, dan menukar offset mengikut alamat asas petikan.
- Gelung dan slabe memori bersama: `ShmSpscRing`, `ShmMpscRing` menyatakan penunjuk dalaman sebagai offset bait relatif kepada alamat asas petikan, boleh dilampirkan ke alamat maya yang berbeza dalam proses berbeza; `ShmPagedSlab` menyediakan bacaan snapshot menggunakan halaman tetap, peta bit, dan seqlock generasi.

## Kawalan Ciri

- `default`: mengaktifkan `std` dan `shm` serentak.
- `std`: mengaktifkan `hio_trait/std`, `thiserror?/std`, `libc`, dan `ihash` (hanya untuk sasaran Windows) secara bersama. Menambah penungguan alamat dalam proses dan loceng (`park`, `Doorbell`, `OsSharedPark`), penghantaran sekali `oneshot`, penukaran `ShmError` kepada `std::io::Error`, serta pengesanan konfigurasi pengunduran mengikut bilangan CPU; jadual penungguan semafon bernama Windows menggunakan `ihash`.
- `shm`: Mengimport `thiserror`. Menambah `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` serta `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Mengaktifkan `std` secara berhubung. Menambah penghitung undur lokal berutas dan pembaca inflight (`spin_stat::Stats`, `take` serta `record_*`), supaya alat pengukuran dapat mengaitkan penungguan kepada utas; penghitung pemilih berada di `hio_chan::spin_stat`. Lalai tidak aktif; apabila diaktifkan, setiap langkah undur menambah beberapa arahan.

Apabila `std` dimatikan (`--no-default-features`), keseluruhan pakeai dikompilasi dengan `#![no_std]` + `alloc`: gelang dalam proses, barisan satu-slot, barisan bersegmen, `Backoff`, `AwakeFlag` serta `ShmParkTable`/`ShmParkCtx` masih tersedia; fasa yeld undur terdedah kepada `core::hint::spin_loop()`, benteng menggunakan `fence` perkakasan tulen; `park`, `Doorbell`, `OsSharedPark` dan penukaran `std::io::Error` dibuang. Apabila `shm` juga dimatikan, gelang memori kongsi, slab memori kongsi, `ShmError` serta kebergantungan `thiserror` turut dibuang; pada masa itu, pokok kebergantungan tidak mengandungi `std`, `libc` dan `windows-sys`.

## Susunan fail

Hanya pelaksanaan yang dirujuk mengikut laluan dari luar mengekalkan `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); modul lain adalah persendirian, item awam dieksport secara rata dari akar crate.

- `src/lib.rs`: Pengisytiharan modul, kawalan ciri serta eksport awam.
- `src/raw.rs`: Trait `RawQueue` dan `RawSelectQueue`.
- `src/pad.rs`: Pembungkusan penjajaran baris kesi `CachePad`.
- `src/lap.rs`: Operasi nombor tiket dan pemetaan slot untuk gelang terhad.
- `src/heap.rs`: Pengelompokan semula kitaran timbunan di bawah glibc, elakkan setiap pelepasan mencetuskan `malloc_trim`.
- `src/shm_util.rs`: Bantuan penjajaran, pengiraan susun atur dan pengesahan sempadan untuk kawasan kongsi.
- `src/spsc_ring.rs`: Gelang SPSC terhad dan variasi pengagihan malas.
- `src/mpsc_ring.rs`: Gelang MPSC terhad.
- `src/mpmc_ring.rs`: Gelang MPMC terhad.
- `src/turn_ring.rs`: Gelang nombor tiket yang dikongsi oleh `MpscRing` dan `MpmcRing`, jenis dalaman, tidak dieksport ke luar.
- `src/seg_spare.rs`: Kolam blok simpanan `SparePool` dan protokol blok `SpareBlock` untuk barisan bersegmen, jenis dalaman.
- `src/one.rs`: Barisan SPSC, MPSC, MPMC dengan kapasiti 1.
- `src/seg_spsc.rs`: Barisan bersegmen SPSC tidak terhad.
- `src/seg_mpsc.rs`: Barisan bersegmen MPSC tidak terhad, rantai nombor tiket tunggal, FIFO global merentas pengeluar.
- `src/seg_shard.rs`: Mekanisme lorong yang dikongsi oleh barisan berlorong MPSC dan MPMC: kesi lorong berutas, jadual pemasangan malas, persaingan pemasangan pertama, pemuliharaan blok simpanan, pengimbasan peta bit dan pemusnahan (ciri `std`).
- `src/seg_mpsc_shard.rs`: Variasi berlorong mengikut utas pengeluar untuk MPSC tidak terhad, setiap lorong mempunyai `MpscSeg` bebas, FIFO dalam utas yang sama, tidak berurutan merentas utas (ciri `std`).
- `src/seg_mpmc.rs`: Barisan bersegmen MPMC tidak terhad, rantai nombor tiket tunggal, FIFO global merentas pengeluar.
- `src/seg_mpmc_shard.rs`: Variasi berlorong mengikut utas pengeluar untuk MPMC tidak terhad, setiap lorong mempunyai `MpmcSeg` bebas, pengguna mengimbas semua lorong; FIFO dalam utas yang sama, tidak berurutan merentas utas (ciri `std`).
- `src/awake.rs`: Penanda sauh tiga keadaan.
- `src/sleep_gate.rs`: Pintu tidur `SleepGate`, mengandungi keadaan pengakuan dalam-laluan `PENDING`.
- `src/oneshot.rs`: Serahan nilai tunggal sekali-guna `OneshotTx`, `OneshotRx` dan `oneshot` (ciri `std`).
- `src/backoff.rs`: Undur pusingan dan yeld.
- `src/park.rs`: Penungguan alamat dalam proses, sauh dan bel pintu (ciri `std`).
- `src/barrier.rs`: Benteng memori sempadan sauh, dibahagikan kepada empat kumpulan.
  - Penjodohan tidak simetri: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Apabila Linux mendaftarkan `membarrier` expedited, laluan panas mempunyai sotoh perkakasan sifar, Windows menggunakan `compiler_fence` tambah laluan sejuk `FlushProcessWriteBuffers`; `light_barrier_free` melaporkan sama ada separuh ringan tempatan terbebas daripada sotoh perkakasan, supaya pihak panggilan boleh memilih antara dua protokol.
  - SC simetri: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Bantuan pengesanan selepas RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Sotoh tempat letak: `park_fence`.
- `src/park_shared.rs`: Pemacu `SharedPark` merentas proses (ciri `std`) dan jadual penungguan kongsi yang tersedia tanpa `std`.
- `src/shm_ring.rs`: Gelang SPSC dan MPSC memori kongsi (ciri `shm`).
- `src/shm_slab.rs`: Slab berhalaman memori kongsi (ciri `shm`).
- `src/spin_stat.rs`: Penghitung undur lokal berutas dan pembaca inflight (ciri `spin-stats`).
- `src/error.rs`: `ShmError` (ciri `shm`).

## Penggunaan dan antaramuka

Semua gelung dalam proses, slot tunggal dan antrian bersegmen melaksanakan `hio_queue::RawQueue`. Kaedah hujung push dan pop adalah `unsafe`: pihak pemanggil mesti memastikan setiap antrian hanya mempunyai bilangan pengeluar dan pengguna yang dibenarkan — SPSC satu pengeluar satu pengguna, MPSC pelbagai pengeluar satu pengguna, MPMC sewenang-wenangnya. `len`, `cap`, `is_empty` dan `is_full` ialah penunjuk baca-hanya, boleh dikongsi dengan selamat. `MultiProducer` dan `MultiConsumer` menanda antrian yang membenarkan pelbagai pengeluar atau pengguna; saluran peringkat tinggi menggunakan ini untuk mengehadkan salinan pemegang hujung. `LazySpscRing` hanya melaksanakan `RawQueue`; gelung berhad lain, antrian slot tunggal dan antrian bersegmen melaksanakan `RawSelectQueue` pada masa yang sama, untuk pengambilan dua fasa oleh pemilih.

### Gelung Terhad

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Contoh ini adalah pengeluar dan pengguna tunggal.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Versi lengkap yang boleh dilaksanakan terdapat dalam `examples/queue_basic.rs` (turut mendemonstrasikan serahan slot tunggal dan antrian bersegmen).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` mewujudkan antrian dengan keupayaan logik `cap`.

`SpscRing` dan `LazySpscRing` menyediakan `unsafe push_batch` dan `unsafe pop_batch`; `MpscRing` menyediakan `unsafe pop_batch` (pihak pemanggil mesti pengguna tunggal). `unsafe pop_batch_mapped` SPSC masih menggerakkan penunjuk pengguna walaupun closure pemetaan panic; slot yang telah dikeluarkan tidak akan dibaca semula; closure pemetaan tidak boleh memanggil semula gelung yang sama. `LazySpscRing` tidak melaraskan barisan slot sebelum penulisan pertama; `is_allocated` melaporkan status tersebut.

`MpscRing` dan `MpmcRing` berkongsi gelung tiket dalaman `TurnRing`, mengikut nombor tiket untuk melaraskan slot, menggunakan cap slot `Release` untuk menerbitkan elemen dengan penghalang tidak simetri (penghalang ringan untuk pengeluar, penghalang berat untuk pihak yang menunggu), berpasangan dengan pemeriksaan antrian kosong pemilih; hujung pengguna `MpscRing` hanya menulis perkataan kesh sendiri, tiada CAS.

### Serahan Slot Tunggal dan Antrian Bersegmen

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Contoh ini adalah pengeluar dan pengguna tunggal.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` tidak menerima keupayaan; keupayaan logik tetap 1, keadaan dan slot dijejalkan dalam struktur.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` mewujudkan antrian tanpa had. `push` tidak mengembalikan kegagalan, tetapi adalah `unsafe`; pihak pemanggil mesti pengeluar tunggal; `try_pop` turut menuntut pengguna tunggal. `trim_spare` membebaskan blok dalam kolam simpanan dan mengembalikan bilangan.

### Pengaktifan, Penarikan Diri, dan Parkir

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pengirim: kembalikan true apabila sasaran sudah sihat, tiada panggilan sistem diperlukan; jika pengaktifan dalam perjalanan belum selesai, laksanakan panggilan sistem sendiri
let already_awake = flag.mark_notified();
// Gelung sasaran: terbitkan IDLE, kembalikan sama ada terdapat pengaktifan yang bersaing dengannya
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Versi lengkap yang boleh dilaksanakan terdapat dalam `examples/wake_backoff.rs`.

`new` bagi `AwakeFlag` mengembalikan keadaan `AWAKE`; `set_awake` menghapuskan pemberitahuan yang tertunda, `reset_to_idle` menerbitkan `IDLE` sebelum tidur. `mark_notified` merekodkan pengaktifan dan melaporkan sama ada panggilan sistem diperlukan kali ini: kembalikan true apabila sasaran sihat; apabila hanya bit `NOTIFIED` yang ditetapkan, ia bermaksud panggilan pengirim lain masih dalam perjalanan — laksanakan spin berhad yield menunggu ia terselesa; jika sasaran bertukar kepada `AWAKE`, anggap telah dihantar; jika tuntutan ditarik balik, buat tuntutan semula dan kembalikan false, pihak pemanggil melaksanakan panggilan sistem.

`BackoffCfg::new(spin_limit, yield_limit)` menetapkan belanjawan; `Backoff::new` menggunakan konfigurasi global semasa, `with_cfg` menggunakan konfigurasi eksplisit, `with_profile` menerima kedalaman spin dan yield yang diterbitkan daripada `HardwareProfile`, `for_selector_wait` digunakan untuk tunggu berblokir pemilih. `spin`, `snooze`, `yield_now` menggerakkan jujukan; `is_done` melaporkan belanjawan habis; `reset` memulakan semula. `set_cfg` menyampan konfigurasi peringkat proses; `active_cfg` mengembalikan konfigurasi yang berkuat kuasa.

`wait`, `wait_timeout`, `wake_one`, `wake_all` dalam modul `hio_queue::park` beroperasi pada `AtomicU32`. `Doorbell` menyediakan `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` dan `park_until`.

### Antara Muka Antrian Mentah

`RawQueue` menentukan `Item` dan `IS_BOUNDED`, dan menyediakan kaedah berikut:

- `unsafe try_push_ptr`: memindahkan satu elemen dari penunjuk; apabila berjaya, pemilikan beralih kepada antrian.
- `unsafe try_push`, `unsafe try_push_one`: push mengikut nilai; apabila gagal, kembalikan nilai asal; pihak pemanggil mesti pengeluar yang dibenarkan oleh antrian tersebut. `try_push_one` hanya menguji sekali: gelung penuh gagal serta-merta, tidak menjalankan spin kelonggaran gelung penuh yang memblokir pengirim, untuk penghantaran sinematik dan `try_send` mengurus belanjawan percubaan semula sendiri.
- `unsafe try_pop`, `unsafe try_pop_final`: pop elemen; pihak pemanggil mesti pengguna yang dibenarkan oleh antrian tersebut; yang terakhir untuk semakan semula laluan tunggu dan pilih.
- `len`, `cap`, `is_empty`, `is_full`: menguji panjang dan keupayaan; `cap` bagi antrian tanpa had mengembalikan `None`.

`RawSelectQueue` menambah `Token` dan `CLAIM_ON_SELECT`, dan menyediakan:

- `unsafe try_select`: cuba pilih elemen boleh baca seterusnya dan kembalikan token; apabila `CLAIM_ON_SELECT` ialah true, turut mengambil slot.
- `unsafe read_token`: mengeluarkan elemen mengikut token.
- `unsafe drop_token`: membuang token slot yang belum dibaca; perlu dipanggil apabila `CLAIM_ON_SELECT` ialah true.

`CLAIM_ON_SELECT` untuk `MpmcRing`, `OneMpmc`, `MpmcSeg` dan `MpmcShardSeg` ialah true, manakala pelaksanaan lain ialah false.

`CachePad<T>` menjodolkan nilai mengikut selari baris kekemasan, dibina melalui `CachePad::new`, medan awam membawa nilai secara langsung.

### Tunggu rentas proses

`OsSharedPark` melaksanakan `wait_u32`, `wake_one` dan `wake_all` daripada `hio_trait::SharedPark`. macOS menerangkan `os_sync_wait_on_address` melalui `dlsym`, Linux menggunakan `FUTEX_WAIT_BITSET` dengan masa tamat pada jam monoton, Miri menggunakan jadual dalam proses; sistem lain mengembalikan `Unsupported`. Jadual dalam proses dibagikan mengikut hash alamat, `wake_one` membangunkan seluruh tong, pihak tunggu lain dalam tong semak semula nilai masing-masing sebelum berhenti semula, alamat yang bercanggah tidak akan kehilangan pembangkitan.

`ShmParkTable<BUCKET>` ialah jadual kiraan tunggu di bahagian kepala kawasan perkongsian, mengandungi `magic`, `region_hash` dan `wait_cnt_li`, `init_in_place(region_hash)` melengkapkan inisialisasi. Setiap perkataan tong meletakkan epoch gilir pada 16 bit atas dan kiraan tunggu epoch semasa pada 16 bit bawah. Tunggu rentas proses Windows menggunakan 16 semafon bernama yang digiliran mengikut `epoch & 15`, alamat berbeza dalam tong yang sama tidak akan mencuri pembangkitan antara satu sama lain.

`ShmParkCtx::new(table, base_addr)` mengikat jadual tunggu dengan alamat asas petindihan proses semasa, `rel_offset` menukar alamat atomi kepada anjakan dalam petindihan. Pada Windows, konteks ini memegang pemegang semafon bernama yang dibuka untuk tunggu rentas proses, dan `CloseHandle` secara seragam apabila konteks dihapus, tiada lagi kemas kini berperingkat proses yang kekal.

### Gelang memori perkongsian dan struktur pempagesan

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

Lihat versi yang boleh dilaksanakan sepenuhnya di `examples/shm_ring.rs`.

Alamat asas kawasan perkongsian untuk `ShmSpscRing` dan `ShmMpscRing` sekurang-kurangnya selari mengikut 128 bait, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` terletak masing-masing pada anjakan 0, 128, 256. Jenis elemen kedua-dua gelang memerlukan `Copy`; `ShmPagedSlab` memerlukan `ShmPlain`, iaitu jenis `Copy` tanpa padding, tanpa penunjuk dan semua corak bit adalah sah, skalar dan array telah dilaksanakan. `usize` dan `isize` digunakan mengikut lebar perkataan yang sama di kedua-dua belah pihak, apabila dikongsi rentas seni bina, perlu tukar kepada jenis lebar tetap.

Struktur custom `#[repr(C)]` boleh dilaksanakan sendiri jika medan tiada padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Medan tersusun ketat tanpa padding, semua corak bit integer adalah sah.
unsafe impl ShmPlain for Row {}
```

Pembinaan dan pengikatan:

- `required_byte_len(cap)` mengembalikan nombor bait yang tepat.
- `init_in_slice` menginisialisasi dalam kepingan boleh ditulis.
- `unsafe init_raw` menginisialisasi pada penunjuk petindihan mentah.
- `unsafe attach_raw` dan `unsafe attach_shm` melampirkan pada petindihan yang telah diinisialisasi; `attach_shm` menerima `hio_trait::ShmRegion`.

`ShmSpscRing` menyediakan `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` menyediakan `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Gelang SPSC mengasingkan status pengeluar dan pengguna, sesuai untuk setiap PID proses kerja menggunakan satu gelang. Gelang MPSC mengandaikan pengeluar saling mempercayai: apabila pengeluar runtuhan setelah mengiktiraf `tail` tetapi sebelum menerbitkan `slot.turn`, pengguna akan berhenti di slot yang belum lengkap tersebut.

`ShmPagedSlab<T: ShmPlain>` mengagihkan slot dalam kawasan petindihan pratetap, menyediakan `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` dan `for_each_live`.

Apabila closure `update` panic, slot dipulihkan kepada status `TAG_LIVE` sebelum kemas kini, muatan tidak diubah, pemegang lama masih sah. Slot yang telah diagihkan akan membaiki bit carta bit yang dibersihkan secara silap oleh `free` yang lewat.

Runtuhan pihak penulisan di tengah `alloc` atau `update` akan menyebabkan slot tersebut kekal dalam keadaan penulisan selama-lamanya: `free`, `update` dan `try_read_snapshot` semua akan gagal terhadapnya, dan slot tersebut juga tidak akan diagihkan semula. Sempadan runtuhan di sisi gelang didokumentasikan dalam dokumentasi modul `src/shm_ring.rs`, sisi slab ialah item ini.

Status slot ditanda oleh `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, dan bersara selama-lamanya setelah generasi mencapai `SHM_GEN_MAX`. `ShmHandle` mengemas nombor halaman, nombor slot dan generasi, menyediakan `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` dan `from_u64`.

`ShmError` mengandungi `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` dan `SlabFull`. `ShmSlabHdr` ialah struktur kepala slab yang dieksport; struktur slot tidak dieksport ke luar.

## Butiran penilaian prestasi

${ ./bench/detail.md }
