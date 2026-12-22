# hio_chan

Perpustakaan kanal hio: satu set inti antrean bebas-unci yang sama menyediakan endpoint pemblokir dan endpoint asinkron.

Jenis statis ditetapkan saat pembuatan kanal; endpoint dapat diubah arah secara zero-copy. Node tunggu untuk suspend dan wake terikat pada future atau frame stack pemanggil; operasi kirim-terima rutin tidak mengalokasikan memori heap.

## Evaluasi Kinerja

${ ./bench.md }

## Karakteristik Inti

- Node tunggu terikat-stack: `SingleWait` ter-inline di inti kanal, `WaitNode` langsung menjadi field dari `RecvFut` dan `SendFut`; suspend asinkron dan suspend pemblokir berbagi satu set mesin keadaan yang sama; jalur tunggu tidak melakukan boxing.
- Jenis statis: `spsc`, `mpsc`, `mpmc` dipilih pada saat kompilasi untuk implementasi antrean, kardinalitas produksi dan konsumsi, serta register tunggu; `Single` dan `Multi` menandai apakah handle dapat diklon dan dibagikan lintas-thread.
- Endpoint pemblokir dan asinkron saling terkoneksi: empat kombinasi konstruksi mencakup kirim-terima pemblokir, kirim-terima asinkron, dan kirim-terima campuran; `into_async` dan `into_blocking` memindahkan kepemilikan inti secara langsung tanpa menyalin data.
- Kanal sekali-pakai dengan satu kali baca-tulis atomik: `oneshot` menggunakan flag keluar masing-masing pengirim dan penerima untuk menentukan kepemilikan inti; putaran yang selesai tidak memiliki operasi atomik di sisi penerima; `OneshotPool` memakai ulang inti untuk menghindari alokasi berulang.
- Broadcast penutupan: `NullQueue` tidak membawa pesan, hanya mem-broadcast bahwa semua pengirim telah ditutup; `CloseHandle` dapat diklon; penerima di-bangun saat handle terakhir dilepaskan atau `close` eksplisit dipanggil.
- Grup tunggu ringkas: `WaitGroup` mem-paket bit tunggu, jumlah guard, dan penghitung pemilik ke dalam satu kata atomik 64 bit; `guard` dan destruksi guard masing-masing melakukan satu pembaruan atomik; `InlineWaitGroup` dapat di-embed langsung.
- Primitif perutean: `Select` menggunakan bitmap untuk mencatat peristiwa kedatangan hingga 64 kanal; setelah batas itu terlampaui, kata overflow dipasang sesuai kebutuhan, dengan dukungan penantian blocking dan asinkron. Saat slot aktif bertipe sama, pemindaian satu putaran penuh diselesaikan dalam fungsi termonomorfisasi. `TypedSelect` mematok tipe ujung penerima dalam tanda tangan, saat runtime menggunakan perutean round-robin yang sama dengan `Select`, dan hanya memakai parameter tipe untuk menolak ujung penerima heterogen pada waktu kompilasi; `Multiplex` menguras kanal homogen sesuai bobot setiap kanal.
- Kanal sama-thread: `*_local_async` mengembalikan endpoint `!Send`; kompilator menjamin kedua ujung tetap di thread yang sama; inti karenanya mematikan seluruh pagar wake-up lintas-cores.
- Pilih protokol wake-up berdasarkan platform dan kapasitas: saat membangun endpoint lintas thread, protokol ditentukan oleh `barrier::light_barrier_free()` dan kapasitas. Linux mendaftarkan `membarrier` untuk akselerasi; di Windows, endpoint berkapasitas besar dan tanpa batas menggunakan protokol asimetris "hot path zero hardware fence + satu kali refresh tingkat proses saat idle". Kapasitas kecil (`cap <= ASYNC_SC_MAX_BOUND`, 256) dan platform lainnya tetap menggunakan SC simetris, lihat `shared::async_sc_bounded`.
- Integrasi runtime opsional: setelah `rt` diaktifkan, wake-up sama-core menggunakan antrean LIFO nol-atomik; timeout memuat ulang roda penjadwal 4KB; hook 1Hz mengumpulkan kembali blok idle dari antrean bersegmen.

## Gerbang Fitur

- Konfigurasi default (tanpa fitur): channel, endpoint blocking dan asynchronous, router, wait group, channel one-shot, dan broadcast penutupan.
- `rt` (bukan default): memperkenalkan [hio_exec](https://docs.rs/hio_exec); menambahkan `send_timeout` dan `recv_timeout` pada endpoint asynchronous, serta `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare`, dan gerbang wake-up UI.
- `spin-stats` (bukan default): penghitung selector per-thread (`spin_stat::Stats`, `take`, dan `record_*`) serta meneruskan `hio_queue/spin-stats`; router mencatat jumlah deteksi slot per-thread; saat dinonaktifkan, overhead penghitungan menjadi nol.

Modul `rt` itu sendiri berstatus `pub(crate)` dan tidak diekspos ke luar; setelah diaktifkan, hanya `TrimSpare` yang dieksport melalui akar crate, sedangkan UI wake gate dieksport melalui modul `ui_wake` dan `ChanUiGate`.

Endpoint asinkron tidak bergantung pada `rt`: `send`, `recv` menghasilkan future tanpa boxing; `send_with_timer`, `recv_with_timer` menerima future penjadwalan apa pun.

## Tata Letak File

- `src/lib.rs`: deklaras modul, re-export tipe endpoint dan error, serta trait terpadu `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipe error operasi kanal dan timeout.
- `src/block_tx.rs`: ujung kirim pemblokir `Tx`, `MTx` dan `WeakTx`.
- `src/block_rx.rs`: ujung terima pemblokir `Rx`, `MRx`, `WeakRx` dan tampilan iterator.
- `src/async_tx.rs`: ujung kirim asinkron `AsyncTx`, `MAsyncTx` dan future kirim tanpa boxing `SendFut`.
- `src/async_rx.rs`: ujung terima asinkron `AsyncRx`, `MAsyncRx` dan future terima tanpa boxing `RecvFut`.
- `src/local.rs`: endpoint sama-thread `LocalTx`, `LocalRx` dan future `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstruktor single-producer single-consumer, serta alias jenis `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktor multiproducer-single-consumer, serta alias tipe untuk `Ring`, `One`, `Seg`, `SegFifo`, dan `Null`.
- `src/mpmc.rs`: konstruktor multiproducer-multiconsumer, serta alias tipe untuk `Ring`, `One`, `Seg`, `SegFifo`, dan `Null`.
- `src/flavor.rs`: definisi jenis statis `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: inti `ChanShared`, mengisolasi antrean dan penghitung referensi dingin dengan baris cache 128 byte.
- Di `src/wait/`: wait registry `WaitReg`, blocking node `BlockNode`, node asinkron `WaitNode` yang dapat dipin di future, serta `SingleWait` inline.
- `src/wait_multi.rs`: register multi-waiter `MultiWait`.
- Di `src/select/`: `Select`, `SelectMode`, `SelectToken`, dan `SelectRx`, termasuk entri asinkron dan implementasi slot.
- `src/typed.rs`: `TypedSelect` dan `TypedToken`, pembungkus tipe homogen untuk `Select`, yang menggunakan parameter tipe untuk mematok ujung penerima pada waktu kompilasi.
- `src/sel_state.rs`: bitset arrival bebas-unci dan keadaan tunggu yang dipakai bersama oleh `Select` dan `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` dan `DEFAULT_WEIGHT` untuk drain batch berbobot.
- `src/oneshot.rs`: kanal sekali-pakai `OneshotTx`, `OneshotRx` dan pool inti `OneshotPool`.
- `src/null.rs`: antrean broadcast penutupan tanpa buffer `NullQueue` dan `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` dan `WaitGuard`.
- `src/stream.rs`: bantuan race penjadwal dan keadaan polling `AsyncStream`, `AsyncSink` yang dapat dipakai ulang.
- Di `src/rt.rs`: modul privat di bawah fitur `rt`, menyediakan `TrimSpare` dan hook reiklaim blok idle; hanya `TrimSpare` yang dieksport melalui akar crate.
- `src/ui_wake.rs`: `ChanUiGate`, gerbang pembangkitan UI tepi satu arah di bawah fitur `rt`, menggunakan kembali `SleepGate` dari [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul penghitungan selector per-thread untuk fitur `spin-stats` (`Stats`, `take`, dan `record_*`).
- `examples/basic.rs`: demonstrasi lengkap pemilihan jalur pemblokir dan konversi pemblokir ke asinkron.
- `examples/typed_select.rs`: demonstrasi pemilihan jalur pemblokir `TypedSelect` untuk kanal bertipe sama.
- `examples/mem_audit.rs`: menghitung memori tetap kanal idle, melaporkan tiga item event alokasi berdasarkan pasca-konstruksi, kirim tunggal, dan pasca-drain.

## Penggunaan dan Antarmuka

Contoh lengkap berikut sesuai dengan `examples/basic.rs`:

```rust
//! Mendemonstrasikan hio_chan campuran pemblokir-asinkron, pemilihan jalur Select, dan timeout rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. MPSC pemblokir dan Select multi-kanal lintas-thread OS.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Produsen pemblokir -> penerima hio_exec asinkron, dengan timeout roda penjadwal 4KB.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Output demo dua baris: `blocking select received: ["alpha", "beta"]` (urutan tergantung urutan dua thread produsen) dan `hybrid async value: 42`. Bagian kedua membutuhkan fitur `rt` diaktifkan.

### Konstruktor

`hio_chan::spsc`, `mpsc`, `mpmc` masing-masing mengekspor fungsi berikut:

- `bounded_block(cap)`: ring terbatas, ujung kirim pemblokir dan ujung terima pemblokir.
- `bounded_async(cap)`: ring terbatas, ujung kirim asinkron dan ujung terima asinkron.
- `bounded_block_async(cap)`: ring terbatas, ujung kirim pemblokir dan ujung terima asinkron.
- `bounded_async_block(cap)`: ring terbatas, ujung kirim asinkron dan ujung terima pemblokir.
- `one_block()`, `one_async()`: antrean handoff kapasitas 1.
- `unbounded_block()`, `unbounded_async()`: antrean bersegmen tanpa batas.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: varian FIFO global antrean bersegmen tanpa batas (`SegFifo`); menjamin urutan terima lintas semua produsen dan setelah handle dipindah lintas-thread berdasarkan nomor tiket; biayanya multi-produsen berbagi satu baris nomor tiket. `mpmc` dan `mpsc` keduanya menyediakan.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanal sama-thread untuk `spsc` dan `mpsc`, mengembalikan `LocalTx` dan `LocalRx`.
- `mpsc` dan `mpmc` juga menyediakan `null_block()`, `null_async()`: kanal broadcast penutupan, mengembalikan `CloseHandle` dan ujung terima.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)`, dan `new::<F, S, R>()`: membangun endpoint dari `Flavor` kustom; `build_sc` memaksakan protokol wake di kedua ujung.

Konstruktor mengembalikan alias pasangan endpoint: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>`, dan `AsyncBlockPair<F>`; `spsc` dan `mpsc` juga memiliki `LocalPair<F>` same-thread.

`Seg` dari `mpsc::unbounded_block()`, `mpsc::unbounded_async()` dan `mpsc::unbounded_local_async()` adalah antrean tanpa batas yang di-lane-kan per thread produsen: pengiriman dalam thread produsen yang sama secara ketat FIFO, tidak ada jaminan urutan antar-produsen yang berbeda. Lane-kan berdasarkan thread bukan handle kirim, jadi setelah handle `MTx`, `MAsyncTx` dipindah ke thread lain, pesan sebelumnya dari handle tersebut bisa diterima lebih lambat daripada pesan yang dikirim thread baru. Jika urutan per-handle perlu dipertahankan setelah perpindahan lintas-thread, tetapkan handle tersebut di satu thread untuk mengirim, atau sinkronkan pengiriman sendiri.

Jika urutan global diperlukan, gunakan `mpsc::unbounded_block_fifo()` atau `mpsc::unbounded_async_fifo()` (`SegFifo`): mempertahankan rantai tiket tunggal; ujung terima melihat pesan semua produsen sesuai urutan kirim; handle dipindah lintas-thread tetap tidak berantakan. Biayanya setiap pesan dari multi-produsen harus bersaing untuk satu baris cache nomor tiket, throughput menurun seiring jumlah produsen. Jika prioritas throughput dan hanya bergantung urutan dalam satu thread, gunakan `Seg` default.

`Seg` dari `mpmc::unbounded_block()`, `mpmc::unbounded_async()` juga di-lane-kan per thread produsen: 16 lane `MpmcSeg` independen masing-masing menangani multi-produsen dan multi-konsumen; konsumen memindai secara rotasi antar lane. FIFO dalam thread produsen yang sama, tanpa urutan antar-produsen; pengaruh perpindahan handle lintas-thread sama dengan `mpsc`. Jika urutan lintas-thread per-handle atau urutan tiket global diperlukan, gunakan `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), kembali ke rantai tunggal `tail`/`head`; biayanya semua thread bersaing untuk satu baris nomor tiket.

16 lane dua `Seg` default dipasang on-demand, masing-masing hanya mencache 1 / 2 blok cadangan; kanal kosong memakai sekitar 1.2 KB (MPSC) dan 0.9 KB (MPMC); `SegFifo` single-lane sekitar 2.0 KB dan 1.4 KB (payload `u64`). Lane yang tidak terpakai tidak mengalokasikan blok pesan; setiap lane produsen baru memasang shell dan mengalokasikan blok pertama saat pengiriman pertama kali (`u64`: shell 512 byte, blok 2072 / 1024 byte); konsumen memindai berdasarkan bitset `used`, satu produsen di lane bernomor tinggi hanya probe satu. Saat kanal banyak dan thread kirim sedikit, utamakan `Ring` atau `SegFifo`.

### Endpoint Pemblokir

`Tx` dan `MTx` menyediakan `try_send`, `send`, `send_timeout`, `send_batch`, dan `send_batch_vec`; `Rx` dan `MRx` menyediakan `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, dan `iter`.

Kedua ujung memiliki kueri `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` mengonversi ke endpoint asinkron. `downgrade` dari `MTx`, `MRx` menghasilkan `WeakTx`, `WeakRx`; handle lemah tidak memperpanjang umur kanal.

### Endpoint Asinkron

`AsyncTx`, `MAsyncTx`, `AsyncRx`, dan `MAsyncRx` menyediakan `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, serta `send_with_timer` dan `recv_with_timer`. Setelah `rt` diaktifkan, tersedia tambahan `send_timeout`, `recv_timeout`, `bind_ui_wake`, dan `register_reclaim`. `downgrade` pada `MAsyncTx` dan `MAsyncRx` menghasilkan `WeakAsyncTx` dan `WeakAsyncRx`; weak handle tidak memperpanjang umur channel.

`AsyncTx` dan `AsyncRx` memakai registri slot penunggu tunggal; `send`, `recv` serta varian terukur waktunya meminjam `&mut self` secara eksklusif, sehingga satu endpoint hanya bisa memiliki satu future yang tertunda; `MAsyncTx` dan `MAsyncRx` memakai registri penunggu multipel, tetap `&self`, sehingga dapat menunggu secara bersamaan.

`AsyncStream` dan `AsyncSink` saat dikonstruksi masing-masing meminjam `AsyncRx` dan `AsyncTx` secara eksklusif (`new(&mut rx)`, `new(&mut tx)`), menyimpan status future lintas polling agar loop select dapat mem-poll ulang pengirman dan penerimaan.

### Kanal Sama-Thread

Saat kedua ujung digunakan di thread yang sama, pagar protokol wake-up hanya menambah biaya. Konstruktor seperti `spsc::bounded_local_async`, `mpsc::bounded_local_async` mengembalikan `LocalTx`, `LocalRx`; `PhantomData<Rc<()>>` membuat endpoint dan future dari `send`, `recv` semuanya `!Send`; kompilator menolak perpindahan lintas-thread; inti karenanya melewati `sc_fence`, `light_barrier` dan pagar sisi park.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dalam thread yang sama, kirim-terima non-blocking langsung; saat bergantian tidak pernah suspend.
tx.try_send(1).expect("ada slot kosong");
assert_eq!(rx.try_recv().expect("sudah masuk antrean"), 1);

// Saat ring penuh, future send mendaftar wake-up, menunggu ujung lain di thread yang sama dequeue.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` menyediakan `try_send`, `send`, `try_send_batch` dan kueri keadaan; `LocalRx` menyediakan `try_recv`, `recv`, `try_recv_batch` dan kueri keadaan. `LocalTx` dari `mpsc` dapat `clone` dalam thread yang sama; `spsc` tidak dapat diklon.

Endpoint sama-thread tidak menyediakan kirim-terima pemblokir, `into_blocking`, handle lemah, pendaftaran `Select` dan `register_reclaim`: antarmuka ini menyerahkan inti ke thread lain atau memperkenalkan batas lintas-thread, bertentangan dengan prasyarat bebas-pagar.

### Protokol Wake-up

Endpoint lintas-thread memiliki dua jalur penutupan sisi Dekker; saat konstruksi, salah satu dipilih berdasarkan platform dan kapasitas (`shared::async_sc` / `shared::async_sc_bounded`; endpoint blokir dan endpoint asinkron mengikuti aturan yang sama, hanya konstruksi campuran yang menetapkan sisi blokir sebagai jalur asimetris):

- Asimetris: di jalur panas, produsen hanya melakukan `light_barrier`; di Linux yang mendaftarkan `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (atau Windows), itu adalah `compiler_fence`, artinya nol pagar hardware per pesan; sisi park membayar satu `heavy_barrier` tingkat proses (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC simetris: kedua ujung masing-masing melakukan satu `fence(SeqCst)` antara publish dan probe, sekitar 7.5 ns per pesan, tetapi park tidak membutuhkan refresh tingkat proses.

Skema asimetris menghemat dua fence per pesan; biayanya hanya muncul saat benar-benar parking. Ketika rasio parking rendah, skema ini lebih cepat (skenario throughput −25% −44%), tetapi ketika parking padat justru kalah 1,5–1,6 kali (bentuk ping-pong dengan kapasitas 1). Maka nilai default untuk endpoint berbatas adalah: `cap <= ASYNC_SC_MAX_BOUND` (256) memakai SC, `cap > 256` dan endpoint tak berbatas memakai protokol asimetris default platform; `Multiplex` memilih sisi per stream berdasarkan kapasitasnya masing-masing. Skenario `chan/rt_*_park` menyertakan baris perbandingan `_asym`, skenario `chan/rt_*_b100` menyertakan baris perbandingan `_sc`, dan `./tool/benchGuard.js` memakai rasio median keduanya untuk menjaga kedua ujung aturan ini.

### Pemilihan Jalur

`Select::new(mode)` membuat pemilih; `add` mengembalikan `Result<usize, SelectError>`, saat sukses membawa nomor slot; `remove` membatalkan pendaftaran, `active_cnt` menghitung saluran terdaftar. Satu endpoint penerima paling banyak menempati satu slot dalam pemilih; endpoint penerima penunggu tunggal (SPSC/MPSC) hanya bisa terikat ke satu pemilih pada satu waktu; melanggar salah satu batasan mengembalikan `SelectError::AlreadySelected`, ikatan lama tidak berubah. Endpoint penerima penunggu multipel (MPMC) dapat dibagikan ke beberapa pemilih. Pemilih membatasi pendaftaran hingga `sel_state::SLOT_CAP` slot; melampaui batas, `add` mengembalikan `SelectError::Full`; `add` yang ditolak tidak mengubah bitmap siap, dan biaya pendaftaran independen dari jumlah saluran yang sudah terdaftar.

Tunggu pemblokir menggunakan `try_select`, `select`, `select_timeout`; tunggu asinkron menggunakan `select_async`, `select_with_timer`; `select_timeout_async` memuat ulang roda penjadwal di bawah `rt`. `Rr`, `Rand`, `Bias` dari `SelectMode` menentukan urutan pemindaian saat multi-kanal siap bersamaan.

`SelectToken::slot_idx` membaca nomor slot; `recv` mengambil pesan dari ujung terima yang sesuai; token yang ter-destruksi tanpa dikonsumsi akan melepaskan slot yang direservasi.

`state` mengembalikan `sel_state::SelState` yang dibagikan antara pemilih dan setiap saluran; thread lain dapat menggunakannya untuk mengamati status penantian (`is_waiting_sc`), karena pemilih itu sendiri tidak lintas-thread.

Saat beberapa tipe penerima sama, gunakan `TypedSelect`: ia mengunci tipe penerima dalam signature, dan saat runtime berjalan sebagai `Select` dengan `SelectMode::Rr`; slot, bitmap, pemindaian tipe sama, dan protokol wake-up sepenuhnya identik. Parameter tipe hanya berfungsi menolak penerima berbeda tipe pada saat kompilasi. Antarmukanya sama dengan `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; saat `rt` aktif, tersedia pula `select_timeout_async`. `TypedToken::slot_idx` memberikan slot, dan `recv(&R)` mengambil pesan.

Demonstrasi berikut sesuai dengan `examples/typed_select.rs`:

```rust
//! Menunjukkan penggunaan `TypedSelect` bertipe tetap pada saluran sejenis.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` membuat multiplexer multi-stream homogen; `bounded_tx`, `bounded_tx_with_weight` menggandengkan ujung kirim dan mengembalikan `MTx`. Drain pemblokir menggunakan `try_recv`, `recv`, `recv_timeout`; drain asinkron menggunakan `recv_async`, `recv_with_timer`; `recv_timeout_async` memuat ulang roda penjadwal di bawah `rt`. Setiap kanal per putaran maksimal mengosongkan pesan sebanyak bobot; `DEFAULT_WEIGHT` adalah 128.

### Kanal Sekali-Pakai

`oneshot::channel()` mengembalikan `(OneshotTx, OneshotRx)`. Pengirim `send(self, val)` hanya dapat dipanggil sekali; penerima membaca secara blocking dengan `try_recv`, `recv`, atau `recv_timeout`, atau dapat langsung digunakan sebagai `Future` atau memanggil `recv_with_timer` untuk menunggu secara asynchronous; saat `rt` diaktifkan, tersedia `recv_timeout_async` dan `bind_ui_wake`.

`OneshotPool::new(cap)` meng-cache hingga `cap` inti; `channel()` mengambil dan mengembalikan setelah selesai; permintaan berikutnya prioritas memakai ulang inti cache.

### Broadcast Penutupan

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` mengembalikan `CloseHandle` dan ujung terima.

`CloseHandle` dapat dikloning; `tx_cnt` mengembalikan jumlah handle yang tersisa, `close` secara eksplisit mengonsumsi handle saat ini; `is_closed` pada handle pengirim melaporkan apakah semua endpoint penerima telah keluar. Saat handle terakhir dilepaskan, `recv` di endpoint penerima mengembalikan kesalahan penutupan.

### Grup Tunggu

`WaitGroup::new`, `with_data`, dan `with_threshold` membuat wait group; `guard` menghasilkan `WaitGuard`, yang mengurangi penghitungan saat destructor dipanggil; `set_threshold` menyesuaikan threshold wake-up secara dinamis; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, dan `wait_async` digunakan untuk memeriksa dan menunggu; saat `rt` aktif, tersedia pula `bind_ui_wake`.

`InlineWaitGroup` memberikan threshold via generic konstanta, menyediakan `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; dapat di-embed dalam struct.

### Pengukuran Memori

`examples/mem_audit.rs` memasang allocator penghitung, mencetak tiga item event alokasi heap yang presisi untuk setiap jenis kanal: pasca-konstruksi, pasca-kirim pesan tunggal, dan blok cadangan yang masih dipegang pasca-drain.

```sh
cargo run -p hio_chan --example mem_audit
```

Bagian inline dicetak terpisah dengan `size_of`. Ring terbatas dan blok pesan didominasi bagian heap; handle dan array lane di-lane-kan didominasi bagian inline.

### Operasi Terpadu dan Error

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` memungkinkan kode generik memproses endpoint sejenis secara terpadu.

Error diklasifikasikan per operasi: `TrySendErr` memiliki `Full`, `Closed`; `SendErr` menunjukkan semua ujung terima telah ditutup; `SendTimeoutErr` memiliki `Timeout`, `Closed`; `TryRecvErr` memiliki `Empty`, `Closed`; `RecvErr` menunjukkan semua ujung kirim telah ditutup; `RecvTimeoutErr` memiliki `Timeout`, `Closed`. Error kegagalan kirim semuanya dapat mengambil pesan kembali melalui `into_inner`.

## Rincian Evaluasi Performa

${ ./bench/detail.md }
