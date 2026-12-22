# hio_mock

Backend chaos deterministik hio, menyediakan injeksi kegagalan yang dapat direproduksi, sistem file dan jaringan murni memori, serta clock yang digerakkan secara manual untuk event loop single-core. Ia menempatkan submit, complete, cancel, dan reclaim operasi berbasis completion dalam satu loop pengujian yang sama, sehingga jalur zero-copy, peminjaman buffer, dan pengembalian halaman dapat divalidasi berulang kali tanpa kernel nyata.

## Evaluasi Kinerja

${ ./bench.md }

## Fitur Inti

- Injeksi kegagalan single-core: seluruh operasi mengantre di driver thread yang sama; berdasarkan seed, diinjeksi completion tidak urut, transfer pendek, kehabisan buffer terkelola, dan completion terlambat.
- Tabel slot berhalaman: `PagedSlab` menampung 64 slot in-flight dalam halaman 4KB; halaman yang seluruhnya kosong dilepas berdasarkan watermark rata-rata bergerak eksponensial saat reclaim periodik maupun manual; reclaim menaikkan `gen_floor`, sehingga completion terlambat tidak akan mengenai slot yang telah digunakan ulang.
- Zero-copy dua tahap: `tcp_send_zc` pertama kali menerima completion dengan `MORE`, buffer masih dipegang kernel, kemudian `NOTIF` yang membangunkan tugas dan mengembalikan blok yang sama; saat tugas dibuang, token `hio_slab::RawGuard` menyimpan kepemilikan di slot, baru dilepaskan saat notifikasi tiba.
- Keselarasan kemampuan: `cap()` hanya mendeklarasikan kemampuan implementasi nyata; jaringan memori tidak memiliki deskriptor TLS kernel, sehingga `ktls` bernilai false.
- Backend memori murni: `MockFs` menyimpan pohon direktori dan isi file, `MockNet` menghubungkan titik akhir aliran dengan cincin byte, datagram mendukung pengiriman-penerimaan massal, pelepasan bertahap, pengiriman-penerimaan saat terhubung (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL, serta bit notifikasi kemacetan eksplisit.
- Injeksi sinyal status memori: `SignalState` menggunakan daftar bebas slot untuk memelihara pendengaran `MockSignal`, `inject_signal` dan `inject_signal_err` melakukan pengantaran latch dan kegagalan berdasarkan bitmap sinyal, tidak ada peristiwa yang hilang di antara `await` beruntun, tanpa pemanggilan sistem dan instruksi atomik.
- Jam manual: `MockClock` tidak membaca waktu sistem operasi, maju per langkah oleh loop pengujian; setiap langkah maju tepat satu milidetik.
- Dapat direproduksi dengan seed: seed `ChaosCfg` yang sama menghasilkan urutan kegagalan yang sama, penghitung dan perubahan slot/halaman dapat dibandingkan langkah demi langkah.

## Tata Letak File

| File                     | Konten                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Ekspor modul, seluruh antarmuka publik diimpor dari akar paket.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` dan stream acak.                              |
| `src/clock.rs`           | `MockClock` dan konstanta nanosecond per milidetik.                                             |
| `src/wake.rs`            | `MockWake`, pendaftaran wake thread-local, dan pengidentifikasi driver.                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` dan daftar bebas slot sinyal.                                |
| `src/topo.rs`            | `MockTopo` dan tata letak 12 prosesor tetap.                                                    |
| `src/fs/`                | Pohon direktori memori murni `MockFs` dan handle `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementasi memori untuk `FsExtDriver` dan `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock`, dan `MockUnboundSock`                   |
| `src/net_ext.rs`         | Penyesuaian, pengintipan, dan pengacakan datagram untuk `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulasi `ProcSpawnDriver`, `ShmDriver`, dan `TtyDriver`, serta `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulasi `MountWatchDriver`, `WatchDriver`, dan `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat`, serta penghitung injeksi kegagalan ekstensi.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, antrean operasi dan berbagai tugas asinkron.                        |
| `examples/mock_chaos.rs` | Demo lengkap: topologi, zero-copy, pembatalan, file, buffer pinjaman, reclaim halaman, dan jam. |

## Penggunaan dan Antarmuka

```rust
//! Menggerakkan backend chaos deterministik di thread tunggal: mendeteksi topologi simulasi, menggunakan pengiriman zero-copy dua tahap,
//! membatalkan future saat kernel masih memegang buffer, mengalirkan file simulasi ke socket simulasi,
//! meminjam buffer penerima terkelola dan menyusutkan slot halaman 4KB.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Seed untuk stream kegagalan yang dapat direproduksi.
const SEED: u64 = 0x5eed_cafe;
/// Beban untuk demonstrasi zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Beban untuk menulis ke file simulasi.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Beban untuk dikirim ke penerima terkelola.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Jumlah nanosekon untuk satu milidetik simulasi.
const NS_PER_MS: u64 = 1_000_000;
/// Jumlah slot yang di-submit dalam demonstrasi penyusutan halaman, melebihi dua halaman 4KB.
const BURST_CNT: usize = 130;

/// Polling `fut` di antara langkah loop hingga selesai.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Mencetak topologi 12 CPU, dua node, dan satu penempatan core.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Menjalankan pengiriman zero-copy dua tahap dan mengembalikan buffer yang sama.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Tahap pertama: kernel mengirim `MORE` dan menahan buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Tahap kedua: `NOTIF` membangunkan future dan mengembalikan blok buffer yang sama.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Membuang future zero-copy saat kernel masih memegang buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // Future sudah hilang, tetapi slot masih memegang buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Menulis ke file simulasi, memesan ruang, dan mengalirkannya ke socket simulasi.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Meminjam buffer penerima terkelola dan toleran terhadap injeksi kehabisan.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Mengisi beberapa slot halaman, lalu mengembalikan halaman idle ke allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Menunggu completion terlambat untuk pengembalian halaman tiba dan dibuang.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Membaca dua clock dan menggerakkan waktu penggerak secara manual.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Mencetak penghitung yang dikumpulkan oleh mesin chaos.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Demo lengkap yang dapat dijalankan tersedia di [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Antarmuka

### Driver dan Platform

`MockPlatform` mengimplementasikan `Platform`: `probe_topo` mengembalikan `MockTopo`, `new_driver` mengembalikan driver dan handle wake; tipe asosiatif `Topo`, `Wake`, dan `Driver` masing-masing adalah `MockTopo`, `MockWake`, dan `MockDriver`.

`MockDriver` memegang seluruh state loop pengujian dan hanya dapat digunakan di thread yang membuatnya.

- `new` / `with_chaos`: Membuat driver tenang sesuai `DriverCfg`, atau dengan konfigurasi chaos eksplisit; keduanya mengembalikan `Rc<Self>` dan `MockWake`. Geometri `DriverCfg` yang tidak valid ditolak sebagai `InvalidInput` sebelum status driver apa pun terdaftar.
- `tick`: memindahkan antrean stager ke daftar in-flight dan maju satu langkah, mengembalikan jumlah operasi yang selesai pada langkah ini.
- `advance_clock` / `now_ns`: maju atau membaca waktu simulasi secara manual.
- `chaos_stat`: mengambil snapshot penghitung.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: jumlah slot in-flight, jumlah halaman 4KB, dasar generasi, dan total halaman yang telah reclaimed.
- `raw_wait_slot_cnt`: Jumlah slot tunggu siap mentah; nol berarti tidak ada slot yang bocor.
- `tcp_pair` / `uds_pair`: membuat sepasang endpoint stream yang sudah terhubung.
- `set_direct_io`: memilih apakah menerima buka tanpa buffer.
- `take_wake_cnt` / `take_wake_record`: membaca dan menol nol catatan wake lokal; yang terakhir juga mengembalikan core sumber terakhir yang didaftarkan di thread pemilik melalui `wake_from_core`.
- Mengimplementasikan `Clock`: `now_ns` diteruskan ke jam simulasi.
- Implementasi `IoDriver`: `flush_submit` memindahkan antrean sementara, `submit_wait` hanya menggerakkan satu langkah virtual dan mengabaikan `timeout`, `reclaim_idle` segera mereclaim halaman idle, `local_wake` mengembalikan handle wake yang menunjuk ke loop ini. Mock tidak park thread nyata: status jaringan dan file milik thread pemilik, tidak ada sumber eksternal yang dapat menyelesaikan operasi di antara dua langkah; wake jarak jauh hanya `unpark` thread pemilik, harus park nyata untuk dapat mengamati. Blocking nyata juga akan merusak determinisme dan membuat Miri tidak dapat memeriksa, sehingga semantik tunggu memerlukan pemanggil untuk poll completion dan menggerakkan lagi, tidak dapat diinterpretasikan sebagai semantik blocking `submit_wait` kernel.
- Juga mengimplementasikan `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, dan `FsDriver`, memasukkan permintaan file dan soket ke daftar in-flight yang sama.

### Konfigurasi Chaos dan Penghitung

`ChaosCfg` menggambarkan tingkat kegagalan; field persentase dipotong hingga 100 saat diset melalui metode `with_*`.

- `seed`: seed stream acak yang dapat direproduksi.
- `reorder_pct`: persentase completion yang tidak urut.
- `short_io_pct`: persentase transfer yang dipotong.
- `short_max_len`: jumlah byte maksimum untuk transfer pendek.
- `enobufs_pct`: persentase kegagalan alokasi buffer terkelola.
- `zc_notif_delay_max`: jumlah langkah jeda maksimum sebelum notifikasi zero-copy, dengan jaminan tipe bahwa nilainya tidak nol.
- `stale_cqe_pct`: persentase completion terlambat yang ditinggalkan.
- `reclaim_every_tick`: reclaim halaman idle setiap berapa beat, nol berarti nonaktif.
- `new`: konfigurasi tenang tanpa injeksi kegagalan; `Default` setara dengan `new(0)`.
- `stress`: konfigurasi intensitas tinggi, tidak urut 40%, transfer pendek 35%, batas transfer pendek 64 byte, kehabisan 15%, delay notifikasi 3 beat, terlambat 30%, reclaim setiap 16 beat.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: menimpa field yang sesuai satu per satu.

`ChaosStat` menyimpan penghitung: `submit_cnt` jumlah submit, `complete_cnt` jumlah complete, `reorder_cnt` jumlah out-of-order, `short_io_cnt` jumlah transfer pendek, `enobufs_cnt` jumlah kehabisan (kehabisan pool dan injeksi kehabisan sama-sama dihitung), `zc_more_cnt` jumlah completion pertama dengan `MORE`, `zc_notif_cnt` jumlah completion notifikasi, `cancel_cnt` jumlah tugas in-flight yang dibuang, `orphan_drop_cnt` jumlah slot yatim yang dilepaskan (slot yatim yang dilepaskan saat completion dan endpoint yatim yang dilepaskan saat destruksi thread mana pun sama-sama dihitung), `stale_cqe_injected_cnt` jumlah completion terlambat yang diinjeksi, `stale_cqe_ignored_cnt` jumlah completion terlambat yang dibuang, `reclaim_page_cnt` jumlah halaman yang direclaim.

`is_enobufs` menentukan apakah error merupakan injeksi kehabisan: diklasifikasikan sebagai `OutOfMemory`, dan kode sistem sama dengan marker injeksi `105`. Nilai error tidak mengalokasikan; kehabisan pool dan injeksi kehabisan mengembalikan error yang sama.

### Topologi

`MockTopo` mensimulasikan 2 node non-uniform access memory; masing-masing node memiliki 2 core performa dan 2 core efisiensi daya, setiap core performa membawa 2 saudara hyperthreading, total 12 prosesor logis.

- `new` / `with_cpu_li` / `Default`: membangun tata letak default, atau berdasarkan daftar prosesor yang diberikan pemanggil.
- `reset_pin`: mengosongkan catatan pin thread saat ini.
- `Topology`: `probe` mengembalikan tata letak tetap, `allowed_cpu_li` memberikan daftar prosesor, `pin_current` mencatat prosesor saat ini, `pin_verify` memverifikasi catatan.

### Wake

`MockWake` adalah handle wake antar-thread, mengimplementasikan `RemoteWake`.

- `wake` / `wake_from_core`: menambah penghitung di thread pemilik; `wake_from_core` juga mencatat core sumber; di thread lain keduanya hanya memanggil `Thread::unpark`, tidak mengubah tabel pendaftaran.
- Wake yang tiba setelah driver dihancurkan tidak membangun ulang item pendaftaran; tabel pendaftaran thread-local tidak tertahan.
- `MockDriver::take_wake_record` membaca dan menol nol penghitung serta core sumber terakhir; `take_wake_cnt` hanya mengembalikan penghitung, tetapi juga menol nol catatan tersebut.

### Jam

`MockClock` adalah jam monoton yang tidak membaca waktu sistem operasi.

- `new`: berhenti di titik nol.
- `now_ns` / `tick_cnt`: nanosecond saat ini dan jumlah langkah yang telah dijalankan.
- `advance` / `advance_ns`: maju berdasarkan interval waktu atau jumlah nanosecond, menggunakan penjumlahan jenuh.
- `step_tick`: maju sejumlah nanosecond yang diberikan dan menambah jumlah langkah.
- `Clock::now_ns`: nama sama dengan metode bawaan, diteruskan ke pembacaan yang sama.

### Sistem File

`MockFs` adalah implementasi memori murni di balik `FsDriver`: direktori akar `/`, path dipecah berdasarkan `/` dan `\` serta diurai `.` dan `..`, setiap file terbuka berkorespondensi dengan satu handle, daftar direktori diurutkan berdasarkan nama. `MockFile` adalah handle bernomor, mengimplementasikan `Debug`.

- Saat membuka, periksa `direct`, `create`, `create_new`, dan `truncate`; direktori induk harus berupa direktori. Pembuatan eksklusif yang menemui nama yang sudah terpakai (termasuk tautan simbolis menggantung) mengembalikan `AlreadyExists`, dan tidak mengikuti tautan di segmen terakhir.
- Membuka hanya untuk append langsung memberikan hak tulis; penulisan selalu terjadi di akhir file. File baru menggunakan bit izin yang diberikan pemanggil, tanpa menerapkan umask host; pembukaan ulang tidak mengubah izin yang sudah ada.
- Pembacaan dan penulisan memeriksa izin sesuai mode saat dibuka; penulisan append terjadi di akhir file; penulisan non-kosong memperluas file dengan nol; penulisan kosong mengembalikan nol, dengan panjang dan stempel waktu tidak berubah; `file_alloc` hanya memesan kapasitas; `file_set_len` menyesuaikan panjang; panjang yang melebihi ruang alamat ditolak, dan kegagalan pemesanan mengembalikan memori tidak mencukupi.
- Handle mentah yang terdaftar mempertahankan mode buka dan keberadaan inode saat pendaftaran, hanya dapat diambil alih sekali; penutupan setelah pengambilalihan melepaskan referensi yang ada.
- Operasi direktori mencakup pembuatan, pembuatan rekursif, penghapusan file, penghapusan direktori kosong, penamaan ulang, sinkronisasi direktori, dan penumpangan; direktori akar tidak dapat dihapus atau dinamai ulang, penamaan ulang tidak dapat memindahkan direktori ke subtree dirinya sendiri.
- Path bukan UTF-8 valid, range melampaui ruang alamat, direktori tidak kosong, dan kondisi serupa dipetakan ke `io::ErrorKind` yang sesuai.

Tipe asosiasi `File` dari `FsDriver` adalah `MockFile`, metode meliputi `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` dari `SendFileDriver` membaca range yang ditentukan dari file simulasi dan menuliskannya ke endpoint stream, mengembalikan jumlah byte aktual.

### Pool Buffer dan Soket

`MockBufPool` dibuat oleh `NetDriver::buf_pool_new`, menyimpan sejumlah blok zero-init yang tetap.

- `total_cap` / `buf_len` / `free_cnt`: jumlah total blok, byte per blok, dan jumlah idle saat ini.
- Kegagalan mengambil blok melaporkan `ENOBUFS`, injeksi kehabisan juga menuju error yang sama; `buf_acquire` dan jalur penerima terkelola berbagi penghitung injeksi yang sama, sehingga kehabisan pool untuk penerima UDP terkelola juga terlihat di mock.
- `MockManagedBuf` adalah blok yang dipinjamkan: `as_slice` memberikan prefix yang terinisialisasi, `cap` memberikan kapasitas seluruh blok, mengimplementasikan `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, dan `SetLen`; saat destruktor, blok dikembalikan ke pool.

`MockSock` adalah handle socket yang terdaftar di driver. `MockUnboundSock` adalah handle yang dibuka driver tetapi belum diserahkan ke event loop; `sock_adopt` memverifikasi driver dan thread pemilik, handle asing melaporkan `Unsupported`; handle yang diterima tetapi belum diadopsi, terlepas dari destruksi di thread ini atau thread lain, menulis nomor endpoint ke antrean pelepasan bersama driver, yang kemudian dilepaskan oleh langkah berikutnya driver, sesuai kontrak `Send` dan kepemilikan linear `UnboundSock`.

Metode `NetDriver` meliputi `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, dan `sock_close`; dua metode pengambilalihan dari soket standar mengembalikan `Unsupported`.

`TcpDriver` menimpa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`; `tcp_connect_with` terhubung terlebih dahulu, lalu mengirimkan buffer. Koneksi yang diterima dari pendengaran wildcard menggunakan target panggil klien sebagai alamat lokal; saat port sementara habis, pengikatan melaporkan `AddrInUse`. Melakukan accept pada soket aliran yang belum memanggil `listen` akan selesai dengan `InvalidInput`.

`UdpDriver` menimpa `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch`, dan `udp_send_gso`. Selain itu, tersedia metode nonblok `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch`, dan `try_send_gso`. `udp_recv_meta_from` dan jalur massal melaporkan metadata yang sama: `len` tidak melebihi kapasitas buffer penerimaan, `truncated` menandai datagram yang dipotong, ukuran segmen dan bit ECN dipertahankan apa adanya; `udp_recv_managed_from` default mengambil blok melalui `buf_acquire` dan berbagi injeksi kehabisan dengan pengambilan blok terkelola lainnya. Beban segmen default adalah 1472 byte, port sementara datagram dialokasikan mulai dari 50000, dan ketika habis, pengikatan melaporkan `AddrInUse`.

`UdsDriver` mencakup `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`; tabel path mendengarkan memastikan path yang sama hanya dapat diikat sekali, alamat lokal menggunakan alamat tidak ditentukan.

### Perluasan Simulasi Chaos

- `ExtChaosCfg` dan `ExtChaosStat`: masing-masing menginjeksi overflow pemantauan direktori (`watch_overflow_pct`), pengacakan urutan (`watch_reorder_pct`), konflik lock byte (`lock_conflict_pct`), batas kuota handle UDS (`handle_quota_cap`), dan pemotongan pesan kontrol (`cmsg_trunc_pct`).
- Cakupan kontrak: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, tautan keras, tautan lunak, lock rentang, timestamp dan pembacaan/penulisan vektor), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` dan `TtyDriver`, semuanya mempertahankan single-core tanpa pemanggilan sistem dan sesuai pemeriksaan ketat Miri.
- Handle terkait: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` mengembalikan `MockSpawnRecord` untuk pid tersebut, yang mencatat program, parameter, lingkungan, direktori kerja, handle warisan, sinyal yang telah dikirim, dan status penangguhan.

## Rincian Evaluasi Kinerja

${ ./bench/detail.md }
