# hio_mesh

Lapisan komunikasi lintas-core runtime hio, ditujukan untuk runtime multi-core berbasis memori bersama dan terikat thread. Ia memelihara satu saluran satu-pengirim-satu-penerima berarah untuk setiap pasang core, memelihara satu inbox per core yang dapat ditulis konkuren oleh pengirim eksternal, dan menggunakan tepi tidur untuk mengoordinasikan pembangunkan lintas-core.

Di atas saluran dan kotak masuk, tersedia tiga subsistem: `SockDispatcher` mendistribusikan soket tak terikat yang diterima dari sisi listener ke berbagai inti berdasarkan beban; `SpawnHub` membangun kotak masuk per inti dan memecahnya menjadi worker dan client, `SpawnClient::spawn_on` mengirimkan future `!Send` ke inti yang ditunjuk untuk dieksekusi; `Sharded<T>` menyimpan satu instansi layanan `!Send` di thread eksklusif untuk setiap inti, dan menyediakan antarmuka panggilan lintas inti. `Sharded` langsung menggunakan `SpawnInbox` dan slot pembangkit `WakeSlot` di dalam setiap partisi, tanpa melewati `SpawnHub` atau `WakeMatrix`. Semua jalur ini hanya memindahkan kepemilikan, tanpa berbagi status tugas.

## Fitur Inti

- Matriks SPSC directed dengan alokasi lazy: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya mengalokasikan `core_cnt²` header `CachePad<LazySpscRing<T>>`, array slot baru dialokasikan saat penulisan pertama. Pasangan directed yang tidak berkomunikasi dan diagonal yang tidak terpakai tidak memakan memori slot. `CachePad` selaras 128 byte di x86_64 dan aarch64, pasangan directed yang bersebelahan tidak saling bersaing pada cache line. Matriks bersifat `!Sync`, `split` memotong `CoreEndpoint` unik per core; endpoint bersifat `Send` tetapi `!Sync`, menjamin setiap ring hanya memiliki satu thread produsen dan satu thread konsumen.
- Kotak masuk MPSC tersegmentasi tanpa kotak: `MpscInbox<T>` menyimpan nilai langsung menggunakan `hio_queue::MpscSeg<T>`; sebelum antrean pertama kali, tidak ada alokasi. Pada lalu lintas stabil, blok 64 slot digunakan ulang dan dua blok cadangan dipertahankan, sehingga setiap pesan tidak lagi dibungkus ke dalam kotak. Saat memasukkan ke antrean, `pending_cnt.fetch_add(1, Release)` dijalankan terlebih dahulu lalu nilai ditulis; pemeriksaan ulang di tepi kondisi tidur tidak akan melewatkan elemen yang sedang dipublikasikan. Setelah `try_pop` mengambil nilai, `fetch_sub(1, Release)` dijalankan; saat menemui elemen yang telah ditempati tetapi belum dipublikasikan, proses melakukan backoff alih-alih busy-wait, dan `trim_spare` dapat mengembalikan blok cadangan. Handle produsen `MpscPush<'_, T>` dan `InboxTx<T>` mengimplementasikan `Sync` untuk mendukung penulisan bersama oleh banyak produsen. `InboxRx<T>` dan `MpscInbox` menyediakan `recv_async` dan `drain_async` tanpa polling melalui slot pembangkit tanpa kunci berukuran satu byte, `InboxWaker`.
- Pembangunkan tepi tidur: `CoreWakeGate<R>` mengoordinasikan kedua sisi dengan empat status `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mesin status menggunakan ulang `hio_queue::SleepGate`, selaras dengan eksekutor dan komponen hio lainnya membentuk satu tepi Dekker yang sama. Pengirim mempublikasikan pesan terlebih dahulu, setelah `light_barrier` membaca status; hanya tepi sempit `CORE_SLEEPING -> CORE_PENDING` yang memanggil `RemoteWake` untuk masuk ke kernel, dan `CORE_NOTIFIED` hanya diset setelah backend menerima. Pengirim yang menemui `CORE_PENDING` menunggu klaim ini selesai, tidak menganggap klaim yang belum tersampaikan sebagai sudah diberitahu; jika pembangunkan gagal, tepi dikembalikan ke `CORE_SLEEPING`, dan pengirim berikutnya (atau pemanggil yang mengulang) akan menginisiasi pembangunkan ulang. Konsumen `prepare_sleep` terlebih dahulu masuk ke status tidur (operasi ini secara bawaan menyegarkan buffer tulis seluruh proses), lalu ulang-periksa antrean; hanya jika benar-benar tidak ada kerja yang baru diizinkan untuk tidur; setelah kembali dari tidur, panggil `finish_sleep`. `WakeMatrix<R>` menyimpan satu gate berlawanan cache-line per core, dapat dibuat independen dengan `new`, atau berbagi `CoreState` eksekutor dengan `new_with_state`.
- Ekskusi remote future `!Send`: batasan `SpawnClient::spawn_on` adalah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`; lingkungan closure dan output-nya harus lintas thread, tetapi future yang dibangun closure di dalam inti target boleh berupa `!Send` dan dapat memegang `Rc`, `Cell`, atau `RefCell`. Setelah thread memasuki `CoreContext`, inti target mengeksekusi closure dan menjadwalkan future dengan `try_spawn_local`; panic ditangkap dan diubah menjadi `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`, yang berbasis saluran satu nilai tanpa kunci `hio_queue::Oneshot`; saat inti target memublikasikan hasil, tidak ada penguncian, sehingga penantian dapat dilakukan di inti asal, inti ketiga, atau eksekutor eksternal. Membuang handle hanya menghentikan penantian, bukan membatalkan tugas. Tugas dimasukkan ke antrean terlebih dahulu baru kemudian dibangkitkan. Oleh karena itu, `spawn_on` mengembalikan `(RemoteJoinHandle<T>, Result<()>)`: lapisan luar hanya menandakan belum dimasukkan ke antrean, lapisan dalam melaporkan hasil pembangkitan tugas yang sudah dimasukkan. Jika pembangkitan gagal, dikembalikan `MeshError::WakeFailed`; tugas tetap berada di kotak masuk dan handle tetap valid. Pemanggil dapat menggunakan `SpawnClient::notify` untuk mencoba membangkitkan ulang, lalu tetap melakukan await pada handle untuk mendapatkan hasil tanpa perlu mengirim ulang, dan hasil tidak akan hilang.
- Kontainer partisi simetris: `Sharded<T>` membangun satu instansi layanan `!Send` di thread eksklusif untuk setiap inti. `invoke_on` / `invoke_on_all` / `map_reduce` melakukan panggilan lintas inti dan mengumpulkan hasil; `stop` mengosongkan tugas terlebih dahulu lalu mengambil alih satu per satu. `invoke_on` hanya mengirimkan satu pembangkitan: setelah tugas ditulis ke `SpawnInbox` partisi tersebut, pembangkit akar milik partisi itu secara bersamaan menandai Future target dan membangkitkan loop. Loop partisi dan sinyal berhenti berbagi slot pembangkit internal tanpa kunci yang sama, `WakeSlot`; saat mengganti pembangkit lama, kotak lama hanya digantung ke linked list pensiun dan dilepaskan saat slot tersebut dihancurkan. Titik masuk startup dibagi tiga tingkatan: `start_with` memulai dengan parameter satuan, `start_with_arg` menerima parameter per inti, `start_with_enter` memasang penjaga masuk yang bertahan selama thread kerja aktif hingga keluar setelah driver dibuat, menimpa `init` dan semua panggilan; `start_with_enter_tick` membuat eksekutor partisi menggunakan skala timer yang sama dengan runtime pemanggil. `core_cnt`, `stop`, dan `stop_blocking` masing-masing untuk menanyakan jumlah partisi serta menutup secara asinkron atau sinkron.
- Distribusi soket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` menetapkan jumlah inti, kapasitas ring, matriks pembangkit, dan kebijakan pemilihan. `split` memberikan setiap inti satu `SockCorePort`, `Arc<CoreLoadTable>` yang dibagikan, dan `Arc<WakeMatrix<R>>`. `CoreLoadTable` berisi `AtomicU32` yang sejajar baris cache per inti; `SelectPolicy::PowerOfTwo` hanya melakukan dua pembacaan longgar dan memilih target dalam waktu konstan, `RoundRobin` menggunakan kursor privat per port, `LeastLoaded` melakukan pemindaian linear; sumber acak adalah `fastrand::Rng` dengan seed yang diberikan oleh pemanggil. Setiap distribusi dimulai dengan `OwnedConnGuard::acquire` untuk menempati slot beban target; jika ring penuh, dibatalkan, atau ditutup, penempataan akan dirollback otomatis saat envelope dihancurkan. Inti target memperoleh `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`; selama soket masih aktif, penghitung beban dipertahankan; setelah penjaga dilepaskan, penghitung inti tersebut dikurangi satu, dan kembali ke nol jika tidak ada koneksi lain. `dispatch_to` mengirimkan langsung ke inti yang ditunjuk; `try_recv_envelope_from` mengambil kembali `SockEnvelope<S>` beserta penjaganya; `new_from_remote_li` membangun dispatcher langsung menggunakan handle pembangkit per inti; `load_table` / `wake_gate` / `has_pending` tersedia untuk kueri thread kerja.

## Tata letak berkas

- `src/lib.rs`: deklarasi modul, re-ekspor root crate, dokumentasi level crate dan constraint lint global.
- `src/error.rs`: setiap cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle produsen `MpscPush`.
- `src/wake.rs`: tepi tidur empat-status `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, dan `RemoteJoinHandle` berbasis `hio_queue::Oneshot`.
- `src/sharded/`: kontainer partisi simetris `Sharded<T>`, berisi kotak masuk per partisi, slot pembangkit, jabat tangan startup, sinyal berhenti, dan siklus hidup thread kerja; batas bawah tumpukan thread kerja sesuai dengan runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demo lengkap eksekusi remote `!Send` future dan distribusi socket per core.

## Penggunaan dan antarmuka

Berikut contoh lengkap yang dapat dieksekusi sesuai `examples/spawn_dispatch.rs`:

```rust
//! Menjalankan `!Send` future di worker core, dan mendistribusikan socket antar core mesh.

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

/// Menerima worker core yang diturunkan secara remote.
const SPAWN_CORE: usize = 0;

/// Jumlah socket yang diserahkan ke dispatcher.
const CONN_CNT: usize = 16;

/// Jumlah core yang dicakup oleh dispatcher.
const CORE_CNT: usize = 3;

/// Kapasitas ring: cukup menampung setiap socket yang didistribusikan, tidak akan rollback karena antrean penuh.
const RING_CAP: usize = CONN_CNT;

/// Anggaran job dan task yang diproses worker thread per putaran.
const BUDGET: usize = 32;

/// Socket linear simulasi: bukan `Copy`, sehingga saat didistribusikan dipindahkan seperti deskriptor asli.
struct MockUnboundSock {
  /// Identitas unik pengganti file descriptor.
  fd_id: usize,
}

/// Alamat peer deterministik yang diturunkan dari identifikasi socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle pembangunkan yang didukung saluran tanpa batas.
///
/// Pembangunkan yang dikirim antara ulang-pemeriksaan tidur dan sleep akan tetap berada di antrean, sehingga
/// worker thread tidak akan blocking pada notifikasi yang sudah terjadi.
#[derive(Clone)]
struct ParkWake {
  /// Membangunkan worker thread yang sedang sleep.
  tx: Sender<()>,
}

impl ParkWake {
  /// Membuat receiver yang dipegang worker thread beserta handle-nya.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Membuat handle untuk core yang tidak pernah sleep.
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

/// Wakener task lokal yang membangunkan thread yang sedang menunggu.
struct ThreadWake {
  /// Thread yang blocking di `block_on`.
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

/// Menggerakkan `fut` di thread pemanggil hingga selesai.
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

/// Menguras job turunan dan task lokal untuk satu core hingga `stop` diset.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` terlebih dahulu menjalankan job yang mengantre, lalu di bawah barrier penuh gate tidur
    // ulang-periksa inbox dan antrean lokal, baru setelah itu diizinkan untuk sleep.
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

/// Menjalankan `!Send` future di `SPAWN_CORE` dan menunggu hasilnya.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Lapisan dalam melaporkan hasil pembangkitan tugas yang sudah dimasukkan ke antrean; meskipun perlu mencoba pembangkitan ulang, handle tetap valid.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dua variabel lokal `Rc<Cell>` membuat future ini menjadi `!Send`; keduanya hanya
      // dibuat dan digunakan di worker core, tidak pernah di thread pemanggil.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Membangunkan worker thread yang sedang sleep agar loop-nya dapat mengamati flag stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Mendistribusikan socket simulasi dengan pemilihan acak power-of-two, dan memeriksa pelepasan beban.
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

  // Core 0 bertindak sebagai acceptor: setiap socket dipilih oleh acak
  // power-of-two, lalu dipindahkan melalui ring berarah target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Setiap port menguras socket yang dituju ke core-nya.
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

  // Membuang socket yang diterima, membebaskan semua guard, dan mengatur ulang tabel beban ke nol.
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

## Latar Belakang Desain

Komunikasi lintas-core memiliki dua pendekatan umum: berbagi satu antrean global, atau membangun saluran independen untuk setiap pasang core. Antrean global membutuhkan sinkronisasi global; semakin banyak core, semakin berat contention-nya; saluran independen membatasi contention pada satu pasang core, tetapi memori slot untuk `core_cnt²` ring bisa jauh melebihi volume komunikasi aktual. `hio_mesh` mempertahankan sifat tanpa kunci saluran independen, sekaligus menunda alokasi slot hingga penulisan pertama: biaya tetap hanya `core_cnt²` kepala ring dan `core_cnt` gate pembangunkan; biaya aktual tumbuh seiring pasangan terarah yang aktif. Pasangan core yang idle tidak mengalokasikan slot dan tidak menimbulkan contention cache line.

Desain tepi tidur ditujukan untuk asimetri biaya di kedua sisi. Pengirim hanya mengeksekusi satu `light_barrier` dan satu baca status per pesan; target `CORE_RUNNING` atau `CORE_NOTIFIED` tidak memicu system call; konsumen hanya mengeksekusi satu `heavy_barrier` per sleep, dan menutup jendela lost-wake dengan ulang-periksa antrean setelah masuk ke status tidur. Hanya pengirim yang mengklaim dari `CORE_SLEEPING` ke `CORE_PENDING` yang memanggil pembangunkan backend, dan `CORE_NOTIFIED` baru dipublikasikan setelah backend menerima; jika gagal, kembali ke `CORE_SLEEPING`, dan notifikasi pengirim berikutnya akan menginisiasi pembangunkan ulang. Pengirim yang menemui klaim `CORE_PENDING` yang sedang dalam perjalanan akan menunggu hingga selesai sebelum memutuskan, sehingga tidak akan ada tepi di mana klaim yang sudah dibuat tapi belum tersampaikan dianggap sudah diberitahu. Gate di-pad per cache-line secara independen per core, sehingga notifikasi satu pengirim tidak akan menginvalikan status tidur core tetangga.

Penempatan socket menggunakan seleksi acak kedua: setiap kali hanya membaca dua penghitung relaxed dua core dan memilih yang lebih ringan, tidak memerlukan lock global, tidak memerlukan snapshot atomik semua core. Penghitung di `CoreLoadTable` masing-masing independen, hasil seleksi hanya sebagai hint penempatan bukan titik sinkronisasi; kebenaran sebenarnya dijamin oleh `OwnedConnGuard`, ring penuh, cancel, dan tutup akan rollback tepat satu kali okupasi saat amplop di-drop. State selector tetap di core lokal bersama port, `PowerOfTwo` dan `RoundRobin` berwaktu konstan, `LeastLoaded` berupa pemindaian linier.
