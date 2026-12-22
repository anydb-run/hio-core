# hio_exec

Teres penjadwalan teras tunggal hio. Satu helai sistem operasi mendominasi satu teres eksekusi; tugas, barisan sedia, roda masa dan kolam blokir semua dimiliki oleh helai tersebut; laluan panas penjadwalan tidak berkunci dan tidak menghantar arahan atomik。

Ia menyediakan tiga perkara ke lapisan atas: mencipta dan mengaktifkan tugas, mengaktifkan tugas mengikut garis masa tamat, dan menyerahkan panggilan blok kepada thread di luar teras. Peristiwa siap dihantar oleh pemandu pihak pemanggil, justeru teras yang sama boleh dijalankan pada pemandu platform sebenar mahupun pada backend ujian penentuanan bermemori tulen.

## Ujian Prestasi

${ ./bench.md }

## Ciri-ciri Inti

- Pengiraan rujukan berbias: Kepala tugas 56 bait menggunakan pengiraan biasa pada thread pemilikan; hanya pengaktif yang diklon silang-teras yang menggunakan pengiraan jauh. Pengaktifan tempatan, klon, dan pelepasan kesemuanya merupakan baca-tulis biasa.
- Slot tugas berhalaman: lima kelas saiz 128 hingga 2048 bait dijemput 16 bait, dibelahkan daripada halaman 16 KiB; setiap teres mengekang blok kosong dalam kumpul; laluan panas terbitan dan siap tidak menghantar arahan atomik, alamat tidak berubah sepanjang tempoh hidup tugas; apabila semua blok halaman penuh dikembalikan, halaman diserahkan terus kepada pembagi global; kelas saiz yang tidak digunakan selama satu denyut 1 Hz berturut juga mengemparkan blok kumpul balik ke halaman, teres kosong dengan itu tidak memegang memori untuk masa lama。Fujur yang memerlukan penjajaran melebihi 16 bait kembali kepada pembahagian tumbuk berasingan。
- Pengaktifan akar sifar atomik: pengaktif futur akar `block_on` meletakkan kiraan rujukan dan bit pengaktif dalam unit biasa helai pemilik; pengaktifan tempatan, klon dan pelepasan tidak menghantar arahan atomik; hanya pengaktif yang diklon ke helai lain naik ke rujukan kuat dan meneruskan ke gelung melalui medan atomik。Pengaktifan rentas teres dihantar melalui satu slot hook tanpa kunci, tidak lagi mengunci untuk setiap pengaktifan; semasa isyarat penutupan, tunggu dahulu isyarat rentas teres yang sedang berjalan untuk keluar, kemudian tukar rujukan tempatan yang masih ada kepada kiraan rujukan kuat; pengaktif lewat ditarik balik oleh helai terakhir yang melepaskannya。
- Gelung masuk sekali: eksekutor hanya masuk konteks sekali setiap pusingan; tiket pengaktifan, kemajuan masa dan penggerak tugas memakai semula keadaan masuk yang sama; pusingan tanpa penentu mengumpula balik jam secara malas mengikut denyut 64 pusingan; gelung kosong atau tempatan sepenuhnya tidak lagi memanggil jam setiap pusingan。
- Pendakian adaptif didorong pengaktifan jarak jauh: hanya apabila tiket benar-benar mengalir balik rentas teres, atau futur akar memerhati pengaktifan jarak jauh, bajet berhenti dibuang semula kepada `SHORT_SPIN_CNT`; setiap putaran pendakian yang tidak menunggu kerja akan dipangkah separuh。Gelung I/O teres tunggal sahanya dengan itu sifar pendakian sebelum menunggu teras, dan semasa letusan pengeluar jarak jauh, dapat menangkap pengaktifan seterusnya yang menyusul。
- Tugas tidak memegang rujukan: tugas yang diterbitkan melalui konteks teres hanya merekodkan nombor konteks, penunjuk peti masuk dan janaan; penjanaan dan pelepasan masing-masing menjimatkan satu kiraan rujukan; tiket rentas teres terus ke peti masuk tersebut, tidak lagi mengimbas registri global。Peti masuk dipulihkan mengikut janaan; tiket tamat tarikh dikembalikan kepada penghantar, maka pengaktif lewat tidak akan menulis ke konteks baharu。
- Barisan antrean sedia tanpa alokasi: Gelung tetap 2 KB sentiasa mendiami sandaran L1, disertai satu slot pengaktifan terkini dan satu senarai rentai limpahan invusif yang memperkualisi medan kepala tugas; apabila puncak berlalu, barisan kembali kepada penggunaan tetap.
- Pemasaan masa tetap: roda masa peta bit empat peringkat, 64 slot, menggunakan jumlah 4 KB. Tarikh akhir seterusnya dikira sekali gus melalui putaran peta bit dan pengiraan sifar hujung, dengan semua slot kosong dilangkau; disediakan juga `TimerSlot` berasingan yang boleh dipasang semula dan dibatalkan di tempat. `with_tick_ns` boleh mengubah skala kepada 250 µs atau 500 µs; susun atur 64 slot empat peringkat dan penggunaan 4 KB tidak berubah, tempoh yang boleh diwakili oleh satu pusingan penuh memendek mengikut skala. Tarikh akhir subskala menggunakan laluan pantas nanosaat yang tepat; selagi belum tiba masanya, senarai berantai tidak diubah. Apabila bersambung merentasi peringkat, keseluruhan senarai berantai yang tamat tempoh diagihkan semula secara pukal, manakala urutan FIFO dikekalkan dalam slot yang sama. Pembatalan pukal hanya melakukan pengiraan semula sekali selepas mengalih keluar nilai minimum semasa, bagi mengelakkan pengimbasan semula satu persatu.
- Jam dinding lengai dan cangkuk selepas kebangkitan: `now_ns` / `now_ms` membaca jam monotonik yang dikumpulkan oleh pelaksana bagi setiap pusingan; `wall_clock_us` / `wall_clock_ms` menggunakan penentukuran lengai untuk mengelakkan panggilan sistem `clock_gettime` yang kerap; `register_wake_hook` membenarkan kumpulan sambungan atau mesin keadaan mendaftar panggilan balik berkos rendah selepas kembali daripada kebangkitan kernel, mengikut generasi.
- Penjadualan kumpulan berpemberat: kumpulan penjadualan pembantu memilih berdasarkan masa operasi maya berskala minimum. Penukaran kuota kini menggunakan songsangan tetap yang telah diprakira; satu pendaraban-penambahan dan satu anjakan kanan sudah cukup untuk mengebil, tanpa lagi pembahagian integer. Setiap pertanyaan mengebil berdasarkan perbezaan jam dinding; pengebilan sekali dihadkan oleh hirisan kolaboratif, dan masa yang diambil alih oleh sistem operasi daripada bebenang teras tidak dicatatkan ke dalam kumpulan yang diambil alih. Sekatan sebenar dalam `poll` juga hanya dicatatkan sebagai satu hirisan, kerana ia telah menguasai keseluruhan teras dan tugas yang disekat sepatutnya diserahkan kepada kumpulan sekatan. Teras yang tidak pernah menggunakan kumpulan pembantu akan melangkau sepenuhnya penetapan semula masa lengang.
- Pemulihan memori kosong: hook pemulihan 1 Hz maju mengikut gelung; jadual slot, kolam penimbal atau pemandu boleh memulakan memori fizikal kosong, tanpa tugas penentuaan khusus; hook disimpan dalam jadual slot padat berjana; nyahdaftar dan semakan aktif kedua-duanya masa pemalar; rakaman denyut menggunakan semula penimbal yang sama; semasa operasi stabil, tidak membahagikan lagi; kelas saiz kosong dalam jadual slot tugas juga digantung pada denyut ini; dan hanya apabila ada blok kumpul yang benar-benar wujud, masa pemulihan seterusnya dimasukkan ke dalam had berhenti。
- Kolam blokir mulakan malas: helai kerja hanya dicipta apabila tugas blokir pertama; helai keluar sendiri selepas tamat masa kosong; teras yang tidak menggunakan keupayaan blokir tidak meninggalkan helai; keputusan dikembalikan melalui laluan nilai tunggal tanpa kunci; pihak menunggu tidak berkunci semasa mengimbas; pembatalan dan penutupan kolam kedua-duanya ditukarkan kepada ralat yang jelas。
- Penutupan berurutan: Pelaksana dahulu menutup pengaktifan akar, kemudian membatalkan tugas aktif, mengosongkan roda pemasa, menyatukan thread pekerja, dan akhirnya membebaskan pemandu; pengaktifan lewat hanya akan mengenai isyarat yang telah ditutup.
- Laluan berganda `no_std` + `alloc`: ciri `std` lalai menyediakan jam sistem, kolam helai blokir dan penukaran ralat pustaka standard; selepas ciri lalai dimatikan, teras penjadwalan, roda masa dan peti masuk tiket dikompilasi sepenuhnya; keadaan tempatan ditampung oleh antara muka slot bersepadu; platform bare boleh menggunakan `register_bare_tls_hook` untuk mendaftar panggilan balik "nombor teres semasa + penunjuk slot per-teras"; apabila tidak didaftarkan, kembali ke slot statik terbina teres 0。

## Susun Atur Fail

- `src/lib.rs`: Gambaran keseluruhan peringkat pakej dan eksport antara muka awam.
- `src/task/`: Kepala tugas, kiraan rujukan bias, mesin keadaan dan pemegang tugas mentah.
- `src/slab.rs`: Cache slot tugas mengikut kelas saiz bagi setiap teras, pembahagian halaman 16 KiB dan pemulihan peringkat halaman.
- `src/tls.rs`: Slot seragam bagi keadaan setempat teras, keadaan setempat bebenang hos dan panggilan balik slot mod mentah.
- `src/cold_mutex.rs`: Eksklusi laluan sejuk: `Mutex` hos atau kunci putaran satu bait mod mentah.
- `src/portable.rs`: Penumpuan panik, penamatan akibat limpahan kiraan rujukan dan undur pelepasan giliran.
- `src/waker.rs`: Jadual kebangkitan dwilaluan, peminjam alat kebangkitan dan peti masuk tiket rentas teras.
- `src/queue/`: Gelanggang sedia, senarai berantai limpahan, bajet kolaboratif dan konteks teras.
- `src/sched/`: Pemutihan kepingan masa, rampasan kerjasama dan baris adil berpemberat (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Roda masa, primitif tidur dan tamat masa, pemasa berkala, `TimerSlot` yang boleh dipasang semula di tempat, cangkuk pemulihan 1 Hz (`ReclaimSlot`) dan cangkuk selepas kebangkitan.
- `src/blocking.rs`: Kumpulan bebenang sekatan yang dicipta mengikut keperluan dan keluar apabila lengang (hanya `std`).
- `src/blocking_job.rs`: Unit penghapusan jenis tugas menyekat, slot nilai tunggal untuk hasil dan `BlockingHandle` (hanya `std`).
- `src/stack.rs`: Pengiraan had bawah timbunan bebenang kerja (`worker_stack_byte`, hanya `std`).
- `src/exec/`: Gelung pelaksana, jam sistem dan urutan penutupan.
- `src/step.rs`: Jambatan pacuan langkah tunggal tanpa menyekat untuk gelung acara hos (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` dengan gettingan pinggir tidur teras tiga keadaan dan pemegang kebangkitan sambungan langsung tanpa atom `TaskWakeRef`.
- `src/ui_wake.rs`: Jambatan kebangkitan UI hos yang menggabungkan pinggir rentas bebenang, `UiWakeBridge`.
- `src/join.rs`: Pemegang sambungan tugas dan peluasan hasil.
- `src/comb.rs`: `join`, `try_join`, `select` dan `Either` tanpa alokasi.
- `src/error.rs`: Punca kegagalan tugas.
- `examples/exec_loop.rs`: Demonstrasi lengkap: tugas terbitan, pelepasan giliran, pemasaan, sekatan dan pembersihan semasa penutupan.

## Penggunaan dan Antara Muka

```rust
//! Menggerakkan satu `Executor` di atas backend mock deterministik: terbitkan tugas,
//! kolaborasi pelepasan, tunggu `sleep`, `interval` dan `timeout`, muat turun satu
//! penutup blokir, gantung hook pemulihan 1 Hz, dan tunjukkan apabila eksekutor
//! dilepaskan, tugas latar belakang dibatalkan。

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Mengira bilangan denyut pemulihan yang diterima。
struct TickHook {
  /// Bilangan denyut yang diterima。
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setkan satu tanda apabila futur yang memilikinya dibuang。
struct DropProbe {
  /// Tanda dikongsi dengan helai utama。
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nilai yang dikumpulkan untuk demonstrasi。
struct Summary {
  /// Output tugas terbitan, dibaca melalui `JoinResultExt`。
  joined: u32,
  /// Output tugas diterbitkan melalui pintu bebas。
  nested: u32,
  /// Output penutup blokir yang dimuat turun。
  offloaded: u32,
  /// Bilangan denyut pemulihan yang diterima semasa tidur futur akar。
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
    // Tugas terbitan melepas tiga kali sebelum menghasilkan nilai。
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Pintu bebas menunjuk ke konteks yang dimasuki oleh helai ini。
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Penutup blokir berjalan di luar teras, dan melaporkan hasil melalui gelung。
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Satu denyut setiap kitaran, disediakan oleh roda masa 4 KB yang sama。
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep dalaman melebihi tamat masa, maka perlumbaan tamat lebih dahulu。
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tugas yang dibatalkan melaporkan pembatalan, bukan nilai pulangan。
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Setelah jam simulasi melepasi satu selang, hook 1 Hz dipicu。
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tugas latar belakang berhenti di sini; eksekutor yang dibuang akan membatalkannya。
    // Probes ditangkap oleh futur, maka tugas yang tidak dikimaskan masih akan membuangnya。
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

Demonstrasi penuh boleh dirujuk dalam `examples/exec_loop.rs`, dijalankan pada backend ujian penentuanan.

## Antara Muka

### Pelaksana

`Executor<D, C = SystemClock>` secara lalai terikat pada jam sistem dalam `std`, menggabungkan satu konteks teras dengan satu pemacu; dalam mod tanpa OS `not(feature = "std")` tiada jam sistem, jadi `Executor<D, C>` mesti menyatakan jenis jam secara eksplisit. Satu pelaksanaan generik tunggal menyokong kedua-dua binaan; urutan gelung dan penutupan hanya ditulis sekali.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Membina masing-masing dengan jam sistem (lalai atau skala denyut yang ditentukan), jam pemacu itu sendiri atau jam sebarang; `new` dan `with_tick_ns` hanya tersedia dalam `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Mengambil pemacu, konteks teras, pemegang kebangkitan gelung, memasuki konteks, atau mendapatkan gettingan pinggir tidur `CoreState` bagi teras tersebut.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Menjana tugas dalam kumpulan lalai atau `SchedGroup` yang ditentukan, serta menetapkan atau membaca perkongsian kumpulan penjadualan.
- `spawn_blocking`, `set_blocking_cfg`: Menghantar penutupan menyekat dan menetapkan konfigurasinya sebelum kolam dicipta; kedua-duanya hanya wujud dalam `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Memasang atau membaca bajet polling; `PollBudget` dibahagikan kepada bajet tugasan kolaboratif dan bajet polling sibuk mod pengguna, `from_mode` memetakan `PollMode::BusyPoll` kepada tetingkap putaran yang tidak melebihi `MAX_BUSY_POLL_US` (50 µs), manakala strategi penantian lain mengekalkan bajet gangguan; `set_backoff_from_profile` menulis kedalaman putaran dan pelepasan profil perkakasan ke konfigurasi pengunduran global.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Menambah atau membuang cangkuk pemuliharaan 1 Hz atau pemanggilan balik kebangkitan yang dicetuskan selepas penantian penyekat kembali.
- `set_ui_wake`, `clear_ui_wake`: Memasang atau menyahpasang `UiWakeBridge`, menggabungkan pencetus gelung peristiwa UI hos semasa kebangkitan jauh, dan memasang semula latch pinggir secara automatik pada permulaan setiap `poll_step`.
- `block_on`: menggerakkan futur akar。Setiap pusingan, kosongkan dahulu tiket rentas teres, majukan roda masa dan denyut pemulihan, jalankan satu pusingan bajet kolaborasi; laluan pantas teres tunggal masuk terus ke pusingan berikutnya apabila barisan tempatan, tiket belum diproses atau pengaktifan akar masih ada kerja; hanya apabila ketiganya kosong barulah tunggu。Tanpa penentu dan `has_dirty_reclaim()` pemandu palsu, hantar `None` untuk blokir tak terhingga; jika tidak, tunggu terhad mengikut tamat masa terdekat。Keputusan barisan tempatan kosong hanya membaca kiraan panjang, tidak mengimbas cincin sedia。Pusingan di mana roda masa tiada tamat masa, tiada hook pemulihan dan pemandu bersih, melangkau bacaan jam; bacaan berhenti pada lokasi kemajuan terakhir; tamat masa relatif dan denyut kitaran yang digantung kemudian menggunakan jam untuk membaiki bacaan ini, kemudian diurai kepada masa mutlak。Masuk semula ke dalam futur yang dipandu sendiri akan terus memberi ralat。
- `poll_step`: Memajukan satu pusingan bajet tempatan secara tidak menyekat, mengumpul I/O menggunakan `Duration::ZERO` secara tegas tanpa menyekat bebenang pemanggil, dan mengembalikan `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` untuk gelung peristiwa UI hos menjadualkan penjadwalan seterusnya.
- Mewujudkan `Clock` dan `LocalSpawn`; pemusnahan mengikut urutan tetap: tutup isyarat, batalkan tugas, satukan thread pekerja, dan bebaskan pemandu.

`SystemClock` menggunakan `Instant` sebagai titik asal, bacaan dalam nanometer monotonik, mengecualikan masa tidur sistem, hanya disediakan di bawah `std`。Di bare, pihak panggil menghantar `Clock` sendiri melalui `with_clock`。

### Konteks Teras dan Tugas

`CoreContext` memegang barisan antrean sedia, jadual tugas aktif, roda pemasa, peti masuk tiket silang-teras, dan kolam blok.

- `new`, `with_now_ns`: mencipta daripada sifar atau bacaan yang diberi.
- `enter`: Memasuki konteks sehingga `CoreGuard` dimusnahkan; `spawn` dan `spawn_in` menerbitkan tugasan dalam kumpulan lalai atau kumpulan yang ditentukan; `set_group_share` dan `group_share` membaca atau menulis bahagian kumpulan.
- `drive_budget`, `drive_until_idle`, `drain_remote`: melaksanakan satu pusingan bajet kerjasama, berjalan sehingga menganggur, atau hanya memproses tiket jauh.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Memajukan dan menyemak garis masa; `next_deadline_ns` membaca cache yang dikemas kini semasa setiap pemasangan, pembatalan, dan pemajuan, dan pertanyaan itu sendiri tidak meminjam roda masa.
- `next_slab_reclaim_ns`: Denyut 1 Hz seterusnya untuk pemuliharaan slot tugasan yang terbiar, hanya dikembalikan jika terdapat blok cache; apabila bacaan telah mencapai `u64::MAX` dan satu denyut tambahan menyebabkan limpahan, ia mengembalikan `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` hanya wujud di bawah `std`.

Barisan sedia dipacu oleh `CoreContext::drive_budget` dan `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` dan `clear` merupakan butiran susun atur dalaman crate. `drive_budget` mengembalikan `DriveStat { polled, has_more }`. `COOP_BUDGET` ialah bajet kolaboratif awam; kapasiti gelanggang, had pengambilan berterusan LIFO dan bentuk tetap semuanya merupakan pemalar susun atur dalaman crate, yang tidak dinamakan oleh bahagian luar.

- Titik masuk bebas: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` digunakan untuk mengagihkan tugasan serta menyemak atau melaraskan pemberat kumpulan bagi konteks yang sedang dimasuki.
- Pelepasan dan rampasan kolaboratif: `yield_now` mengembalikan `YieldNow` untuk melepaskan giliran sekali dan menyerahkan penyusunan semula kepada hujung FIFO; `maybe_yield` mengembalikan `MaybeYield`, hanya melepaskan giliran apabila kepingan masa habis; `need_preempt`, `preempt_slice_ns` dan `set_preempt_slice_ns` membaca serta mengkonfigurasi kepingan masa kolaboratif bagi setiap teras (lalai `DEFAULT_PREEMPT_SLICE_NS`).
- Kumpulan penjadualan berpemberat: `SchedGroup` (termasuk `DEFAULT`, `from_raw`, `as_u8`, `index`) mengenal pasti nombor kumpulan, dengan had atas `MAX_SCHED_GROUP`, dan pemberat lalai `DEFAULT_SHARE`.
- Kombinator tanpa peruntukan: `join`, `try_join`, `select` dan `Either` melakukan pertanyaan serentak atau perlumbaan dengan bilangan operand tetap pada timbunan pemanggil.
- Pemegang tugas: `RawTask` menyediakan penjadualan, pembatalan, kebangkitan dan penyambungan peringkat tugas; `TaskSched` ialah kontrak penjadual yang dibawa oleh tugas, `TaskHdr` ialah pengepala tugas tetap 56 bait, dan `current_owner_id` mengembalikan nombor pemilik bagi bebenang semasa.

Tugas penyatuan yang menunggu `JoinHandle<T>` disusun ke hujung FIFO oleh pemberitahuan siap, bukan slot pengaktifan terbaru: tugas seperingkat yang baru siap biasanya tamat dalam pusingan yang sama; menjalankan penyatu dahulu hanya akan membuatnya blokir sekali lagi。`JoinHandle<T>` melaksanakan `Future<Output = ExecResult<T>>`; di `std`, alias ini ialah `io::Result<T>`; di bare, `hio_trait::IoResult<T>` yang tidak bergantung pada pembahagian; menyediakan `is_finished`, `cancel`, `detach` dan `abort`。`JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked` dan `unwrap_or_cancel` pada hasil, membolehkan pembatalan dan panic dibezakan。

### Penjadualan

`TimerWheel` ialah roda masa peta bit empat peringkat; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` dan `next_deadline_ns` meliputi pemasangan, pembatalan, kemajuan dan pertanyaan; `SLOT_CNT` dan `WHEEL_SPAN` ialah pemalar susun atur dalaman crate, `NS_PER_TICK` ialah skala lalai awam, manakala `NS_PER_TICK_NZ` ialah bentuk `NonZeroU64` yang digunakan oleh pembina skala; `tick_ns` dan `span_ns` melaporkan skala masa operasi dan tempoh maksimum yang boleh diwakili. `WHEEL_SPAN` sentiasa dikira mengikut skala (2²⁴ denyutan), justeru `span_ns = WHEEL_SPAN × tick_ns`: secara lalai, 1 ms bersamaan kira-kira 4.7 jam, 250 µs kira-kira 70 minit, dan 125 µs kira-kira 35 minit.

`sleep` dan `sleep_until` mengembalikan `Sleep` yang mengandungi `TimerNode` terbina dalam tanpa memperuntukkan memori; nod dimulakan di tempat semasa pertanyaan pertama, justeru future lapisan dalam sudah sedia; `Timeout` yang tidak pernah ditanya hanya menulis penerangan had masa tamat dan tidak membina nod, manakala `node` mengembalikan `None` sebelum pertanyaan pertamanya. `timeout` dan `timeout_at` mengembalikan `Timeout<F>`, dengan laporan masa tamat `Elapsed`; `interval` mengembalikan `Interval`, dan `tick` maju mengikut tempoh serta melangkau denyutan yang tertunggak. `Deadline` menerima `Instant` (hanya `std`) atau bacaan nanosaat. `TimerSlot` ialah slot penjadual semula yang boleh digunakan berulang kali secara setempat melalui `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` dan `poll_elapsed`; memasang semula pada had masa tamat yang sama merupakan operasi kosong.

`now_ns`, `now_ms`, `try_now_ns` dan `try_now_ms` membaca jam monotonik semasa memasuki konteks; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` dan `try_set_wall_clock_us` (hanya `std`) membaca dan menulis jam dinding Unix yang ditentukur secara malas.

`register_reclaim`, `try_register_reclaim` dan `unregister_reclaim` menguruskan cangkuk pemulihan 1 Hz semasa memasuki konteks, dengan tempoh `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` melaporkan bilangan nod yang dicetuskan dan bilangan cangkuk yang dilaksanakan dalam satu langkah kemajuan. `ReclaimId` merekodkan konteks pemilik serta kunci slot dengan generasi, dan bersifat `!Send`; `ReclaimSlot` menguruskan pendaftaran idempoten dan penyahdaftaran pemusnahan dalam struktur hos melalui RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` dan `WakeHookId` menguruskan panggilan balik berkos rendah yang dilaksanakan sejurus selepas teras kembali daripada keadaan terhalang.

`WeakReclaim<T>` didaftarkan selepas menurunkan `Rc<T>` kepada rujukan lemah; rentak pengambilan semula tidak memanjangkan jangka hayat pemilik: setiap rentak hanya mencuba menaik taraf sekali, apabila pemilik telah dibebaskan ia menjadi operasi kosong, `is_alive` dan `has_reclaim` kedua-duanya mengembalikan `false`, dan gelung melahu seterusnya digantung tanpa had berdasarkan keadaan ini。`new` membungkus pemilik, manakala `is_alive` menyemak secara langsung sama ada ia masih hidup。

Selepas jam dipajukan ke `u64::MAX`, tiada denyutan seterusnya: pertanyaan had masa kutipan balik memulangkan `None`, pencetusan juga diproses sebagai tiada had masa, gelung tidak akan berputar kosong tanpa masa luput, dan cangkuk tidak akan dilaksanakan berulang kali setiap pusingan.

### Kolam Blok

Kolam blokir sepenuhnya di bawah ciri `std`。`BlockingPool` hanya mencipta helai kerja pertama pada `spawn` pertama; helai yang kosong melebihi `idle_timeout` keluar sendiri。

- `new(cfg)`, `with_wake(cfg, wake)`: mencipta kolam mengikut konfigurasi, yang kedua turut dilengkapi dengan sumber pengaktifan gelung。
- `spawn`: menghantar closure dan mengembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: memerhati kiraan atau menutup kolam.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: had lalai ialah `DEFAULT_MAX_THREAD`, masa lengang lalai ialah `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` ialah cangkuk yang dilaksanakan sekali bagi setiap bebenang pekerja sebelum tugas pertama, secara lalai tiada tindakan, dan platform boleh menggunakannya untuk menetapkan pengikatan teras kecekapan tenaga atau QoS latar belakang.
- `BlockingHandle` mewujudkan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; membuang pemegang membatalkan tugas.
- `spawn_blocking`, `try_spawn_blocking` dan `worker_stack_byte`: menyerahkan penutupan ke konteks yang sedang dimasuki, atau mengira had bawah saiz timbunan bebenang pekerja (sekurang-kurangnya 8 MiB, selaras dengan `RUST_MIN_STACK`).

### Pengaktifan Silang-Teras dan Ralat

- `WakeDrainQueue` dan `WakeReturn`: `WakeDrainQueue` ialah peti masuk tiket di pihak bebenang pemilik, `set_remote_wake` memasang sumber kebangkitan gelung; `WakeReturn` ialah pemegang pengeluar yang diserahkan kepada bebenang jauh. Tiket rentas teras terus diletakkan pada penunjuk peti masuk dalam rekod tugas, tanpa melalui sebarang daftar atau menggunakan kunci; peti masuk digunakan semula mengikut generasi, tiket yang generasinya tidak sepadan dipulangkan terus kepada pengirim, dan apabila konteks dimusnahkan, ia kembali ke kolam penggunaan semula dalam proses.
- `CoreState` dan `TaskWakeRef`: `CoreState` membungkus get laluan tepi tidur rentas bebenang dan mengeksport empat pemalar keadaan: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` dan `CORE_PENDING`; `TaskWakeRef` ialah pemegang kebangkitan terus tanpa atomik bersaiz 8 bait, yang dibina, dibangkitkan dan dilepaskan secara tanpa atomik pada bebenang pemilik.
- `UiWakeBridge`: menggabungkan isyarat kebangkitan rentas bebenang di sekeliling `UiWakeAdapter` platform, dan menyediakan `new`, `adapter`, `is_armed` serta `rearm_latch`.
- `BareCoreTlsSlot` dan `register_bare_tls_hook`: hanya disediakan apabila `not(feature = "std")`, digunakan untuk menerbitkan slot statik dan panggilan balik bagi setiap teras pada platform bare-metal.
- `ExecError`：membezakan pembatalan tugasan, panik tugasan, ketiadaan pelaksana dan pelaksana yang telah ditutup; di bawah `std`, ia ditukar kepada `std::io::Error`, manakala pada mesin tulen ia ditukar kepada `hio_trait::IoError`, dengan sebab khusus dikodkan dalam medan kod sistem asal, justeru `JoinResultExt` masih boleh membezakan antara pembatalan dan panik. `TaskWakeRef` mengekalkan pemegang atomik 8 bait sifar, `TaskHdr` mengekalkan 56 bait, kedua-duanya ditetapkan oleh `assert_size!` pada masa kompilasi.

## Perincian Ujian Prestasi

${ ./bench/detail.md }
