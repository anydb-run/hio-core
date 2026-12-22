# hio_mock

Backend kacau deterministik hio, menyediakan injeksi kegagalan boleh ulangi, sistem fail dan rangkaian memori tulen, serta jam yang didorong secara manual untuk gelung peristiwa teras tunggal. Ia menempatkan pengesahan, penyelesaian, pembatalan dan pengumpulan semula operasi berasaskan penyelesaian dalam satu gelung ujian, membolehkan laluan salinan sifar, pinjaman penimbal dan pengumpulan semula halaman diuji berulang kali tanpa teras asli.

## Penilaian Prestasi

${ ./bench.md }

## Ciri Utama

- Penyuntikan gangguan teras tunggal: Semua operasi berbaris dalam pemandu pada benang yang sama, mengikut benih menyuntik penyempurnaan tidak-sekala, penghantaran pendek, kehabisan penampan urus dan penyempurnaan lewat.
- Jadual slot berhalaman: `PagedSlab` menggunakan halaman 4KB untuk menampung 64 slot dalam penerbangan, halaman kosong sepenuhnya dilepaskan pada paras air purata gerak eksponen semasa pemuliharaan berkala atau manual; pemuliharaan menaikkan `gen_floor`, penyempurnaan lewat tidak akan melanggar slot guna-semula.
- Dua fasa salinan sifar: `tcp_send_zc` dahulu menerima penyelesaian dengan `MORE`, penimbal masih dimiliki oleh teras, kemudian `NOTIF` baru membangunkan tugasan dan menyerahkan blok yang sama; apabila tugasan dibuang, token `hio_slab::RawGuard` meninggalkan pemilikan dalam loket, pelepasan berlaku apabila pemberitahuan tiba.
- Penganjauan keupayaan: `cap()` hanya menyatakan keupayaan penerapan sebenar, rangkaian memori tidak mempunyai penerangan TLS teras, oleh itu `ktls` adalah palsu.
- Backend memori tulen: `MockFs` menyimpan pepohon direktori dan kandungan fail, manakala `MockNet` menyambungkan titik akhir aliran menggunakan gelung bait; datagram menyokong penghantaran dan penerimaan pukal, pembebanan berperingkat, penghantaran dan penerimaan sambungan (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL serta bit pemberitahuan kesesakan eksplisit.
- Penyuntikan isyarat keadaan memori: `SignalState` menggunakan senarai bebas slot untuk mengurus pemantauan `MockSignal`, `inject_signal` dan `inject_signal_err` mengunci penyampaian dan kerosakan mengikut petak isyarat, tiada peristiwa hilang antara `await` bersambung, tanpa memerlukan panggilan sistem dan arahan atomik.
- Jam manual: `MockClock` tidak membaca masa OS, didorong oleh gelung ujian langkah demi langkah, setiap langkah memajukan tepat satu milisaat.
- Boleh diulang mengikut benih: Benih `ChaosCfg` yang sama menghasilkan urutan gangguan yang sama, penunjuk dan perubahan slot halaman boleh dibandingkan ketik demi ketik.

## Susunan Fail

| Fail                     | Kandungan                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Ekspor modul, semua antara muka awam diimport dari akar pakej.                                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` dan aliran rawak.                              |
| `src/clock.rs`           | `MockClock` dan pemalar nanosaat per milisaat.                                                             |
| `src/wake.rs`            | `MockWake`, pendaftaran ganguan setempat benang dan nombor pemandu.                                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` dan senarai bebas slot isyarat.                                |
| `src/topo.rs`            | `MockTopo` dan susun atur 12 pemproses tetap.                                                              |
| `src/fs/`                | `MockFs` pepohon direktori memori tulen dan pemegang `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Pelaksanaan memori untuk `FsExtDriver` dan `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` dan `MockUnboundSock`.                              |
| `src/net_ext.rs`         | Penalaan, pengintipan dan datagram taburan untuk `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulasi `ProcSpawnDriver`, `ShmDriver` dan `TtyDriver`, serta `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulasi `MountWatchDriver`, `WatchDriver` dan `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` dan kiraan suntikan kegagalan lanjutan.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, barisan operasi dan pelbagai tugasan bersepadu.                        |
| `examples/mock_chaos.rs` | Demonstrasi lengkap: topologi, nol-salinan, pembatalan, fail, penampan sewa, pemuliharaan halaman dan jam. |

## Penggunaan dan Antara Muka

```rust
//! Memacu backend kacau deterministik pada benang tunggal: mengesan topologi simulasi, menghantar dengan salinan sifar dua fasa,
//! membatalkan future apabila teras masih memegang penimbal, menghulurkan fail simulasi secara aliran ke soket simulasi,
//! meminjam penimbal terima terurus dan mengecuti halaman loket 4KB.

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

/// Bibit aliran kegagalan boleh ulangi.
const SEED: u64 = 0x5eed_cafe;
/// Beban demonstrasi salinan sifar.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Beban ditulis ke fail simulasi.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Beban dihulurkan ke penerima terurus.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Bilangan nanos bagi satu milisekon simulasi.
const NS_PER_MS: u64 = 1_000_000;
/// Bilangan loket yang dikemukakan dalam demonstrasi pengecutan halaman, melebihi dua halaman 4KB.
const BURST_CNT: usize = 130;

/// Memeriksa `fut` antara langkah gelung, sehingga selesai.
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

/// Mencetak topologi 12 CPU, dua nod, dan satu penempatan teras.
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

/// Menjalankan penghantaran salinan sifar dua fasa dan menyerahkan blok penimbal yang sama.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fasa pertama: teras menyerahkan `MORE` dan menyimpan penimbal.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fasa kedua: `NOTIF` membangunkan future dan menyerahkan blok penimbal yang sama.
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

/// Membuang future salinan sifar apabila teras masih memegang penimbal.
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

  // future telah lenyap, tetapi loket masih memegang penimbal.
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

/// Menulis fail simulasi, meluah ruang, dan menghulirkannya secara aliran ke soket simulasi.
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

/// Meminjam penimbal terima terurus dan bertolak ansur dengan kehabisan yang diinjeksi.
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

/// Menampung beberapa halaman loket, kemudian mengembalikan halaman kosong kepada pengagreg.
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
  // Menunggu penyelesaian lewat bagi halaman dikumpul tiba dan dibuang.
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

/// Membaca dua jam dan mendorong masa pemandu secara manual.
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

/// Mencetak pemangka yang dikumpul oleh enjin kacau.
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

Untuk demonstrasi lengkap yang boleh dijalankan, lihat [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Antara Muka

### Pemandu dan Platform

`MockPlatform` melaksanakan `Platform`: `probe_topo` mengembalikan `MockTopo`, `new_driver` mengembalikan pemandu dan pemegang ganguan; jenis berkaitan `Topo`, `Wake` dan `Driver` masing-masing `MockTopo`, `MockWake` dan `MockDriver`.

`MockDriver` memegang keadaan seluruh gelung ujian, hanya boleh digunakan pada benang yang menciptakannya.

- `new` / `with_chaos`: mencipta pemacu tenang mengikut `DriverCfg`, atau dengan konfigurasi chaos yang eksplisit; kedua-duanya mengembalikan `Rc<Self>` dan `MockWake`. Geometri `DriverCfg` yang tidak sah ditolak dengan `InvalidInput` sebelum sebarang keadaan pemacu didaftarkan.
- `tick`: Memindahkan barisan pra-stag ke senarai dalam penerbangan dan memajukan satu langkah, mengembalikan bilangan operasi yang disempurnakan pada langkah ini.
- `advance_clock` / `now_ns`: Menggeser jam simulasi secara manual atau membacanya.
- `chaos_stat`: MengambilSnapshot penunjuk.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Bilangan slot dalam penerbangan, bilangan halaman 4KB, lantai generasi dan jumlah halaman yang dimulihkan.
- `raw_wait_slot_cnt`: bilangan slot tunggu sedia mentah; sifar bermakna tiada slot yang bocor.
- `tcp_pair` / `uds_pair`: Mencipta sepasang hujung aliran yang tersambung.
- `set_direct_io`: memilih sama ada menerima pembukaan tanpa penimbal.
- `take_wake_cnt` / `take_wake_record`: Membaca dan menetapkan sifar rekod ganguan setempat; yang terakhir juga mengembalikan teras sumber terkini yang didaftarkan melalui `wake_from_core` pada benang pemilik.
- Melaksanakan `Clock`: `now_ns` teraju ke jam simulasi.
- Menerap `IoDriver`: `flush_submit` memindahkan barisan simpanan, `submit_wait` hanya mendorong satu langkah maya dan mengabaikan `timeout`, `reclaim_idle` segera mengumpul semula halaman kosong, `local_wake` mengembalikan pemegang sedar yang menuju gelung ini. mock tidak park benang sebenar: status rangkaian dan fail semua milik benang pemilik, tiada sumber luar antara dua langkah yang mampu menyelesaikan operasi; sedar jauh hanya `unpark` benang pemilik, park sebenar diperlukan untuk pemerhatian. Penghalang sebenar juga akan memusnahkan determinisme dan menghalang Miri daripada memeriksa, oleh itu semantik tunggu memerlukan pemanggil memeriksa penyelesaian dan mendorong semula, tidak boleh difahami mengikut semantik penghalang `submit_wait` teras.
- Juga melaksanakan `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` dan `FsDriver`, menyusun permintaan fail dan soket ke dalam senarai dalam penerbangan yang sama.

### Konfigurasi dan Penunjuk Kekacauan

`ChaosCfg` menggambarkan kadar gangguan, medan persentase dipotong ke 100 bila ditetapkan melalui kaedah `with_*`.

- `seed`: Benih aliran rawak yang boleh diulang.
- `reorder_pct`: Persentase penyempurnaan tidak-sekala.
- `short_io_pct`: Persentase penghantaran terpotong.
- `short_max_len`: Bait maksimum bagi penghantaran pendek.
- `enobufs_pct`: Persentase kegagalan alokasi penampan urus.
- `zc_notif_delay_max`: bilangan denyut lengah maksimum sebelum pemberitahuan salinan sifar; jenisnya dijamin bukan sifar.
- `stale_cqe_pct`: Persentase penyempurnaan lewat yang ditinggalkan.
- `reclaim_every_tick`: Memulihkan halaman kosong setiap N ketuk, sifar bermakna dimatikan.
- `new`: Konfigurasi tenang, tiada penyuntikan gangguan; `Default` sama dengan `new(0)`.
- `stress`: Konfigurasi intensiti tinggi, tidak-sekala 40%, penghantaran pendek 35%, had penghantaran pendek 64 bait, kehabisan 15%, tunda notifikasi 3 ketuk, lewat 30%, pulihkan setiap 16 ketuk.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Melebihkan medan sepadan satu demi satu.

`ChaosStat` menyimpan pemangka: `submit_cnt` bilangan pengesahan, `complete_cnt` bilangan penyelesaian, `reorder_cnt` bilangan susunan rawak, `short_io_cnt` bilangan penghantaran pendek, `enobufs_cnt` bilangan kehabisan (kehabisan kolam dan kehabisan injeksi dikira bersama), `zc_more_cnt` bilangan penyelesaian pertama dengan `MORE`, `zc_notif_cnt` bilangan penyelesaian pemberitahuan, `cancel_cnt` bilangan tugasan dalam perjalanan yang dibuang, `orphan_drop_cnt` bilangan loket anak yatim yang dibebaskan (loket anak yatim yang dibebaskan pada penyelesaian dan hujung belum diambil yang dibebaskan pada pemusnahan sebarang benang dikira bersama), `stale_cqe_injected_cnt` bilangan penyelesaian lewat yang diinjeksi, `stale_cqe_ignored_cnt` bilangan penyelesaian lewat yang dibuang, `reclaim_page_cnt` bilangan halaman dikumpul semula.

`is_enobufs` menentukan sama ada ralat ialah kehabisan yang diinjeksi: dikategorikan sebagai `OutOfMemory`, dan kod sistem sama dengan penanda injeksi `105`. Nilai ralat sifar pengagregan, kehabisan kolam dan kehabisan injeksi mengembalikan ralat yang sama.

### Topologi

`MockTopo` mensimulasikan 2 nod akses memori tidak seragam, setiap nod mempunyai 2 teras prestasi dan 2 teras kecekapan tenaga, setiap teras prestasi membawa 2 adik-beradik hiperthread, jumlah 12 pemproses logik.

- `new` / `with_cpu_li` / `Default`: Membina susun atur lalai, atau membina mengikut senarai pemproses yang diberikan oleh pemanggil.
- `reset_pin`: Mengosangkan rekod pin teras benang semasa.
- `Topology`: `probe` mengembalikan susun atur tetap, `allowed_cpu_li` memberikan senarai pemproses, `pin_current` merekodkan pemproses semasa, `pin_verify` memverifikasi rekod.

### Ganguan

`MockWake` ialah pemegang ganguan antara-benang, melaksanakan `RemoteWake`.

- `wake` / `wake_from_core`: Mengumpul kiraan pada benang pemilik, `wake_from_core` juga merekodkan teras sumber; pada benang lain kedua-duanya hanya memanggil `Thread::unpark`, tidak mengubah daftar.
- Ganguan yang tiba selepas pemusnahan pemandu tidak akan membina semula item daftar, daftar setempat benang tidak akan tertinggal.
- `MockDriver::take_wake_record` membaca dan menetapkan sifar kiraan serta teras sumber terkini; `take_wake_cnt` hanya mengembalikan kiraan, juga menetapkan sifar rekod tersebut.

### Jam

`MockClock` ialah jam monotonik yang tidak membaca masa OS.

- `new`: Berhenti pada saat sifar.
- `now_ns` / `tick_cnt`: Bilangan nanosaat semasa dan bilangan langkah yang telah dijalankan.
- `advance` / `advance_ns`: Memajukan mengikut selang masa atau bilangan nanosaat, penambahan tepu.
- `step_tick`: Memajukan bilangan nanosaat yang diberikan dan menambah satu pada bilangan langkah.
- `Clock::now_ns`: Nama sama dengan kaedah tetap, teraju ke pembacaan yang sama.

### Sistem Fail

`MockFs` ialah pelaksanaan dalam memori tulen di sebalik `FsDriver`: direktori akar ialah `/`, laluan dipecah mengikut `/` dan `\` dan menumpukan `.` dan `..`, setiap fail terbuka sepadan dengan sebuah pemegang, senarai direktori disusun mengikut nama. `MockFile` ialah pemegang bernombor, melaksanakan `Debug`.

- Semasa membuka, semak `direct`, `create`, `create_new` dan `truncate`; laluan induk mesti direktori; penciptaan eksklusif yang menemui nama yang telah digunakan (termasuk pautan simbolik tergantung) mengembalikan `AlreadyExists`, dan tidak mengikuti pautan segmen terakhir.
- Membuka dalam mod tambah sahaja memberikan kebenaran menulis, dan penulisan sentiasa berlaku di hujung fail; fail baharu menggunakan bit kebenaran yang dihantar oleh pemanggil, tanpa menggunakan umask hos; membuka semula tidak mengubah kebenaran sedia ada.
- Kebenaran baca-tulis disemak mengikut mod semasa pembukaan; penulisan tambah berlaku di hujung fail; penulisan bukan kosong akan meluaskan fail dengan sifar; penulisan kosong mengembalikan sifar, dengan panjang dan cap masa tidak berubah; `file_alloc` hanya menempah kapasiti; `file_set_len` melaraskan panjang; panjang yang melebihi ruang alamat ditolak, dan kegagalan tempahan mengembalikan ralat kekurangan memori.
- Pemegang mentah yang didaftarkan mengekalkan mod pembukaan semasa pendaftaran dan inode kekal hidup; ia hanya boleh diambil alih sekali, dan penutupan selepas pengambilalihan melepaskan rujukan asal.
- Operasi direktori meliputi cipta, cipta rekursif, padam fail, padam direktori kosong, namakan semula, segerakkan direktori dan senaraikan; direktori akar tidak boleh dipadam atau dinamakan semula, namakan semula tidak boleh memindahkan direktori ke subpokoknya sendiri.
- Laluan yang bukan UTF-8 sah, rentang melampaui ruang alamat, direktori tidak kosong dan sebagainya dipetakan ke `io::ErrorKind` sepadan.

Jenis berkaitan `File` bagi `FsDriver` ialah `MockFile`, kaedah termasuk `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` dalam `SendFileDriver` membaca julat tertentu dari fail simulasi dan menulis ke hujung aliran, mengembalikan bilangan bait sebenar.

### Kolam Penampan dan Soket

`MockBufPool` dicipta oleh `NetDriver::buf_pool_new`, menyimpan bilangan tetap blok yang diinisialisasi sifar.

- `total_cap` / `buf_len` / `free_cnt`: Jumlah blok, bait per blok dan bilangan kosong semasa.
- Gagal mendapatkan blok melaporkan `ENOBUFS`, kehabisan injeksi juga menuju ke ralat yang sama; `buf_acquire` dan setiap laluan terima terurus berkongsi kiraan injeksi yang sama, oleh itu kehabisan kolam pakej terima terurus UDP juga kelihatan dalam mock.
- `MockManagedBuf` ialah blok yang disewakan: `as_slice` memberikan prafiks yang telah diinisialisasi, `cap` memberikan kapasiti keseluruhan blok, melaksanakan `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` dan `SetLen`; semasa pemusnahan, mengembalikan blok ke kolam.

`MockSock` ialah pemegang soket yang didaftarkan pada pemandu. `MockUnboundSock` ialah pemegang yang dibuka oleh pemandu tetapi belum diserahkan kepada gelung peristiwa; `sock_adopt` mengesahkan pemandu dan benang pemilik, pemegang asing melaporkan `Unsupported`; pemegang yang diterima tetapi belum diambil, sama ada dimusnahkan pada benang ini atau benang lain, menulis nombor hujung ke barisan pelepasan perkongsian pemandu, dibebaskan oleh langkah seterusnya pemandu, mematuhi kontrak `Send` dan pemilikan linear `UnboundSock`.

Kaedah `NetDriver` termasuk `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` dan `sock_close`, dua kaedah yang mengambil alih dari soket pustaka piawai mengembalikan `Unsupported`.

`TcpDriver` meliputi `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`; `tcp_connect_with` menyambung dahulu kemudian menghantar penimbal. Sambungan yang diterima oleh pendengar wildcard menggunakan sasaran dail klien sebagai alamat tempatan; apabila port sementara habis, pengikatan melaporkan `AddrInUse`. Melaksanakan accept pada soket aliran yang belum memanggil `listen` akan selesai dengan `InvalidInput`.

`UdpDriver` mengatasi `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` dan `udp_send_gso`; terdapat juga kaedah bukan segerak `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` dan `try_send_gso`. `udp_recv_meta_from` dan laluan pukal melaporkan metadata yang sama: `len` tidak melebihi kapasiti penimbal penerimaan, `truncated` menandakan datagram telah dipotong, manakala saiz segmen dan bit ECN dikekalkan seadanya; `udp_recv_managed_from` lalai memperoleh blok melalui `buf_acquire` dan berkongsi suntikan kehabisan dengan perolehan blok terurus yang lain. Beban segmen lalai ialah 1472 bait, manakala port sementara datagram diperuntukkan bermula dari 50000; apabila habis, ikatan melaporkan `AddrInUse`.

`UdsDriver` merangkumi `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`; jadual pendengaran laluan memastikan laluan yang sama hanya boleh diikat sekali, alamat setempat menggunakan alamat tidak ditetap.

### Perluasan Simulasi Kekacauan

- `ExtChaosCfg` dan `ExtChaosStat`: masing-masing menyuntak limpahan pemantauan direktori (`watch_overflow_pct`), susunan rawak (`watch_reorder_pct`), pertembungan kekunci byte (`lock_conflict_pct`), had kuota pemegang UDS (`handle_quota_cap`) dan pengpotongan mesej kawalan (`cmsg_trunc_pct`).
- Kontrak liputan: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, pautan keras, pautan lembut, kekunci julat, cap masa dan baca/tulis vektor), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` dan `TtyDriver`, kesemuanya mengekalkan uniproses tanpa panggilan sistem dan serasi dengan pemeriksaan ketat Miri.
- Pemegang sepadan: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` mengembalikan `MockSpawnRecord` untuk pid tersebut, yang merekodkan program, parameter, persekitaran, direktori kerja, pemegang yang diwarisi, isyarat yang telah dihantar dan status tertangguh.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }
