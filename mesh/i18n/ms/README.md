# hio_mesh

Lapisan komunikasi rentas teras bagi runtime hio, khusus untuk runtime multi-teras berkongsi memori dan terikat benang. Ia mengekalkan satu saluran berarah satu pengeluar satu pengguna bagi setiap pasangan teras, satu peti masuk bagi setiap teras yang boleh ditulis secara serentak oleh pengeluar luar, serta menggunakan tepi tidur untuk menyelaraskan pembahangupan rentas teras.

Di atas saluran dan peti masuk, tiga sub-sistem disediakan: `SockDispatcher` mengagihkan soket belum terikat yang diterima di sisi pendengaran ke setiap teras mengikut taburan beban; `SpawnHub` membina peti masuk mengikut teras dan membahagikannya kepada worker dan client, `SpawnClient::spawn_on` menghantar future `!Send` ke teras yang ditetapkan untuk dilaksanakan; `Sharded<T>` memegang satu instans perkhidmatan `!Send` untuk setiap teras pada bebenang eksklusif, serta menyediakan titik masuk panggilan merentas teras. `Sharded` menggunakan terus `SpawnInbox` dan slot kebangkitan `WakeSlot` di dalam setiap kepingan, tanpa melalui `SpawnHub` atau `WakeMatrix`. Semua laluan ini hanya memindahkan pemilikan, tidak berkongsi status tugasan.

## Ciri-ciri utama

- Matriks SPSC berarah dengan peruntukan malas: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya memperuntukkan `core_cnt²` pengepala `CachePad<LazySpscRing<T>>`, manakala array slot hanya diperuntukkan pada penulisan pertama. Pasangan berarah yang tidak berkomunikasi dan pepenjuru yang tidak digunakan tidak menggunakan memori slot. `CachePad` dijajarkan pada 128 bait di x86_64 dan aarch64, supaya pasangan berarah yang bersebelahan tidak bersaing untuk baris cache yang sama. Matriks ini ialah `!Sync`, dan `split` mengeluarkan `CoreEndpoint` yang unik bagi setiap teras; titik hujung ialah `Send` tetapi `!Sync`, yang menjamin setiap gelung hanya mempunyai satu thread pengeluar dan satu thread pengguna.
- Peti masuk MPSC bersegmen tanpa kotak: `MpscInbox<T>` menyimpan nilai secara terus dengan `hio_queue::MpscSeg<T>`, tiada peruntukan sebelum penyertaan pertama; aliran stabil menggunakan semula blok 64 slot dan menyimpan dua blok simpanan, tidak lagi membungkus setiap mesej. Semasa penyertaan, `pending_cnt.fetch_add(1, Release)` dilakukan terlebih dahulu sebelum nilai ditulis; semakan semula pada sempadan tidur tidak akan terlepas elemen yang sedang diterbitkan; setelah `try_pop` mengambil nilai, `fetch_sub(1, Release)` dilakukan, apabila menemui elemen yang telah ditempah tetapi belum diterbitkan, ia berundur dan bukannya berputar kosong, `trim_spare` boleh memulangkan blok simpanan. Pemegang pengeluar `MpscPush<'_, T>` dan `InboxTx<T>` melaksanakan `Sync` untuk menyokong beberapa pengeluar berkongsi penulisan, `InboxRx<T>` dan `MpscInbox` menyediakan `recv_async` dan `drain_async` tanpa pertanyaan melalui slot kebangkitan tanpa kunci satu bait `InboxWaker`.
- Pembahangupan tepi tidur: `CoreWakeGate<R>` menyelaraskan kedua-dua belah dengan empat keadaan `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mesin keadaan mengulang guna `hio_queue::SleepGate`, menutup tepi Dekker yang sama dengan penjalan dan komponen hio lain. Pengeluar dahulu terbitkan mesej, laksanakan `light_barrier` kemudian baca keadaan; hanya tepi sempit `CORE_SLEEPING -> CORE_PENDING` memanggil `RemoteWake` masuk ke teras dalaman, baru tetapkan `CORE_NOTIFIED` selepas backend menerima. Pengeluar yang berlanggar dengan `CORE_PENDING` menunggu pengesahan ini ditetapkan, tidak akan menganggap pengesanan belum dihantar sebagai telah diberitahu; kegagalan bahangupan akan memulihkan tepi kepada `CORE_SLEEPING`, pengeluar seterusnya (atau percubaan semula pihak pemanggil) akan memulakan bahangupan semula. Pengguna `prepare_sleep` dahulu masuk keadaan tidur (operasi ini termasuk penulisan semula penapis tulis seluruh proses), kemudian semak semula giliran, hanya jika benar-benar tiada kerja baru dibenarkan menggantung; selepas menggantung kembali, panggil `finish_sleep`. `WakeMatrix<R>` menyimpan satu gerbang selaras baris kekangan yang berasingan bagi setiap teras, boleh bina keadaan secara bebas melalui `new`, atau kongsi `CoreState` penjalan melalui `new_with_state`.
- Pelaksanaan jarak jauh `!Send` future: kekangan bagi `SpawnClient::spawn_on` ialah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`; persekitaran penutupan dan output perlu merentasi bebenang, tetapi future yang dibina oleh penutupan dalam teras sasaran boleh jadi `!Send` dan boleh memegang `Rc`, `Cell`, `RefCell`. Teras sasaran melaksanakan penutupan selepas bebenang memasuki `CoreContext`, dan menjadualkan future menggunakan `try_spawn_local`; panik ditangkap dan ditukar kepada `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`, iaitu pemegang berasaskan saluran satu nilai tanpa kunci `hio_queue::Oneshot`; teras sasaran menerbitkan hasil tanpa mengunci, dan penantian boleh dilakukan dari teras asal, teras ketiga, atau pelaksana luaran. Membuang pemegang hanya menamatkan penantian, bukan membatalkan tugas. Tugas dimasukkan ke baris gilir dahulu sebelum dibangkitkan, jadi `spawn_on` mengembalikan `(RemoteJoinHandle<T>, Result<()>)`: lapisan luar hanya menandakan tidak dimasukkan ke baris gilir, lapisan dalam melaporkan hasil kebangkitan tugas yang telah dimasukkan. Jika kebangkitan gagal, `MeshError::WakeFailed` dikembalikan; tugas masih berada dalam peti masuk, pemegang masih sah; pihak pemanggil menggunakan `SpawnClient::notify` untuk cuba membangkitkan semula, kemudian `await` pemegang seperti biasa untuk mendapatkan hasil, tanpa perlu menghantar semula dan hasil tidak akan hilang.
- Bekas pemecahan simetri: `Sharded<T>` membina satu salinan perkhidmatan `!Send` pada bebenang eksklusif bagi setiap teras; `invoke_on` / `invoke_on_all` / `map_reduce` membuat panggilan merentasi teras dan mengumpulkan hasil; `stop` mengosongkan tugas dahulu sebelum mengitar semula secara berperingkat. `invoke_on` hanya menghantar satu kebangkitan: selepas tugas ditulis ke `SpawnInbox` kepingan tersebut, pembangkit akar milik kepingan itu menandakan Future sasaran dan membangkitkan gelung secara serentak; gelung kepingan dan isyarat berhenti berkongsi slot kebangkitan dalaman tanpa kunci yang sama, iaitu `WakeSlot`; apabila pembangkit lama digantikan, kotak lama hanya digantung pada senarai terurai dan dilepaskan semasa pemusnahan slot. Permulaan dalam tiga peringkat: `start_with` memulakan dengan parameter unit; `start_with_arg` menerima parameter bagi setiap teras; `start_with_enter` memasang pelindung kemasukan yang hidup bersama bebenang kerja sehingga penutupan selepas pemacu diwujudkan, menggantikan `init` dan semua panggilan; `start_with_enter_tick` membolehkan pelaksana kepingan mewarisi skala pemasa masa jalanan pihak pemanggil. `core_cnt`, `stop` dan `stop_blocking` masing-masing menyemak bilangan kepingan serta penutupan asinkron atau sinkron.
- Pengagihan soket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` menetapkan bilangan teras, kapasiti gelang, matriks kebangkitan, dan strategi pemilihan; `split` memberikan setiap teras satu `SockCorePort`, `Arc<CoreLoadTable>` yang dikongsi, dan `Arc<WakeMatrix<R>>`. `CoreLoadTable` mengandungi satu `AtomicU32` yang dijajarkan pada baris cache bagi setiap teras; `SelectPolicy::PowerOfTwo` hanya melakukan dua bacaan longgar dan memilih sasaran dalam masa malar, `RoundRobin` menggunakan kursor peribadi port, `LeastLoaded` melakukan imbasan linear; sumber rawak ialah `fastrand::Rng` dengan benih diberikan oleh pihak pemanggil. Setiap pengagihan bermula dengan `OwnedConnGuard::acquire` untuk menempah slot beban sasaran; apabila gelang penuh, dibatalkan, atau ditutup, ia digulung balik secara automatik semasa pemusnahan sampul. Teras sasaran memperoleh `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`; kiraan beban dikekalkan sepanjang hayat soket, dan selepas pengawal dilepaskan, kiraan teras tersebut dikurangkan sebanyak satu, serta diset kepada sifar jika tiada sambungan lain. `dispatch_to` menghantar terus ke teras yang ditentukan, manakala `try_recv_envelope_from` mengambil `SockEnvelope<S>` berserta pengawalnya; `new_from_remote_li` membina pengagih secara terus menggunakan pemegang kebangkitan bagi setiap teras, dan `load_table` / `wake_gate` / `has_pending` disediakan untuk pertanyaan oleh bebenang kerja.

## Susun atur fail

- `src/lib.rs`: deklarasi modul, eksport semula akar crate, dokumentasi peringkat crate dan kekangan lint global.
- `src/error.rs`: cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan titik hujung setiap teras `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle pengeluar `MpscPush`.
- `src/wake.rs`: tepi empat keadaan `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` dan `RemoteJoinHandle` berdasarkan `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` ialah bekas pembahagian simetri yang mengandungi peti masuk bagi setiap kepingan, slot kebangkitan, jabat tangan permulaan, isyarat pemberhentian, dan kitar hayat bebenang kerja; had bawah timbunan bebenang kerja selaras dengan masa pelaksanaan.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrasi lengkap pelaksanaan jauh future `!Send` dan pengagihan soket mengikut teras.

## Penggunaan dan antaramuka

Contoh lengkap yang boleh dijalankan berikut sepadan dengan `examples/spawn_dispatch.rs`:

```rust
//! Jalankan future `!Send` pada teras kerja, dan sebarkan soket antara teras dalam mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Teras kerja yang menerima turunan jarak jauh.
const SPAWN_CORE: usize = 0;

/// Bilangan soket yang diserahkan kepada penyebar.
const CONN_CNT: usize = 16;

/// Bilangan teras yang dicover oleh penyebar.
const CORE_CNT: usize = 3;

/// Kapasiti gelung: setiap soket yang disebarkan boleh ditampung, tiada gulung balik kerana giliran penuh.
const RING_CAP: usize = CONN_CNT;

/// Bajet kerja dan tugas yang diproses oleh benang kerja setiap pusingan.
const BUDGET: usize = 32;

/// Soket linear simulasi: bukan `Copy`, jadi dipindahkan seperti penerang sebenar semasa disebarkan.
struct MockUnboundSock {
  /// Pengecam unik sebagai pengganti penerang fail.
  fd_id: usize,
}

/// Alamat rakan lawan deterministik yang diterbitkan daripada pengecam soket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Pendayung bangun disokong oleh saluran tanpa sempadan.
///
/// Bangunan yang dikeluarkan antara semak semula tidur dan gantung akan kekal dalam giliran, maka
/// benang kerja tidak akan tersekat pada notifikasi yang telah berlaku.
#[derive(Clone)]
struct ParkWake {
  /// Bangunkan benang kerja yang telah digantung.
  tx: Sender<()>,
}

impl ParkWake {
  /// Cipta hujung penerima yang dipegang oleh benang kerja dan pendayung yang sepadan.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Cipta pendayung untuk teras yang tidak pernah digantung.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Penggerak bangun tugas tempatan yang membebasan benang yang menunggu.
struct ThreadWake {
  /// Benang yang tersekat dalam `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Jalankan `fut` pada benang pemanggil sehingga selesai.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Kosongkan kerja turunan dan tugas tempatan untuk satu teras, sehingga `stop` ditetapkan.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` laksanakan kerja berbaris dahulu, kemudian di bawah penghalang penuh gerbang tidur
    // semak semula peti masuk dan giliran tempatan, baru dibenarkan untuk menggantung.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Jalankan future `!Send` pada `SPAWN_CORE` dan tunggu hasilnya.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Hasil lapisan dalam melaporkan hasil kebangkitan bagi tugas yang telah dimasukkan ke dalam baris; walaupun kebangkitan perlu dicuba semula, pemegangnya tetap sah.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dua pemboleh ubah setempat `Rc<Cell>` menjadikan future ini `!Send`; kedua-duanya hanya
      // dicipta dan digunakan di teras kerja, tidak sekali-kali di benang pemanggil.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Bebaskan benang kerja yang digantung, kitarannya akan memerhati tanda berhenti.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Sebarkan soket simulasi dengan pilihan rawak dua kali, dan semak pelepasan beban.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Teras 0 berkhidmat sebagai penerima: setiap soket dipilih oleh rawak dua kali
  // strategikan, dan dipindahkan melalui gelung berarah teras sasaran.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Setiap port mengosongkan soket yang dihantar ke terasnya sendiri.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Buang soket yang diterima, bebaskan semua penjaga, dan sifar-kan jadual beban.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Latar belakang reka bentuk

Komunikasi rentas teras mempunyai dua amalan biasa: berkongsi satu giliran global, atau membina saluran berasingan bagi setiap pasangan teras. Giliran global memerlukan penyegerakan global, semakin banyak teras semakin berat perebutan; saluran berasingan mengehadkan perebutan antara sepasang teras, tetapi memori slot bagi `core_cnt²` gelung mungkin jauh melebihi trafik komunikasi sebenar. `hio_mesh` mengekalkan sifat bebas kunci saluran berasingan, pada masa yang sama melambatkan alokasi slot ke penulisan pertama: kos tetap hanyalah `core_cnt²` kepala gelung dan `core_cnt` gerbang bahangupan, kos sebenar meningkat mengikut pasangan berarah aktif. Pasangan teras menganggur tidak mengaloikasi slot dan tidak menghasilkan perebutan baris kekangan.

Reka bentuk tepi tidur ditargetkan kepada ketidaksimetrian kos kedua-dua belah. Pengeluar bagi setiap mesej hanya laksanakan sekali `light_barrier` dan sekali bacaan keadaan, sasaran `CORE_RUNNING` atau `CORE_NOTIFIED` tidak mencetuskan panggilan sistem; pengguna setiap gantung hanya laksanakan sekali `heavy_barrier`, dan menggunakan semak semula giliran setelah masuk keadaan tidur untuk menutup tingkap kehilangan bahangupan。Hanya pengeluar yang mengesan daripada `CORE_SLEEPING` kepada `CORE_PENDING` yang memanggil bahangupan backend, terbitkan `CORE_NOTIFIED` selepas backend menerima; kegagalan akan memulihkan kepada `CORE_SLEEPING`, notifikasi pengeluar seterusnya akan memulakan bahangupan semula. Pengeluar yang berlanggar dengan pengesanan dalam peralihan `CORE_PENDING` akan menunggu ia ditetapkan sebelum membuat keputusan, maka tiada tepi「telah dikesan tetapi tidak pernah dihantar」yang dianggap telah diberitahu. Gerbang diisi baris kekangan secara berasingan mengikut teras, notifikasi satu pengeluar tidak akan membuat keadaan tidur teras bersebelahan tidak sah。

Penempatan soket menggunakan pemilihan rawak dua pilihan: setiap kali hanya kiraan longgar dua teras dibaca dan yang lebih ringan dipilih, tanpa memerlukan kunci global mahupun snapshot atom semua teras. Pembilang `CoreLoadTable` masing-masing bebas, dan hasil pemilihan hanya petunjuk penempatan bukan titik penyegerakan; ketepatan sebenar dijamin oleh `OwnedConnGuard`, dengan gelung penuh, pembatalan dan penutupan semuanya melakukan rollback ke atas pendudukan tepat sekali semasa pemusnahan sampul. Keadaan pemilih kekal bersama port pada teras tempatan; `PowerOfTwo` dan `RoundRobin` berlangsung dalam masa malar, manakala `LeastLoaded` ialah imbasan linear.
