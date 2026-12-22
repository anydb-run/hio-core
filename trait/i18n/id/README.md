[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Lapisan kontrak murni untuk runtime hio, mencakup penyerahan buffer, scatter-gather, pemrosesan batch datagram, topologi perangkat keras, wake lintas core, serta antarmuka platform, protokol, dan driver file.

Buffer harus tetap dipegang selama syscall berbasis completion sedang berlangsung. Oleh karena itu, `IoBuf` membongkar buffer menjadi token kepemilikan serta alamat dan panjang yang diperlukan kernel, lalu buffer dipulihkan dari token setelah panggilan kembali.

Token dengan layout yang sama langsung menimpa buffer heap asli; pembongkaran dan pemulihan tidak menimbulkan alokasi tambahan. Jika layout token berbeda, digunakan tabel token terpisah, dan elemen yang sudah dibongkar dipulihkan saat unwinding.

## Fitur inti

- Tanpa dependensi eksternal: hanya menggunakan pustaka standar; error dan diagnostik ditulis secara manual agar dapat diteruskan secara transparan oleh lapisan atas.
- Satu buffer tanpa alokasi tambahan: pembongkaran `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`, dan frame berukuran tetap kustom hanya menyerahkan kepemilikan.
- Penulisan ulang kontainer secara in-place: `Vec<B>` dan `Box<[B]>` langsung menimpa buffer heap asli jika token dan elemen memiliki layout yang sama; tabel token hanya dialokasikan secara terpisah jika layout-nya berbeda. Jika unwinding akibat panic terjadi di tengah pembongkaran, token yang telah dibuat akan dipulihkan dan elemen tidak bocor.
- Tanpa cabang platform: tidak ada kompilasi kondisional berbasis platform; probing, pinning core, dan wake diimplementasikan oleh backend masing-masing sistem.
- Ekspor jalur tunggal: semua tipe publik diimpor langsung dari root crate, misalnya `hio_trait::UdpBatch`.
- Asersi layout pada waktu kompilasi: `assert_size!` dan `assert_align!` digunakan untuk mematok ukuran byte dan alignment struktur penting.

## Penggunaan dan antarmuka

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Demonstrasi lengkap tersedia di [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Antarmuka

Trait buffer, scatter-gather, dan pemrosesan batch semuanya bersifat `unsafe`: implementer harus menjamin alamat tetap stabil selama masa peminjaman, dan token memegang kepemilikan alokasi secara utuh.

### Penyerahan buffer

`IoBuf` adalah buffer hanya-baca.

- `as_init`: prefiks yang telah diinisialisasi.
- `buf_ptr` / `buf_len` / `is_empty`: alamat dan panjang prefiks, serta pemeriksaan apakah prefiks kosong.
- `into_raw`: membongkar buffer menjadi token kepemilikan, alamat, dan panjang.
- `from_raw`: memulihkan buffer dari token, sekaligus menerima token yang dihasilkan oleh jalur pembongkaran baca maupun tulis.

`IoBufMut` adalah buffer yang dapat ditulis dan mewarisi `IoBuf` serta `SetLen`.

- `as_uninit`: view yang belum diinisialisasi untuk seluruh kapasitas.
- `buf_mut_ptr` / `buf_cap`: alamat yang dapat ditulis dan kapasitas total.
- `into_raw_mut`: membongkar buffer menjadi token, alamat yang dapat ditulis, dan kapasitas keseluruhan.

`SetLen` menyesuaikan panjang bagian yang telah diinisialisasi dan terlihat.

- `set_len`: panjang baru tidak boleh melebihi kapasitas, dan byte di bawah panjang tersebut harus sudah diinisialisasi; buffer tanpa kapasitas tersisa tetap menampilkan seluruh segmen.

`IoBuf` diimplementasikan untuk `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]`, dan `&'static str`; `IoBufMut` dan `SetLen` hanya diimplementasikan untuk tiga tipe pertama.

### Scatter-gather

`IoSliceRaw` dan `IoSliceMutRaw` adalah entri `#[repr(C)]` yang sesuai dengan `iovec`, dan masing-masing menyediakan konstanta entri kosong `EMPTY`; `WSABUF` memiliki layout berbeda sehingga harus dikonversi per field.

`IoVecBuf` adalah vektor buffer hanya-baca.

- `vec_len` / `total_len`: jumlah elemen dan jumlah panjang yang telah diinisialisasi.
- `into_raw_vec`: menulis `min(vec_len, dst_li.len())` entri dan mengembalikan jumlah yang ditulis.
- `from_raw`: memulihkan kontainer dari token.

`IoVecBufMut` adalah vektor buffer yang dapat ditulis.

- `vec_len` / `total_cap`: jumlah elemen dan jumlah kapasitas.
- `into_raw_mut_vec`: menulis `min(vec_len, dst_li.len())` entri yang dapat ditulis.
- `from_raw`: memulihkan kontainer dari token.
- `set_vec_len`: membagi panjang total secara berurutan dan mengatur elemen berikutnya ke nol.

`[B; N]` menempatkan token di stack; `Vec<B>` dan `Box<[B]>` menulis ulang secara in-place jika token dan elemen memiliki layout yang sama, serta hanya membuat tabel token terpisah jika layout-nya berbeda.

### Pemrosesan batch datagram

`UdpBatch` adalah batch datagram yang dikirim dalam satu panggilan.

- `batch_len` / `batch_cap`: jumlah datagram saat ini dan jumlah slot maksimum.
- `into_raw_batch`: menulis entri payload dan alamat tujuan secara bersamaan; jumlah yang ditulis adalah nilai minimum dari `batch_len`, tabel payload, dan tabel alamat.
- `from_raw_batch`: memulihkan batch dari token.

`UdpBatchMut` adalah batch datagram yang diterima dalam satu panggilan.

- `batch_len` / `batch_cap`: jumlah slot dan jumlah slot maksimum.
- `into_raw_mut_batch`: menulis entri payload yang dapat ditulis.
- `from_raw_mut_batch`: memulihkan batch dari token.
- `set_batch_len`: menerapkan metadata secara berurutan, mengatur slot ekor yang tidak dilaporkan ke nol, dan tidak mengubah `batch_len`.

`UdpPktMeta` adalah metadata completion untuk satu datagram.

- `addr`: alamat sumber saat menerima atau alamat tujuan saat mengirim.
- `len`: panjang payload.
- `gso_seg`: ukuran byte segmen yang dilaporkan oleh offload sisi penerima, bukan jumlah segmen.
- `ecn`: bit explicit congestion notification pada datagram.

### Topologi perangkat keras dan pinning core

`Topology` mendeskripsikan core logis yang tersedia bagi proses dan memilih target pinning core berdasarkan kebijakan penempatan.

- `probe`: memeriksa topologi mesin lokal.
- `allowed_cpu_li`: himpunan bagian core tempat proses dapat berjalan, yang telah mencerminkan pembatasan `cpuset` kontainer dan `taskset`.
- `select_core_li`: memilih paling banyak `cnt` core berdasarkan `Placement`; mengembalikan daftar kosong jika `cnt` bernilai 0 atau himpunan core yang tersedia kosong.
- `pin_current` / `pin_verify`: memasang thread saat ini ke core yang ditentukan, lalu membacanya kembali untuk verifikasi.

`Placement` secara default menggunakan `PerfCoreFirst`: pertama mengambil semua thread utama core performa, lalu thread utama core efisiensi, dan terakhir menambahkan sibling hyperthread dari kedua jenis core hingga mencukupi; `Auto` mengisi semua core fisik terlebih dahulu lalu menggunakan core sibling tanpa membedakan core besar dan kecil; `PinList` mempertahankan urutan pemanggil, membuang nomor di luar himpunan yang tersedia, dan hanya mempertahankan kemunculan pertama dari nomor yang duplikat.

`CpuInfo` mencatat `id`、`kind` (`Perf` / `Eff`)、`numa`, dan `smt_group`; thread pada core fisik yang sama berbagi `smt_group`. `CoreId` dan `NumaId` adalah tipe identifier yang sesuai.

### Wake lintas core dan tiket destruksi

Setiap core memiliki status tugas `!Send` miliknya secara eksklusif, dan core lain maupun thread eksternal tidak dapat membebaskannya. `DropTicket` hanya mengirimkan pointer beserta fungsi pelepasannya kembali ke core pembuat, untuk dieksekusi oleh thread core tersebut.

- `RemoteWake`: `wake` menginterupsi event loop core target; `wake_from_core` secara default meneruskan ke `wake`, tetapi backend dapat mengkhususkannya agar menggunakan jalur pengiriman langsung.
- `DropReturn::send_ticket`: produsen mengirimkan tiket kembali ke core target; jika gagal, tiket dapat diambil kembali untuk dicoba lagi atau disimpan hingga core pemilik dapat dijangkau, baru kemudian dibebaskan.
- `WakeSink`: antrean tiket di sisi core target; `drop_return` mengambil handle produsen, `drain_ticket_li` mengeksekusi tiket satu per satu dan mengembalikan jumlahnya, sedangkan `has_pending` memungkinkan loop utama menentukan apakah antrean perlu dikosongkan. Closure harus mengeksekusi atau menyimpan tiket; membuangnya akan membocorkan alokasi yang dijaganya.
- `DropTicket`: `new` yang tidak aman membungkus pointer dan fungsi pelepasan, sedangkan `exec_on_owner` mengeksekusinya di core pemilik; tipe ini bukan `Copy` maupun `Drop`, tiket yang sama tidak dapat dieksekusi dua kali, dan membuangnya berarti kebocoran eksplisit, bukan pelepasan diam-diam di thread yang salah.

### Platform dan jaringan umum

`Platform` memilih backend satu kali dan mengaitkan `Topo`、`Wake`, serta `Driver`.

- `probe_topo`: memeriksa topologi perangkat keras.
- `new_driver`: membuat driver event loop dan handle wake berdasarkan `DriverCfg`; driver dikembalikan sebagai `Rc` dan tetap berada di thread yang membuatnya.

`IoDriver` dijalankan oleh thread satu core.

- `flush_submit`: mengirimkan operasi yang mengantre dan mengembalikan jumlah yang diserahkan ke kernel; jumlah yang dikirimkan pada setiap putaran ditentukan oleh `submit_all`.
- `submit_wait`: mengirimkan terlebih dahulu lalu menunggu completion; `None` menunggu hingga ada completion, wake, atau sinyal, sedangkan `Some` membatasi durasi penantian.
- `reclaim_idle`: hook reklamasi saat idle yang dipanggil sekitar sekali per detik, dengan implementasi default yang kosong.
- `local_wake`: mendapatkan handle wake untuk loop tersebut.

`DriverCfg` mendeskripsikan kapasitas ring dan berlaku umum untuk semua backend.

- Nilai default-nya adalah `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, dan `submit_all` `true`.
- `cq_mult` adalah kelipatan ukuran completion queue relatif terhadap submission queue; nilai lebih besar dari 1 dapat menampung completion yang tiba saat loop sedang sibuk.
- Jika `fixed_fd_cap` bernilai 0, registrasi deskriptor tetap dinonaktifkan dan backend kembali mengirimkan deskriptor untuk setiap operasi.
- Jika `submit_all` bernilai true, semua operasi yang mengantre dikirimkan pada setiap putaran; jika tidak, operasi dikirimkan secara bertahap dalam batch.

`NetDriver` di atas `IoDriver` hanya menetapkan kontrak mengenai handle dan buffer pool.

- Tipe terkait: `UnboundSock` yang dapat dipindahkan antar-thread, `Sock` dan `BufPool` yang dipegang driver, serta `ManagedBuf` yang diambil dari pool.
- `sock_open` / `sock_adopt`: yang pertama membuka dan mengonfigurasi handle yang belum terdaftar di thread tempat driver berada, dan `UnboundSock` yang dikembalikan dapat dipindahkan antar-thread; yang kedua mengambil alih handle di thread core target, dan setiap handle hanya dapat diambil alih satu kali.
- `sock_from_std_tcp` / `sock_from_std_udp`: mengambil alih handle pustaka standar yang sudah terhubung atau terikat tanpa membuka ulang deskriptor.
- `buf_pool_new`: membuat buffer pool berisi `buf_cap` buffer yang masing-masing berukuran `buf_len` byte.
- `sock_close`: menutup handle dan selesai setelah kernel membebaskan deskriptor.
- `sock_drop`: Kontrak destruksi sinkron, secara default langsung membuang handle. Destruksi lapisan atas memakainya untuk pelepasan tanpa alokasi pada thread pemanggil, tanpa mengantrikan tugas, dan tidak mensyaratkan event loop berjalan; backend dapat override untuk segera mengembalikan registry atau slot siap.

`Domain` bernilai `V4` / `V6`, dan `from_addr` mengambil family dari alamat. `SockType` bernilai `Stream` / `Dgram`. `SockCfg` mendeskripsikan opsi saat membuka: `reuse_addr`、`reuse_port`、`nodelay`、`snd_buf`、`rcv_buf`, dan `v6_only`; semuanya default nonaktif atau `None`, sehingga ditentukan oleh sistem.

### Protokol ortogonal dan driver file

`TcpDriver` menyediakan operasi byte stream di atas `NetDriver`.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: mengembalikan handle yang belum terdaftar beserta alamat peer; handle tersebut kemudian diambil alih oleh `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: yang kedua dapat membawa segmen payload pertama dalam handshake; backend yang tidak mendukungnya akan mengirim payload setelah koneksi selesai.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: yang terakhir langsung mengambil `ManagedBuf` dari pool dan tidak lagi mengembalikan jumlah byte.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: jika zero-copy tidak tersedia, operasi kembali ke pengiriman biasa, mengembalikan jumlah byte yang diserahkan ke kernel, dan tidak menjamin bahwa data tidak disalin.
- `tcp_shutdown`: melakukan half-close atau full-close sesuai `Shutdown`.

`AsDriverSock<D>` mengekspos driver dan handle dari pembungkus socket: `driver` mengembalikan `&Rc<D>`, sedangkan `driver_sock` mengembalikan `&D::Sock`.

`KtlsKey` menyimpan materi kunci untuk offload TLS kernel: `version`、`cipher`、`key`、`key_len`、`iv`、`iv_len`、`salt`, dan `seq`; `key_slice` / `iv_slice` hanya mengembalikan byte yang valid; `Debug` menyembunyikan kunci; destruktor mengosongkannya dengan penulisan volatile. `KtlsVersion` bernilai `Tls12` / `Tls13`, sedangkan `KtlsCipher` bernilai `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` menyediakan offload opsional: secara default `ktls_raw_fd` mengembalikan `None` dan `install_ktls` mengembalikan status tidak didukung; `&T` serta `&mut T` diteruskan secara otomatis.

`UdpDriver` menyediakan jalur asinkron maupun nonblocking.

- `udp_bind` / `udp_connect` / `udp_local_addr`; setelah terhubung, panggilan datagram terhubung yang lebih ringan dapat digunakan.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend dapat menerima lalu mengabaikannya; `gso_max_seg` adalah jumlah byte payload per segmen, dan nilai 1 menunjukkan bahwa fitur tidak tersedia.
- `udp_recv_from` / `udp_send_to`: satu datagram.
- `udp_recv_batch` / `udp_send_batch`: mengembalikan jumlah datagram, bukan jumlah byte.
- `udp_send_gso`: memotong payload menjadi segmen berurutan berdasarkan `seg_size` dan mengembalikan jumlah total byte payload, bukan jumlah segmen.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: hanya mencoba satu kali, dan hanya `WouldBlock` atau `EAGAIN` yang menghasilkan `None`.

`UdsDriver` menyatukan stream lokal berbasis path.

- `uds_bind`: membuat dan mengikat handle listening yang langsung dipegang oleh driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：Mengirim dan menerima daftar handle native secara atomik bersama pesan.

`WatchDriver` dan `MountWatchDriver` menggabungkan pemantauan sistem dan perubahan mount volume ke dalam satu loop event yang sama.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` dan `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` dan `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` dan `TtyDriver` menyediakan kontrak penerbitan proses dan mode terminal lintas platform, di mana `ProcSignal` mencakup `Interrupt`, `Terminate`, `Kill`, `Suspend`, dan `Resume`.

`FsDriver` menyediakan operasi file dan direktori di atas `IoDriver`.

- `direct_supported`: secara default `false`; pemanggil hanya mencoba `OpenOpt::direct` jika nilainya true.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: mengonsumsi handle, sehingga penggunaan setelah penutupan menjadi error kompilasi.
- `file_drop`: Kontrak destruksi sinkron, secara default langsung membuang handle. Saat destruksi `File`, ia memfasilitasi pelepasan tanpa alokasi pada thread pemanggil, membentuk jalur ganda dengan `file_close`; backend dapat override untuk mengembalikan deskriptor dan status lock secara sinkron.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` mendeskripsikan opsi pembukaan: `read`、`write`、`create`、`create_new`、`truncate`、`append`、`direct`、`no_cache`, dan `mode`; secara default tidak ada izin yang diminta, dan `mode` default-nya `0o666`. Jika backend tidak dapat memenuhi `direct`, pembukaan gagal tanpa buffering diam-diam; `no_cache` dapat diabaikan.

`SyncMode` bernilai `Data`、`Barrier`, dan `Full`; yang terakhir paling kuat. Jika kemampuan perangkat lebih lemah, flush terkuat yang tersedia akan dijalankan dan keberhasilan dilaporkan. `Advise` bernilai `DontNeed`、`Sequential`, dan `Random`.

`FileStat` berisi `size`、`is_file`、`is_dir`, dan `mtime_ns`; waktu modifikasi dinyatakan dalam nanodetik bertanda dan dapat mendahului epoch. `DirEntry` berisi `name`、`is_file`, dan `is_dir`; `name_str` mengembalikan `None` jika nama bukan UTF-8.

`AsDriverFile<D>` mengekspos `driver` dan `driver_file`. `SendFileDriver` mensyaratkan `TcpDriver` sekaligus `FsDriver`; `send_file_raw` mengirim rentang file ke handle stream dan mengembalikan jumlah byte yang ditransfer.

### Trait stream dan hook penjadwalan

Trait stream hanya meminjamkan kepemilikan; semua future yang dikembalikan tidak memiliki batasan `Send`, dan `use<..>` menangkap pinjaman secara presisi, sehingga tipe pembungkus dapat memegang `&mut` melintasi `.await`.

`AsyncReadRent` membaca secara berurutan ke buffer yang dimiliki.

- `read`: jika berhasil, `Ok(n)` berada dalam rentang `0..=buf_cap()`, dan `n` byte tersebut menjadi prefiks buffer yang telah diinisialisasi; `Ok(0)` menunjukkan input telah berakhir atau kapasitas tidak disediakan.
- `read_vec`: menulis secara berurutan lintas elemen, setara dengan menjalankan satu `read` pada buffer hasil penggabungan.
- `&mut T` diteruskan secara otomatis.

`AsyncWriteRent` menulis secara berurutan dari buffer yang dimiliki.

- `write`: satu panggilan melakukan paling banyak satu submission, dan short count merupakan kondisi normal; `Ok(0)` menunjukkan buffer kosong atau penerima tidak lagi menerima data.
- `write_vec`、`flush`、`shutdown`.
- `&mut T` diteruskan secara otomatis.

`AsyncReadAtRent` membaca pada offset dengan `&self` tanpa memajukan kursor file; `&T` dan `&mut T` sama-sama diteruskan.

`AsyncWriteAtRent` menulis pada offset dengan `&mut self` secara eksklusif untuk menghindari interleaving; `&mut T` diteruskan.

`AsyncReadManaged` meminjamkan window hanya-baca untuk menghindari penyalinan per byte.

- `fill_buf`: mengembalikan window yang dapat langsung dibaca; window kosong menunjukkan input telah berakhir, dan stream tidak dapat digerakkan lagi selama peminjaman.
- `consume`: mengeluarkan `amt` byte dari awal window sebelumnya; jumlahnya tidak boleh melebihi panjang window tersebut, dan implementasi dapat memotongnya atau mengalami panic.
- `&mut T` diteruskan secara otomatis.

`LocalSpawn` mengantrekan tugas yang di-box pada core pemiliknya; tugas tersebut tidak memiliki batasan `Send` dan dapat menangkap status single-thread seperti `Rc` serta `RefCell`; `&T` dan `Rc<T>` diteruskan.

`Clock` membaca nanodetik monotonik dari core pemiliknya; titik awalnya arbitrer dan hasil baca hanya dapat dibandingkan dengan hasil baca dari clock yang sama; `&T` dan `Rc<T>` diteruskan.

`ReclaimHook` berlangganan reklamasi idle frekuensi rendah dari loop; `on_reclaim` menerima `now_ns`, dan hook menentukan berapa banyak state yang dibebaskan; metode menerima `&self`, sehingga dapat didaftarkan langsung sebagai `Rc<dyn ReclaimHook>`; `&T` dan `Rc<T>` diteruskan.

### Error dan hasil

`BufResult<T, B>` adalah `(io::Result<T>, B)`; bahkan saat gagal, buffer tetap dikembalikan bersamanya, sehingga dapat langsung didestrukturisasi dengan `let (res, buf)`.

`TraitError` mencakup `Io`、`Unsupported`、`Canceled`、`Closed`、`InvalidLen { len, cap }`, dan `InvalidArg`, serta dapat dikonversi menjadi `io::Error`: `Io` diteruskan apa adanya, sedangkan varian lainnya masing-masing dipetakan ke `Unsupported`、`Interrupted`、`BrokenPipe`、`InvalidData`, dan `InvalidInput`.

`assert_size!` mematok ukuran byte pada waktu kompilasi: `assert_size!(T, 64)` tepat sama dengan 64, sedangkan `assert_size!(T <= 24)` hanya melarang ukuran melebihi 24.

`assert_align!` mematok alignment pada waktu kompilasi: `assert_align!(T, 64)` mensyaratkan alignment tepat 64 byte.
