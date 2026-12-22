# hio_chan

Pustaka saluran hio: satu set teras antrean tanpa kunci menyediakan hujung bersangkut dan hujung asinkron secara serentak.

Jenis statik ditentukan semasa penciptaan saluran; hujung boleh ditukar arah tanpa salinan. Nod menunggu untuk penggantungan dan pengaktifan ditetapkan dalam future atau bingkai tumpuan pemanggil; penghantaran dan penerimaan biasa tidak mengagihkan memori timbulan.

## Pengujian Prestasi

${ ./bench.md }

## Ciri teras

- Nod menunggu berketat tumpuan: `SingleWait` diselaraskan sebaris dalam teras saluran, `WaitNode` secara langsung menjadi medan `RecvFut` dan `SendFut`; penggantungan asinkron dan penggantungan bersangkut menggunakan set mesin keadaan yang sama, laluan menunggu tidak dibungkus kotak.
- Jenis statik: `spsc`, `mpsc`, `mpmc` dipilih pada masa kompilasi untuk pelaksanaan antrean, kardinaliti pengeluaran dan penggunaan, serta daftar menunggu; `Single` dan `Multi` menandakan sama ada pemegang boleh diklon dan dikongsi antara huraian.
- Hujung bersangkut dan asinkron saling berkaitan: empat gabungan konstruktor merangkumi penghantaran-penerimaan bersangkut, asinkron, dan campuran; `into_async` dan `into_blocking` memindahkan pemilikan teras secara langsung tanpa menyalin data.
- Saluran sekali-guna dengan baca-tulis ubah atomik sekali: `oneshot` menggunakan tanda keluar penghantar dan penerima masing-masing untuk menentukan pemilikan teras; pusingan yang selesai tiada operasi atomik di pihak penerima; `OneshotPool` menggunakan semula teras untuk mengelakkan pengagihan berulang.
- Siaran penutupan: `NullQueue` tidak membawa mesej, hanya menyiarkan bahawa semua penghantar telah ditutup; `CloseHandle` boleh diklon, penerima diaktifkan apabila pemegang terakhir dibebaskan atau `close` secara eksplisit.
- Kumpulan menunggu padat: `WaitGroup` mengemas bit menunggu, bilangan penjaga, dan kiraan pemilik ke dalam satu perkataan atomik 64 bit; `guard` dan kemusnahan penjaga masing-masing melaksanakan satu kemas kini atomik; `InlineWaitGroup` boleh ditanam secara langsung.
- Primitif pemilihan laluan: `Select` menggunakan peta bit untuk mendaftarkan peristiwa ketibaan bagi sehingga 64 saluran, apabila melebihi had tersebut, perkataan luapan diikat mengikut keperluan, menyokong tunggukan dan menunggu asinkron; apabila slot aktif sejenis, pengimbasan pusingan penuh selesai dalam fungsi monomorfik. `TypedSelect` menetapkan jenis hujung penerima dalam tanda tangan, pada waktu berjalan melalui laluan pemilihan pusingan yang sama seperti `Select`, hanya menggunakan parameter jenis untuk menolak hujung penerima berbeza jenis pada waktu kompilasi; `Multiplex` mengosongkan saluran sestruktur mengikut berat bagi setiap saluran.
- Saluran huraian-sama: `*_local_async` mengembalikan hujung `!Send`, pengumpul menjamin kedua-dua hujung kekal dalam huraian yang sama, teras tersebut mematikan semua pagar pengaktifan antara teras.
- Pilih protokol kebangkitan mengikut platform dan kapasiti: semasa membina titik akhir rentas bebenang, protokol ditentukan oleh `barrier::light_barrier_free()` dan kapasiti. Linux mendaftar `membarrier` untuk pengpecutan; pada Windows, titik akhir berkapasiti besar dan tanpa had menggunakan protokol asimetri "pagar perkakasan sifar laluan panas + satu penyegaran peringkat proses di pihak yang berhenti". Kapasiti kecil (`cap <= ASYNC_SC_MAX_BOUND`, 256) dan platform lain mengekalkan SC simetri; lihat `shared::async_sc_bounded`.
- Integrasi waktu laksana pilihan: setelah `rt` didayakan, pengaktifan teras-sama masuk barisan LIFO 0-atomik, tamat masa menggunakan semula roda penjadwalan 4KB, dan hook 1Hz mengutip blok bebas antrean bersegmen.

## Pintu kawalan ciri

- Binaan lalai (ciri kosong): saluran, titik akhir sekat dan asinkron, pemilihan laluan, kumpulan penantian, saluran sekali guna dan siaran penutupan.
- `rt` (bukan lalai): memperkenalkan [hio_exec](https://docs.rs/hio_exec); menambah `send_timeout` dan `recv_timeout` untuk titik akhir asinkron, serta `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` dan pintu kebangkitan UI.
- `spin-stats` (bukan lalai): pengira pemilih setempat bebenang (`spin_stat::Stats`, `take` dan `record_*`) dan memajukan `hio_queue/spin-stats`; pemilih laluan merekod bilangan pengesanan slot mengikut bebenang. Apabila dimatikan secara lalai, kos pengiraan adalah sifar.

Modul `rt` pada asasnya berstatus `pub(crate)`, tidak didedahkan kepada pihak luar; apabila diaktifkan, hanya dieksportkan melalui akar crate iaitu `TrimSpare`, manakala pintu pembangkit UI dieksportkan melalui modul `ui_wake` dan `ChanUiGate`.

Hujung asinkron tidak bergantung pada `rt`: `send` dan `recv` menghasilkan future tanpa pembungkusan, `send_with_timer` dan `recv_with_timer` menerima future pengiraan masa apa jua.

## Susunan fail

- `src/lib.rs`: pengumuman modul, pengesport semula jenis hujung dan ralat, serta trait seragam `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: jenis ralat operasi saluran dan tamat masa.
- `src/block_tx.rs`: hujung penghantaran bersangkut `Tx`, `MTx` dan `WeakTx`.
- `src/block_rx.rs`: hujung penerimaan bersangkut `Rx`, `MRx`, `WeakRx` dan pandangan pemulang.
- `src/async_tx.rs`: hujung penghantaran asinkron `AsyncTx`, `MAsyncTx` dan future penghantaran tanpa pembungkusan `SendFut`.
- `src/async_rx.rs`: hujung penerimaan asinkron `AsyncRx`, `MAsyncRx` dan future penerimaan tanpa pembungkusan `RecvFut`.
- `src/local.rs`: hujung huraian-sama `LocalTx`, `LocalRx` dan future `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstruktor satu pengeluar satu pengguna, serta alias jenis `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: pembina untuk berbilang pengeluar dan satu pengguna, serta alias jenis `Ring`, `One`, `Seg`, `SegFifo` dan `Null`.
- `src/mpmc.rs`: pembina untuk berbilang pengeluar dan berbilang pengguna, serta alias jenis `Ring`, `One`, `Seg`, `SegFifo` dan `Null`.
- `src/flavor.rs`: definisi jenis statik `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: teras `ChanShared`, mengasingkan antrean dan kiraan rujukan sejuk dengan baris cache 128 bait.
- `src/wait/`: daftar tunggu `WaitReg`, nod pemblokan `BlockNode`, nod asinkron yang boleh ditetapkan pada masa hadapan `WaitNode`, dan `SingleWait` dalam talian.
- `src/wait_multi.rs`: daftar banyak penguinng `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken`, dan `SelectRx`, termasuk punca masuk asinkron dan pelaksanaan slat.
- `src/typed.rs`: selongsong jenis sejenis `TypedSelect` dan `TypedToken` bagi `Select`, menetapkan hujung penerima pada waktu kompilasi melalui parameter jenis.
- `src/sel_state.rs`: peta bit tiba tanpa kunci dan keadaan menunggu yang dikongsi antara `Select` dan `Multiplex`.
- `src/mux.rs`: pengosongan berbatch berberat `Multiplex`, `Mux` dan `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: saluran sekali-guna `OneshotTx`, `OneshotRx` dan kolam teras `OneshotPool`.
- `src/null.rs`: antrean siaran penutupan tanpa penimbal `NullQueue` dan `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` dan `WaitGuard`.
- `src/stream.rs`: bantuan lumba pengiraan masa dan keadaan soal boleh guna semula `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: modul persendirian di bawah ciri `rt`, menyediakan `TrimSpare` dan hook pemulihan blok lapang, hanya dieksportkan melalui akar crate sebagai `TrimSpare`.
- `src/ui_wake.rs`: Pintu pencucuhan UI sisi tunggal `ChanUiGate` di bawah ciri `rt`, menggunakan semula `SleepGate` daripada [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul pengiraan pemilih setempat bebenang di bawah ciri `spin-stats` (`Stats`, `take` dan `record_*`).
- `examples/basic.rs`: demonstrasi lengkap penentuan laluan bersangkut dan penukaran bersangkut ke asinkron.
- `examples/typed_select.rs`: demonstrasi penentuan laluan bersangkut `TypedSelect` untuk saluran sejenis.
- `examples/mem_audit.rs`: mengira memori tetap saluran bebas, melaporkan tiga peristiwa pengagihan mengikut konstruktor, penghantaran sekali, dan selepas pengosongan.

## Penggunaan dan antaramuka

Contoh lengkap di bawah sepadan dengan `examples/basic.rs`:

```rust
//! Demonstrasi hio_chan bercampur bersangkut dan asinkron, penentuan laluan Select, serta tamat masa rt.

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
  // 1. MPSC bersangkut dan Select berbilang saluran merentas huraian sistem pengendalian.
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

  // 2. Pengeluar bersangkut -> hujung penerimaan asinkron hio_exec, dengan tamat masa roda penjadwalan 4KB.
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

Demonstrasi mencetak dua baris: `blocking select received: ["alpha", "beta"]` (urutan bergantung pada susun dua huraian pengeluar) dan `hybrid async value: 42`. Bahagian kedua memerlukan ciri `rt` didayakan.

### Konstruktor

`hio_chan::spsc`, `mpsc`, `mpmc` masing-masing mengeksport fungsi berikut:

- `bounded_block(cap)`: cerun berhad, hujung penghantaran bersangkut dan hujung penerimaan bersangkut.
- `bounded_async(cap)`: cerun berhad, hujung penghantaran asinkron dan hujung penerimaan asinkron.
- `bounded_block_async(cap)`: cerun berhad, hujung penghantaran bersangkut dan hujung penerimaan asinkron.
- `bounded_async_block(cap)`: cerun berhad, hujung penghantaran asinkron dan hujung penerimaan bersangkut.
- `one_block()`, `one_async()`: antrean serahan keupayaan 1.
- `unbounded_block()`, `unbounded_async()`: antrean bersegmen tanpa had.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variasi FIFO global antrean bersegmen tanpa had (`SegFifo`), urutan penerimaan dijamin mengikut nombor tiket merentas semua pengeluar dan setelah pemegang dipindahkan antara huraian, kosnya ialah banyak pengeluar kongsi satu baris nombor tiket. `mpmc` dan `mpsc` kedua-duanya menyediakan.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: saluran huraian-sama untuk `spsc` dan `mpsc`, mengembalikan `LocalTx` dan `LocalRx`.
- `mpsc` dan `mpmc` turut mempunyai `null_block()`, `null_async()`: saluran siaran penutupan, mengembalikan `CloseHandle` dan hujung penerimaan.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)`, dan `new::<F, S, R>()`: membina hujung dari `Flavor` tersuai; `build_sc` memaksa protokol pembangkit di kedua-dua hujung.

Pembina mengembalikan alias pasangan hujung: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>`, dan `AsyncBlockPair<F>`; `spsc` dan `mpsc` turut mempunyai `LocalPair<F>` pada benang yang sama.

`Seg` bagi `mpsc::unbounded_block()`, `mpsc::unbounded_async()` dan `mpsc::unbounded_local_async()` adalah antrean tanpa had yang berjalur mengikut huraian pengeluar: penghantaran dalam huraian pengeluar yang sama adalah FIFO ketat, tiada jaminan urutan antara pengeluar berbeza. Penjajaran berdasarkan huraian, bukan pemegang penghantaran, maka setelah pemegang `MTx` atau `MAsyncTx` dipindahkan ke huraian lain, mesej sebelumnya oleh pemegang tersebut mungkin tiba lebih lewat daripada mesej yang dihantar oleh huraian baharu. Apabila perlu mengekalkan urutan pemegang tunggal selepas pemindahan antara huraian, pastikan pemegang tersebut tetap dihantar dari satu huraian, atau sinkronkan penghantaran secara sendiri.

Untuk urutan global, gunakan `mpsc::unbounded_block_fifo()` atau `mpsc::unbounded_async_fifo()` (`SegFifo`): ia mengekalkan rantaian tiket tunggal, hujung penerimaan melihat semua mesej pengeluar mengikut urutan penghantaran, pemegang yang dipindahkan antara huraian tidak akan mengacau urutan; kosnya ialah setiap pengeluar perlu bersaing untuk baris cache nombor tiket yang sama untuk setiap mesej, lewah jatuh mengikut bilangan pengeluar. Apabila lewah diprioritikan dan hanya bergantung pada urutan dalam huraian tunggal, gunakan `Seg` lalai.

`Seg` bagi `mpmc::unbounded_block()` dan `mpmc::unbounded_async()` juga berjalur mengikut huraian pengeluar: 16 jalur `MpmcSeg` bebas masing-masing menangani banyak pengeluar dan banyak pengguna, pengguna melakukan pindaan pusingan antara jalur. FIFO dalam huraian pengeluar yang sama, tiada urutan antara pengeluar berbeza; kesan pemindahan pemegang antara huraian sama seperti `mpsc`. Apabila perlu urutan pemegang tunggal antara huraian atau urutan tiket global, gunakan `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), ia kembali ke satu rantaian `tail`/`head` tunggal, kosnya ialah semua huraian bersaing untuk baris nombor tiket yang sama.

16 jalur bagi dua `Seg` lalai dipasang mengikut keperluan, setiap jalur hanya menimbal 1/2 blok simpanan; saluran kosong mempunyai memori tetap kira-kira 1.2 KB (MPSC) dan 0.9 KB (MPMC), `SegFifo` jalur tunggal kira-kira 2.0 KB dan 1.4 KB (beban `u64`). Jalur yang tidak digunakan tidak mengagihkan blok mesej; setiap jalur pengeluar memasang cangkang dan mengagihkan blok pertama hanya pada penghantaran pertama (cangkang 512 bait, blok 2072/1024 bait untuk `u64`); pengguna melakukan pindaan mengikut peta bit `used`, pengeluar tunggal yang jatuh ke jalur bernombor tinggi hanya mencecah satu jalur. Apabila saluran banyak tetapi huraian penghantaran sedikit, utamakan `Ring` atau `SegFifo`.

### Hujung bersangkut

`Tx`, `MTx` menyediakan `try_send`, `send`, `send_timeout`, `send_batch`, dan `send_batch_vec`; `Rx`, `MRx` menyediakan `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, dan `iter`.

Kedua-dua hujung mempunyai pertanyaan keadaan `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`, dan `into_async` menukar kepada hujung asinkron. `downgrade` bagi `MTx` dan `MRx` menghasilkan `WeakTx` dan `WeakRx`; pemegang lemah tidak memperpanjang hayat saluran.

### Hujung asinkron

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` menyediakan `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, serta `send_with_timer` dan `recv_with_timer`. Selepas `rt` diaktifkan, terdapat juga `send_timeout`, `recv_timeout`, `bind_ui_wake`, dan `register_reclaim`. `downgrade` pada `MAsyncTx` dan `MAsyncRx` menghasilkan `WeakAsyncTx` dan `WeakAsyncRx`; pemegang lemah tidak memanjangkan hayat saluran.

`AsyncTx` dan `AsyncRx` menggunakan daftar slot tunggangan tunggal; `send`, `recv` serta varian pemasaannya meminjam `&mut self` secara eksklusif, justeru satu titik akhir hanya boleh mempunyai satu future tergantung; `MAsyncTx` dan `MAsyncRx` menggunakan daftar penunggu berbilang, masih `&self`, boleh menunggu secara serentak.

`AsyncStream` dan `AsyncSink` masing-masing meminjam `AsyncRx` dan `AsyncTx` secara eksklusif semasa pembinaan (`new(&mut rx)`, `new(&mut tx)`), menyimpan status future merentasi pusingan, untuk dipilih semula secara berulang oleh gelung select.

### Saluran huraian-sama

Apabila kedua-dua hujung digunakan dalam huraian yang sama, pagar protokol pengaktifan hanyalah kos. Konstruktor seperti `spsc::bounded_local_async`, `mpsc::bounded_local_async` mengembalikan `LocalTx` dan `LocalRx`; `PhantomData<Rc<()>>` menjadikan hujung dan future yang dihasilkan oleh `send` dan `recv` semua `!Send`, pengumpul enggan pemindahan antara huraian, teras tersebut kemudian melangkau `sc_fence`, `light_barrier` dan pagar tepi parkir.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dalam huraian yang sama, penghantaran dan penerimaan boleh dilakukan secara tidak bersangkut secara langsung; apabila bergilir, tidak pernah digantung.
tx.try_send(1).expect("ada ruang");
assert_eq!(rx.try_recv().expect("telah masuk barisan"), 1);

// Apabila cerun penuh, future send mendaftarkan pengaktifan, menunggu hujung seberang huraian yang sama mengeluarkan daripada barisan.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` menyediakan `try_send`, `send`, `try_send_batch` dan pertanyaan keadaan; `LocalRx` menyediakan `try_recv`, `recv`, `try_recv_batch` dan pertanyaan keadaan. `LocalTx` bagi `mpsc` boleh `clone` dalam huraian yang sama; `LocalTx` bagi `spsc` tidak boleh diklon.

Hujung huraian-sama tidak menyediakan penghantaran-penerimaan bersangkut, `into_blocking`, pemegang lemah, pendaftaran `Select` dan `register_reclaim`: antaramuka ini akan menyerahkan teras kepada huraian lain atau memperkenalkan sempadan antara huraian, bercanggah dengan prasyarat tanpa pagar.

### Protokol pengaktifan

Titik akhir rentas bebenang mempunyai dua laluan sisi penutupan Dekker; semasa pembinaan, pilih satu daripada dua berdasarkan platform dan kapasiti (`shared::async_sc` / `shared::async_sc_bounded`; titik akhir sekat dan asinkron mengikut peraturan yang sama, hanya pembinaan campuran menetapkan titik akhir sekat kepada yang tidak simetri):

- Tidak simetri: pada laluan panas, pengeluar hanya melakukan `light_barrier`; apabila Linux telah mendaftarkan `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (atau Windows), ia menjadi `compiler_fence`, iaitu sifar pagar perkakasan setiap mesej; sisi parkir menanggung satu `heavy_barrier` tahap proses (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC simetri: kedua-dua hujung masing-masing melaksanakan satu `fence(SeqCst)` antara siar dan deteksi, kira-kira 7.5 ns setiap mesej, tetapi parkir tidak memerlukan penyegaran tahap proses.

Scheme asymetri menjimatkan dua penghalang bagi setiap mesej; kosnya hanya timbul semasa pampatan sebenar berlaku. Apabila kadar pampatan rendah, ia lebih pantas (sena throughput −25% hingga −44%), tetapi apabila pampatan padat, ia kalah sebanyak 1.5–1.6 kali (bentuk ping-pong berkapasiti 1). Maka, nilai lalai untuk hujung bersempadan ialah: `cap <= ASYNC_SC_MAX_BOUND` (256) menggunakan SC, manakala `cap > 256` dan hujung tanpa sempadan menggunakan protokol asymetri lalai platform; `Multiplex` memilih pihak bagi setiap aliran mengikut kapasitinya sendiri. Skenario `chan/rt_*_park` mempunyai baris perbandingan `_asym`, skenario `chan/rt_*_b100` mempunyai baris perbandingan `_sc`, dan `./tool/benchGuard.js` menggunakan nisbah median mereka untuk menjaga kedua-dua hujung peraturan ini.

### Penentuan laluan

`Select::new(mode)` mencipta pemilih; `add` mengembalikan `Result<usize, SelectError>`, berjaya membawa nombor slot; `remove` membatalkan pendaftaran, `active_cnt` mengira saluran berdaftar. Satu titik akhir penerimaan hanya boleh menduduki satu slot dalam pemilih; titik akhir penerimaan penunggu tunggal (SPSC/MPSC) hanya boleh terikat pada satu pemilih pada satu masa; pelanggaran mana-mana kekangan mengembalikan `SelectError::AlreadySelected`, ikatan sedia ada kekal tidak berubah. Titik akhir penerimaan penunggu berbilang (MPMC) boleh dikongsi oleh beberapa pemilih. Pemilih boleh mendaftar sehingga `sel_state::SLOT_CAP` slot; jika melebihi, `add` mengembalikan `SelectError::Full`; `add` yang ditolak tidak mengubah peta bit sedia, kos pendaftaran tidak bergantung pada bilangan saluran berdaftar.

Menunggu bersangkut menggunakan `try_select`, `select`, `select_timeout`; menunggu asinkron menggunakan `select_async`, `select_with_timer`, `select_timeout_async` di bawah `rt` menggunakan semula roda penjadwalan. `Rr`, `Rand`, `Bias` bagi `SelectMode` menentukan susunan pindaan apabila banyak saluran bersedia serentak.

`SelectToken::slot_idx` membaca nombor slot, `recv` mengambil mesej daripada hujung penerimaan yang sepadan; apabila token dimusnahkan tanpa digunakan, slot yang dikhaskan akan dibebaskan.

`state` mengembalikan `sel_state::SelState` yang dikongsi antara pemilih dan setiap saluran; bebenang lain boleh menggunakannya untuk memerhatikan status menunggu (`is_waiting_sc`), kerana pemilih itu sendiri tidak merentasi bebenang.

Apabila beberapa jenis penerima adalah sama, `TypedSelect` boleh digunakan: ia menetapkan jenis penerima dalam tandatangan, dan pada masa jalan ia menjadi `Select` yang menggunakan `SelectMode::Rr`; slot, peta bit, imbasan jenis sama dan protokol kebangkitan adalah sepenuhnya konsisten. Parameter jenis hanya berfungsi untuk menolak penerima berlainan jenis pada masa kompilasi. Antaramukanya sama seperti `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; di bawah `rt`, terdapat juga `select_timeout_async`. `TypedToken::slot_idx` memberikan slot, manakala `recv(&R)` mengambil mesej.

Demonstrasi di bawah sepadan dengan `examples/typed_select.rs`:

```rust
//! Menunjukkan penggunaan `TypedSelect` jenis tetap pada saluran daripada kelas yang sama.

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

`Multiplex::new()` membuat pemungut aliran banyak jenis-sama, `bounded_tx` dan `bounded_tx_with_weight` menyambungkan hujung penghantaran dan mengembalikan `MTx`. Pengosongan bersangkut menggunakan `try_recv`, `recv`, `recv_timeout`; pengosongan asinkron menggunakan `recv_async`, `recv_with_timer`, `recv_timeout_async` di bawah `rt` menggunakan semula roda penjadwalan. Setiap saluran setiap pusingan mengosongkan sehingga berat mesej, `DEFAULT_WEIGHT` ialah 128.

### Saluran sekali-guna

`oneshot::channel()` mengembalikan `(OneshotTx, OneshotRx)`. Penghantar `send(self, val)` hanya boleh dipanggil sekali; penerima menggunakan `try_recv`, `recv` dan `recv_timeout` untuk membaca secara sekat, atau boleh digunakan terus sebagai `Future` atau memanggil `recv_with_timer` untuk menunggu secara asinkron. Selepas `rt` diaktifkan, `recv_timeout_async` dan `bind_ui_wake` turut disediakan.

`OneshotPool::new(cap)` menimbal sehingga `cap` teras, `channel()` mengambil dan memulangkan selepas selesai; permintaan seterusnya mengutamakan penggunaan semula teras timbalan.

### Siaran penutupan

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` mengembalikan `CloseHandle` dan hujung penerimaan.

`CloseHandle` boleh diklon; `tx_cnt` mengembalikan bilangan pemegang tinggal; `close` secara eksplisit menggunakan pemegang semasa; `is_closed` pada pemegang penghantar melaporkan sama ada semua titik akhir penerimaan telah keluar. Apabila pemegang terakhir dilepaskan, `recv` pada titik akhir penerimaan mengembalikan ralat penutupan.

### Kumpulan menunggu

`WaitGroup::new`, `with_data` dan `with_threshold` mencipta kumpulan penantian; `guard` menghasilkan `WaitGuard` yang mengurangkan kiraan semasa pemusnahannya; `set_threshold` melaraskan ambang kebangkitan secara dinamik; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` dan `wait_async` digunakan untuk menyemak dan menunggu. Selepas `rt` diaktifkan, `bind_ui_wake` turut tersedia.

`InlineWaitGroup` menetapkan ambang dengan generic pemalar, menyediakan `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, boleh ditanam dalam struktur.

### Ukuran memori

`examples/mem_audit.rs` memasang pengagih kiraan, mencetak tiga peristiwa pengagihan timbulan yang tepat untuk setiap jenis saluran: setelah konstruktor, setelah penghantaran satu mesej, serta blok simpanan yang masih dipegang selepas pengosongan.

```sh
cargo run -p hio_chan --example mem_audit
```

Bahagian sebaris dicetak berasingan menggunakan `size_of`. Cerun berhad dan blok mesej terutamanya bahagian timbulan; pemegang dan tatasusun jalur terutamanya bahagian sebaris.

### Operasi seragam dan ralat

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` membolehkan kod generic mengurus hujung sejenis secara seragam.

Ralat dibezakan mengikut operasi: `TrySendErr` mempunyai `Full` dan `Closed`, `SendErr` menunjukkan semua hujung penerimaan telah ditutup, `SendTimeoutErr` mempunyai `Timeout` dan `Closed`, `TryRecvErr` mempunyai `Empty` dan `Closed`, `RecvErr` menunjukkan semua hujung penghantaran telah ditutup, `RecvTimeoutErr` mempunyai `Timeout` dan `Closed`. Ralat kegagalan penghantaran boleh mengambil semula mesej melalui `into_inner`.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }
