# hio_exec

Inti penjadwalan single-core hio. Satu thread OS secara eksklusif memiliki satu core eksekusi; tugas, antrean siap, roda waktu, dan kolam blok semuanya milik thread tersebut. Jalur panas penjadwalan tidak mengunci, dan tidak menerbitkan instruksi atomik.

Menyediakan tiga hal ke lapisan atas: membuat dan membangunkan tugas, membangunkan tugas berdasarkan tenggat, dan menyerahkan panggilan blocking ke thread di luar core. Event penyelesaian dikirim oleh driver pemanggil, sehingga kernel yang sama dapat berjalan pada driver platform nyata maupun backend pengujian deterministik berbasis memori murni.

## Evaluasi Performa

${ ./bench.md }

## Ciri Inti

- Referensi count bias: header tugas 56 byte menggunakan count biasa pada thread pemilik; hanya waker yang diklon antarkore yang memakai count remote. Bangun, klon lokal, dan pelepasan semuanya berupa baca/tulis biasa.
- Slot tugas berpaginated: lima kelas ukuran 128 hingga 2048 byte di-chunk dari halaman 16 KiB dengan selarasan 16 byte; setiap core menyimpan blok kosong dalam cache. Jalur panas spawn dan penyelesaian tidak menerbitkan instruksi atomik, dan alamat tidak berubah selama masa hidup tugas. Ketika semua blok di satu halaman dikembalikan, halaman langsung diserahkan ke allocator global. Kelas ukuran yang tidak digunakan selama satu detak 1 Hz berturut-turut juga mengembalikan blok cache ke halaman, sehingga core yang menganggur tidak lama menahan memori. Future dengan kebutuhan selarasan melebihi 16 byte mundur ke alokasi heap terpisah.
- Bangun root zero-atomik: waker dari root future `block_on` menempatkan penghitung referensi dan bit bangun dalam sel-sel biasa milik thread pemilik; bangun lokal, klon, dan pelepasan semuanya tidak menerbitkan instruksi atomik. Hanya waker yang diklonkan ke thread lain yang ditingkatkan menjadi referensi kuat dan memberikan notifikasi loop melalui field atomik. Bangun lintas-core dikirim melalui slot hook tanpa kunci; tidak lagi mengunci untuk setiap bangun. Pada sinyal tutup, pertama tunggu sinyal lintas-core yang sedang berjalan untuk keluar, lalu konversi referensi lokal yang masih ada menjadi penghitung referensi kuat; waker yang terlambat direclaim oleh thread terakhir yang melepaskannya.
- Loop masuk tunggal: executor hanya melakukan satu masuk konteks per putaran; tiket bangun, pergeseran waktu, dan penggerak tugas semuanya menggunakan keadaan masuk yang sama; putaran tanpa timer menggunakan sampling lazy detak 64 putaran untuk memulihkan clock, loop menganggur atau murni lokal tidak lagi memanggil clock setiap putaran.
- Spin adaptif yang digerakkan bangun jarak jauh: hanya ketika tiket benar-benar mengalir balik lintas-core, atau root future mengamati bangun jarak jauh, anggaran parkir di-reset menjadi `SHORT_SPIN_CNT`; setiap spin yang tidak mendapatkan kerja dipotong setengahnya. Loop I/O single-core murni karenanya zero-spin sebelum menunggu kernel, dan saat burst produsen jarak jauh mampu menangkap bangun berikutnya yang segera menyusul.
- Tugas tidak memegang referensi: tugas yang di-spawn melalui konteks core hanya mencatat nomor konteks, pointer kotak masuk, dan generasi; spawn dan pelepasan masing-masing mengurangi satu penghitung referensi. Tiket lintas-core langsung masuk ke kotak masuk tersebut, tidak lagi memindai registry global. Kotak masuk dipakai ulang per generasi; tiket kedaluwarsa dikembalikan ke pengirim, sehingga waker terlambat tidak akan menulis ke konteks baru.
- Antrean siap tanpa alokasi: cincin tetap 2 KB tetap berada di cache level-1, ditambah satu slot bangun terakhir dan satu linked list overflow invasif yang memuat header tugas; setelah puncak lalu lintas berlalu, antrean kembali ke ukuran tetap.
- Penjadwalan waktu konstan: roda waktu bitmap empat tingkat dengan 64 slot menempati total 4 KB; batas waktu berikutnya dihitung sekali melalui rotasi bitmap dan penghitungan nol ekor, semua slot kosong dilewati; tersedia pula `TimerSlot` independen yang dapat dipasang ulang dan dibatalkan di tempat. `with_tick_ns` dapat mengubah skala menjadi 250 µs atau 500 µs, tata letak empat tingkat 64 slot dan penggunaan 4 KB tidak berubah; durasi yang dapat direpresentasikan satu putaran penuh menyusut seiring skala yang lebih pendek. Batas waktu sub-skala melewati jalur cepat nanodetik presisi; selama belum jatuh tempo, linked list tidak diubah. Saat kaskade lintas tingkat, seluruh linked list yang jatuh tempo didistribusikan ulang secara massal, sementara urutan FIFO di dalam satu slot tetap dipertahankan. Pembatalan massal hanya melakukan satu perhitungan ulang setelah nilai minimum saat ini dipindahkan, sehingga tidak perlu memindai ulang satu per satu.
- Jam dinding inersia dan hook pasca-bangun: `now_ns` / `now_ms` membaca jam monoton yang di-cache oleh eksekutor setiap putaran, `wall_clock_us` / `wall_clock_ms` menggunakan kalibrasi inersia untuk menghindari panggilan sistem `clock_gettime` berke_frekuensi tinggi; `register_wake_hook` memungkinkan connection pool atau state machine mendaftarkan callback berbiaya rendah setelah kembali dari pembangkitan kernel, berdasarkan generasi.
- Penjadwalan grup berbobot: grup penjadwalan pendukung memilih berdasarkan waktu berjalan virtual terkecil yang sudah diskalakan. Konversi kuota kini memakai kebalikan titik tetap yang telah dihitung sebelumnya; satu operasi kali-tambah dan satu geser kanan sudah cukup untuk pencatatan biaya, tanpa lagi pembagian bilangan bulat; setiap polling menagih biaya berdasarkan selisih jam dinding, dengan batas atas satu irisan kooperatif per penagihan. Waktu saat thread inti direbut oleh sistem operasi tidak dicatat ke grup yang direbut; bloking nyata di dalam poll juga hanya dicatat satu irisan, karena task tersebut telah menguasai seluruh inti dan seharusnya diserahkan ke pool bloking; inti yang tidak pernah memakai grup pendukung sepenuhnya melewati reset saat idle.
- Reclaim memori menganggur: hook reclaim 1 Hz maju seiring loop; tabel slot, kolam buffer, atau driver dapat menggunakannya untuk mengembalikan memori fisik yang menganggur, tanpa tugas timer khusus. Hook disimpan dalam tabel slot padat ber-generasi; unregister dan cek hidup keduanya konstan waktu, snapshot detak menggunakan ulang buffer yang sama sehingga runtime stabil tidak lagi mengalokasikan. Kelas ukuran menganggur pada tabel slot tugas juga digantungkan ke detak ini, dan hanya ketika ada blok cache yang memasukkan waktu reclaim berikutnya ke batas atas parkir.
- Peluncuran lazy kolam blok: thread worker baru dibuat saat tugas blocking pertama; setelah idle timeout, thread keluar sendiri. Core yang tidak menggunakan kemampuan blocking tidak meninggalkan thread tersisa. Hasil dikembalikan melalui kanal single-value tanpa kunci; pihak yang menunggu mem-poll tanpa mengunci, pembatalan dan penutupan kolam keduanya dikonversi menjadi error yang eksplisit.
- Penutupan berurutan: executor pertama-tama menutup root wake, lalu membatalkan tugas aktif, mengosongkan timer wheel, menyatukan thread kerja, dan terakhir membebaskan driver; bangun terlambat hanya akan mengenai sinyal yang telah ditutup.
- Ganda jalur `no_std` + `alloc`: fitur `std` default menyediakan clock sistem, kolam thread blocking, dan konversi error pustaka standar; setelah fitur default dimatikan, inti penjadwalan, roda waktu, dan kotak masuk tiket terkompilasi lengkap. Keadaan lokal kini ditanggung oleh satu antarmuka slot terpadu; platform bare-metal dapat menggunakan `register_bare_tls_hook` untuk mendaftarkan callback "nomor core saat ini + pointer slot per-core", dan bila belum terdaftar, mundur ke slot statis bawaan core 0.

## Tata Letak File

- `src/lib.rs`: ringkasan tingkat paket dan ekspor antarmuka publik.
- `src/task/`: header task, hitungan referensi bias, state machine, dan handle task mentah.
- `src/slab.rs`: cache slot task per-inti berdasarkan kelas ukuran, pemotongan halaman 16 KiB, dan daur ulang tingkat halaman.
- `src/tls.rs`: slot terpadu untuk status lokal inti, data lokal thread host, serta callback slot mode bare-metal.
- `src/cold_mutex.rs`: mutex jalur dingin: `Mutex` host atau spinlock satu byte mode bare-metal.
- `src/portable.rs`: konvergensi panic, penghentian akibat overflow hitungan referensi, dan fallback pelepasan giliran.
- `src/waker.rs`: tabel pembangkitan dua jalur, peminjaman waker, dan kotak masuk tiket lintas inti.
- `src/queue/`: ring siap, linked list overflow, anggaran kooperatif, dan konteks inti.
- `src/sched/`: preemtif kolaboratif berbasis time-slice dan antrean keadilan berbobot (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: roda waktu, primitif tidur dan timeout, penjadwalan periodik, `TimerSlot` yang dapat dipasang ulang di tempat, hook reiklaim 1 Hz (`ReclaimSlot`), dan hook pasca-bangun.
- `src/blocking.rs`: pool thread bloking yang dibuat sesuai kebutuhan dan keluar saat idle (hanya `std`).
- `src/blocking_job.rs`: unit penghapusan tipe untuk tugas blokir, slot hasil bernilai tunggal, dan `BlockingHandle` (hanya `std`).
- `src/stack.rs`: perhitungan batas bawah tumpukan thread pekerja (`worker_stack_byte`, hanya `std`).
- `src/exec/`: loop eksekutor, jam sistem, dan urutan penutupan.
- `src/step.rs`: jembatan penggerak langkah tunggal nonblokir untuk event loop host (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` dengan gerbang tepi tidur inti tiga status dan handle bangun langsung tanpa atomik `TaskWakeRef`.
- `src/ui_wake.rs`: jembatan bangun UI host `UiWakeBridge` dengan penggabungan tepi lintas thread.
- `src/join.rs`: handle penggabungan task dan perluasan hasil.
- `src/comb.rs`: `join`, `try_join`, `select`, dan `Either` tanpa alokasi.
- `src/error.rs`: penyebab kegagalan task.
- `examples/exec_loop.rs`: demonstrasi lengkap: pembuatan task turunan, pelepasan giliran, penjadwalan, bloking, dan pembersihan saat penutupan.

## Penggunaan dan Antarmuka

```rust
//! Menggerakkan satu `Executor` di atas backend mock deterministik: spawn tugas,
//! yield kooperatif, menunggu sleep, interval, dan timeout, offload satu
//! closure blocking, memasang hook reclaim 1 Hz, dan mendemonstrasikan
//! tugas latar belakang dibatalkan saat executor di-destroy.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Menghitung jumlah detak reclaim yang diterima.
struct TickHook {
  /// Jumlah detak yang diterima.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Menyematkan flag saat future yang memegangnya dibuang.
struct DropProbe {
  /// Flag yang dibagikan dengan thread utama.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nilai koleksi untuk demonstrasi.
struct Summary {
  /// Output tugas yang di-spawn, dibaca melalui `JoinResultExt`.
  joined: u32,
  /// Output tugas yang di-spawn melalui entri bebas.
  nested: u32,
  /// Output closure blocking yang di-offload.
  offloaded: u32,
  /// Jumlah detak reclaim yang diterima selama root future tidur.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Tugas yang di-spawn yield tiga kali sebelum menghasilkan nilai.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Entri bebas menunjuk ke konteks yang dimasuki oleh thread ini.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Closure blocking berjalan di luar core, dan hasilnya dilaporkan kembali melalui loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Satu detak per periode, disediakan oleh roda waktu 4 KB yang sama.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep inner melewati deadline, sehingga race timeout lebih dulu.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tugas yang dibatalkan melaporkan pembatalan, bukan nilai return.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Setelah clock simulasi melewati satu interval, hook 1 Hz terpicu.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tugas latar belakang parkir di sini; membuang executor akan membatalkannya.
    // Probe ditangkap oleh future, sehingga tugas yang belum di-poll tetap akan membuangnya.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Demo lengkap ada di `examples/exec_loop.rs`, dijalankan pada backend pengujian deterministik.

## Antarmuka

### Executor

`Executor<D, C = SystemClock>` di bawah `std` secara default mengikat ke clock sistem, menggabungkan satu konteks inti dengan satu driver; pada bare-metal `not(feature = "std")` tidak ada clock sistem, sehingga `Executor<D, C>` harus secara eksplisit menentukan tipe clock. Satu implementasi generik tunggal mendukung kedua konfigurasi build; urutan perulangan dan penutupan hanya ditulis sekali.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: masing-masing membangun dengan clock sistem (default atau tick yang ditentukan), clock milik driver itu sendiri, atau clock apa pun; `new` dan `with_tick_ns` hanya tersedia di bawah `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: mengambil driver, konteks inti, handle bangun perulangan, masuk ke konteks, atau mendapatkan gerbang tepi tidur `CoreState` dari inti tersebut.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: menurunkan tugas di grup default atau `SchedGroup` yang ditentukan, serta mengatur atau membaca alokasi grup penjadwal.
- `spawn_blocking`, `set_blocking_cfg`: mengirimkan closure blokir dan mengatur konfigurasinya sebelum pool dibuat; keduanya hanya ada di bawah `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: memasang atau membaca anggaran polling; `PollBudget` terbagi menjadi anggaran tugas kolaboratif dan anggaran busy-poll mode pengguna, `from_mode` memetakan `PollMode::BusyPoll` ke jendela spin yang tidak melebihi `MAX_BUSY_POLL_US` (50 µs), strategi penantian lainnya mempertahankan anggaran interupsi; `set_backoff_from_profile` menulis kedalaman spin dan pelepasan dari profil perangkat keras ke konfigurasi backoff global.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: menambahkan atau menghapus hook reiklaim 1 Hz atau callback bangun yang dipicu setelah penantian blokir kembali.
- `set_ui_wake`, `clear_ui_wake`: memasang atau mencopot `UiWakeBridge`, menggabungkan pemicuan event loop UI host saat bangun jarak jauh, dan secara otomatis memasang ulang latch tepi di awal setiap `poll_step`.
- `block_on`: menggerakkan root future. Setiap putaran pertama-ta mengosongkan tiket lintas-core, memajukan roda waktu dan detak reclaim, lalu menjalankan satu putaran anggaran kooperatif; jalur cepat single-core langsung masuk ke putaran berikutnya jika antrean lokal, tiket yang belum diproses, atau bangun root masih ada kerja; hanya ketika ketiganya kosong baru menunggu. Tanpa timer dan driver `has_dirty_reclaim()` false, `None` diberikan untuk blocking tak terbatas; selain itu menunggu terbatas berdasarkan deadline terdekat. Cek antrean lokal kosong hanya membaca penghitung panjang, tidak memindai ring siap. Putaran di mana roda waktu tidak memiliki deadline, tidak ada hook reclaim, dan driver tidak dirty, melewati pembacaan clock; pembacaan tetap di posisi pengajuan terakhir. Relative deadline dan detak periodik yang dipasang setelahnya terlebih dahulu memperbarui pembacaan tersebut dengan clock, lalu di-resolve menjadi waktu absolut. Re-entrant di dalam future yang digerakkan dirinya sendiri langsung menghasilkan error.
- `poll_step`: memajukan satu putaran anggaran lokal secara nonblokir, mengambil I/O secara ketat menggunakan `Duration::ZERO` tanpa memblokir thread pemanggil, dan mengembalikan `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` agar event loop UI host dapat menjadwalkan penjadwalan berikutnya.
- Mengimplementasikan `Clock` dan `LocalSpawn`; destructuring menutup sinyal, membatalkan tugas, menyatukan thread kerja, dan membebaskan driver dalam urutan tetap.

`SystemClock` menggunakan `Instant` sebagai asal, pembacaan dalam nanosecond monotonic, mengecualikan waktu sleep sistem, hanya tersedia di `std`. Di bare-metal, pemanggil menyediakan `Clock`-nya sendiri melalui `with_clock`.

### Konteks Core dan Tugas

`CoreContext` memegang antrean siap, tabel tugas aktif, timer wheel, kotak masuk tiket antarkore, dan pool blocking.

- `new`, `with_now_ns`: buat dari nol atau dari bacaan yang diberikan.
- `enter`: memasuki konteks hingga `CoreGuard` didestruksikan; `spawn` dan `spawn_in` menurunkan tugas dalam grup default atau grup yang ditentukan; `set_group_share` dan `group_share` membaca dan menulis alokasi grup.
- `drive_budget`, `drive_until_idle`, `drain_remote`: jalankan satu putaran anggaran kolaboratif, jalankan hingga idle, atau hanya proses tiket remote.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: memajukan dan menanyakan lini waktu; `next_deadline_ns` membaca cache yang diperbarui setiap kali pemasangan, pencabutan, dan pemajuan dilakukan; kueri itu sendiri tidak meminjam roda waktu.
- `next_slab_reclaim_ns`: detak 1 Hz berikutnya untuk pemulihan slot tugas yang menganggur, hanya dikembalikan jika ada blok cache; jika pembacaan telah mencapai `u64::MAX` dan penambahan satu detak lagi menyebabkan overflow, maka mengembalikan `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` hanya tersedia di bawah `std`.

Antrean siap digerakkan oleh `CoreContext::drive_budget` dan `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop`, dan `clear` merupakan detail tata letak internal crate. `drive_budget` mengembalikan `DriveStat { polled, has_more }`. `COOP_BUDGET` adalah anggaran kooperatif publik; kapasitas ring, batas pengambilan LIFO berturut-turut, serta bentuk tetap semuanya merupakan konstanta tata letak internal crate dan tidak dinamai untuk penggunaan eksternal.

- Titik masuk bebas: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` digunakan untuk menugaskan tugas serta menanyakan atau menyesuaikan bobot grup dalam konteks yang sedang dimasuki.
- Kolaborasi pelepasan dan perebutan: `yield_now` mengembalikan `YieldNow` untuk melepaskan giliran sekali dan menyerahkan penataan ulang ke sisi FIFO; `maybe_yield` mengembalikan `MaybeYield`, yang hanya melepaskan giliran saat jatah waktu habis; `need_preempt`, `preempt_slice_ns`, dan `set_preempt_slice_ns` membaca serta mengonfigurasi jatah waktu kolaboratif per inti (default `DEFAULT_PREEMPT_SLICE_NS`).
- Grup penjadwalan berbobot: `SchedGroup` (termasuk `DEFAULT`, `from_raw`, `as_u8`, `index`) mengidentifikasi nomor grup, dengan batas atas `MAX_SCHED_GROUP` dan bobot default `DEFAULT_SHARE`.
- Kombinator tanpa alokasi: `join`, `try_join`, `select`, dan `Either` melakukan polling konkuren atau adu kecepatan dengan jumlah operand tetap di tumpukan pemanggil.
- Handle tugas: `RawTask` menyediakan penjadwalan, pembatalan, pembangkitan, dan penyambungan tingkat tugas; `TaskSched` adalah kontrak penjadwalan yang dibawa tugas, `TaskHdr` adalah header tugas berukuran tetap 56 byte, dan `current_owner_id` mengembalikan nomor pemilik thread saat ini.

Tugas join yang menunggu `JoinHandle<T>` di-queue ke sisi FIFO melalui notifikasi penyelesaian, bukan slot bangun terbaru: tugas selevel yang baru selesai biasanya berakhir di putaran yang sama; menjalankan pihak join lebih dulu hanya membuatnya blocking lagi. `JoinHandle<T>` mengimplementasikan `Future<Output = ExecResult<T>>`; di `std` alias ini adalah `io::Result<T>`, di bare-metal menjadi `hio_trait::IoResult<T>` yang alokasi-independent; menyediakan `is_finished`, `cancel`, `detach`, dan `abort`. `JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked`, dan `unwrap_or_cancel` pada hasil, sehingga pembatalan dan panik dapat ditangani secara terpisah.

### Penjadwalan Waktu

`TimerWheel` adalah roda waktu bitmap empat tingkat; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, dan `next_deadline_ns` mencakup pemasangan, pembatalan, pemajuan, dan pengecekan. `SLOT_CNT` dan `WHEEL_SPAN` adalah konstanta tata letak internal crate; `NS_PER_TICK` adalah skala default publik, sedangkan `NS_PER_TICK_NZ` adalah bentuk `NonZeroU64` yang digunakan oleh konstruktor skala. `tick_ns` dan `span_ns` melaporkan skala waktu berjalan serta durasi maksimum yang dapat direpresentasikan. `WHEEL_SPAN` selalu dihitung dalam satuan tick (2²⁴ tick), sehingga `span_ns = WHEEL_SPAN × tick_ns`: dengan default 1 ms durasinya sekitar 4,7 jam; 250 µs sekitar 70 menit; 125 µs sekitar 35 menit.

`sleep` dan `sleep_until` mengembalikan `Sleep` yang menyertakan `TimerNode` secara internal, tanpa mengalokasikan memori; node diinisialisasi di tempat pada polling pertama, sehingga `Timeout` di mana future lapisan dalam sudah siap dan tidak pernah di-poll hanya menulis deskripsi batas waktu tanpa membangun node, dan `node` mengembalikan `None` sebelum polling pertamanya. `timeout` dan `timeout_at` mengembalikan `Timeout<F>`, dengan laporan timeout berupa `Elapsed`; `interval` mengembalikan `Interval`, dan `tick` maju secara berkala serta melompati ketukan yang menumpuk. `Deadline` menerima `Instant` (hanya `std`) atau pembacaan nanodetik. `TimerSlot` adalah slot timer yang dapat digunakan kembali, di mana `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm`, dan `poll_elapsed` dapat diulang secara in-place; pemasangan ulang ke batas waktu yang sama merupakan operasi kosong.

`now_ns`, `now_ms`, `try_now_ns`, dan `try_now_ms` membaca jam monoton konteks yang sedang dimasuki; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us`, dan `try_set_wall_clock_us` (hanya `std`) membaca serta menulis jam dinding Unix yang dikalibrasi secara inersial.

`register_reclaim`, `try_register_reclaim`, dan `unregister_reclaim` mengelola hook pemulihan 1 Hz saat memasuki konteks, dengan interval `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` melaporkan jumlah node yang terpicu dan jumlah hook yang dieksekusi dalam satu langkah maju. `ReclaimId` mencatat konteks pemilik serta kunci slot yang dilengkapi generasi, dan bersifat `!Send`; `ReclaimSlot` mengelola registrasi idempoten dan deregistrasi destruktor di dalam struktur inang menggunakan RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook`, dan `WakeHookId` mengelola callback berbiaya rendah yang dieksekusi segera setelah pemblokiran kernel kembali.

`WeakReclaim<T>` menurunkan `Rc<T>` menjadi referensi lemah lalu mendaftarkannya; beat reclaim tidak memperpanjang umur pemilik: setiap beat hanya mencoba upgrade sekali, jika pemilik sudah dilepas menjadi no-op, `is_alive` dan `has_reclaim` keduanya mengembalikan `false`, loop idle park secara tak terbatas. `new` membungkus pemilik, `is_alive` langsung memeriksa status hidup.

Setelah jam maju hingga `u64::MAX`, tidak ada ketukan berikutnya: kueri batas waktu pemulihan mengembalikan `None`, pemicuan juga ditangani sebagai tanpa batas waktu, sehingga perulangan tidak berputar kosong karena timeout nol, dan hook tidak dieksekusi berulang di setiap putaran.

### Pool Blocking

Kolam blok secara keseluruhan berada di bawah fitur `std`. `BlockingPool` hanya membuat thread worker pertama saat `spawn` pertama; thread yang menganggur melebihi `idle_timeout` keluar sendiri.

- `new(cfg)`, `with_wake(cfg, wake)`: membuat pool sesuai konfigurasi, yang kedua dilengkapi sumber wake loop.
- `spawn`: kirimkan closure dan kembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: amati penghitung atau tutup pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: batas default `DEFAULT_MAX_THREAD`, waktu menganggur default `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` adalah hook yang dieksekusi sekali oleh setiap thread pekerja sebelum tugas pertama, defaultnya tidak melakukan apa-apa; platform dapat menggunakannya untuk mengatur pengikatan inti hemat energi atau QoS latar belakang.
- `BlockingHandle` mengimplementasikan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; melepas handle berarti membatalkan tugas.
- `spawn_blocking`, `try_spawn_blocking`, dan `worker_stack_byte`: mengirimkan closure ke konteks yang sedang dimasuki, atau menghitung batas bawah tumpukan thread pekerja (minimal 8 MiB, sesuai `RUST_MIN_STACK`).

### Bangun Antarkore dan Error

- `WakeDrainQueue` dan `WakeReturn`: `WakeDrainQueue` adalah kotak masuk tiket di sisi thread pemilik, dan `set_remote_wake` memasang sumber pembangkitan berulang; `WakeReturn` adalah handle produsen yang diserahkan ke thread jarak jauh. Tiket lintas inti langsung masuk ke pointer kotak masuk yang tercatat pada tugas, tanpa melalui registri apa pun dan tanpa penguncian; kotak masuk digunakan kembali berdasarkan generasi, dan tiket dengan generasi yang tidak cocok dikembalikan begitu saja ke pengirim. Saat konteks dihancurkan, tiket kembali ke pool penggunaan ulang dalam proses.
- `CoreState` dan `TaskWakeRef`: `CoreState` mengenkapsulasi gerbang tepi tidur lintas thread dan mengekspos empat konstanta status: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`, dan `CORE_PENDING`; `TaskWakeRef` adalah handle pembangkitan langsung non-atomik berukuran 8 byte, di mana konstruksi, pembangkitan, dan pelepasan di thread pemilik semuanya bersifat non-atomik.
- `UiWakeBridge`: menggabungkan sinyal pembangkitan lintas thread di sekitar `UiWakeAdapter` platform, serta menyediakan `new`, `adapter`, `is_armed`, dan `rearm_latch`.
- `BareCoreTlsSlot` dan `register_bare_tls_hook`: hanya tersedia saat `not(feature = "std")`, digunakan untuk merilis slot statis per inti dan callback pada platform bare-metal.
- `ExecError`：membedakan pembatalan tugas, kepanikan tugas, ketiadaan eksekutor, dan eksekutor yang sudah ditutup; di bawah `std` diubah menjadi `std::io::Error`, sedangkan di bare-metal diubah menjadi `hio_trait::IoError`, dengan alasan spesifik dikodekan ke dalam bidang kode sistem asli, sehingga `JoinResultExt` masih dapat membedakan antara pembatalan dan kepanikan. `TaskWakeRef` mempertahankan pegangan atomik berukuran 8 byte, `TaskHdr` mempertahankan ukuran 56 byte; keduanya dipastikan ukurannya melalui `assert_size!` pada saat kompilasi.

## Rincian Evaluasi Performa

${ ./bench/detail.md }
