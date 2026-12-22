[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Lapisan kontrak tulen runtime hio, merangkumi penyerahan penimbal, tabur-kumpul, pemprosesan kelompok datagram, topologi perkakasan, bangun merentas teras, serta antara muka platform, protokol dan pemacu fail.

Panggilan sistem berasaskan penyelesaian masih perlu memegang penimbal semasa belum selesai, jadi `IoBuf` memecahkan penimbal kepada token pemilik serta alamat dan panjang yang diperlukan kernel; selepas panggilan kembali, penimbal dipulihkan semula oleh token.

Token dengan susun atur sama terus menulis semula penimbal heap asal; penguraian dan pemulihan tidak menghasilkan peruntukan tambahan; apabila susun atur token berbeza, ia beralih kepada jadual token berasingan, dan memulihkan elemen yang telah dipisahkan semasa unwind.

## Ciri Teras

- Sifar kebergantungan luaran: hanya pustaka piawai; ralat dan diagnostik ditulis tangan, untuk lapisan atas menghantarnya secara telus.
- Satu penimbal sifar peruntukan tambahan: penguraian `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` dan bingkai panjang tetap tersuai hanya memindahkan pemilikan.
- Penulisan semula bekas di tempat: `Vec<B>` dan `Box<[B]>` terus menulis semula penimbal heap asal apabila token dan elemen mempunyai susun atur sama; hanya susun atur berbeza yang memperuntukkan jadual token secara berasingan; unwind panik di tengah penguraian akan memulihkan token yang telah dihasilkan, tanpa membocorkan elemen.
- Sifar cabang platform: tiada sebarang penyusunan bersyarat platform, pengesanan, pengikatan teras dan pengejutan dilaksanakan oleh back end sistem masing-masing.
- Eksport laluan tunggal: semua jenis awam diimport terus daripada akar crate, contohnya `hio_trait::UdpBatch`.
- Penegasan susun atur masa kompilasi: `assert_size!` dan `assert_align!` digunakan untuk menetapkan saiz bait dan penjajaran struktur kritikal.

## Penggunaan dan Antara Muka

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

Demo penuh terdapat di [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Antara Muka

Trait penimbal, tabur-kumpul dan kelompok semuanya `unsafe`: pelaksana mesti memastikan alamat stabil sepanjang tempoh pinjaman, dan token memegang sepenuhnya pemilikan peruntukan.

### Penyerahan Penimbal

`IoBuf` penimbal baca sahaja.

- `as_init`: awalan yang telah dimulakan.
- `buf_ptr` / `buf_len` / `is_empty`: alamat, panjang dan ujian kosong bagi awalan.
- `into_raw`: dipecahkan kepada token pemilik, alamat dan panjang.
- `from_raw`: memulihkan penimbal daripada token, serta menerima token yang dihasilkan oleh kedua-dua laluan penguraian baca dan tulis.

`IoBufMut` penimbal boleh tulis, mewarisi `IoBuf` dan `SetLen`.

- `as_uninit`: paparan belum dimulakan bagi keseluruhan kapasiti.
- `buf_mut_ptr` / `buf_cap`: alamat boleh tulis dan jumlah kapasiti.
- `into_raw_mut`: dipecahkan kepada token, alamat boleh tulis dan keseluruhan kapasiti.

`SetLen` melaraskan panjang dimulakan yang kelihatan.

- `set_len`: panjang baharu tidak boleh melebihi kapasiti, bait di bawahnya mesti telah dimulakan; penimbal tanpa baki kapasiti kekal kelihatan sepenuhnya.

`IoBuf` dilaksanakan pada `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` dan `&'static str`; `IoBufMut` dan `SetLen` hanya dilaksanakan pada tiga yang pertama.

### Tabur-Kumpul

`IoSliceRaw` dan `IoSliceMutRaw` ialah entri jadual `#[repr(C)]` yang sepadan dengan `iovec`, masing-masing menyediakan pemalar entri kosong `EMPTY`; susun atur `WSABUF` berbeza, perlu ditukar medan demi medan.

`IoVecBuf` vektor penimbal baca sahaja.

- `vec_len` / `total_len`: bilangan elemen dan hasil tambah panjang yang telah dimulakan.
- `into_raw_vec`: menulis `min(vec_len, dst_li.len())` entri, dan mengembalikan bilangan entri yang ditulis.
- `from_raw`: memulihkan bekas daripada token.

`IoVecBufMut` vektor penimbal boleh tulis.

- `vec_len` / `total_cap`: bilangan elemen dan jumlah kapasiti.
- `into_raw_mut_vec`: menulis `min(vec_len, dst_li.len())` entri boleh tulis.
- `from_raw`: memulihkan bekas daripada token.
- `set_vec_len`: mengagihkan jumlah panjang secara berurutan, dan elemen berikutnya ditetapkan sifar.

`[B; N]` meletakkan token di stack; `Vec<B>` dan `Box<[B]>` menulis semula di tempat apabila token dan elemen mempunyai susun atur sama, dan hanya membina jadual token baharu apabila susun atur berbeza.

### Pemprosesan Kelompok Datagram

`UdpBatch` kelompok datagram yang dihantar dalam satu panggilan.

- `batch_len` / `batch_cap`: bilangan datagram semasa dan bilangan slot maksimum.
- `into_raw_batch`: menulis entri muatan dan alamat destinasi pada masa yang sama; bilangan yang ditulis ialah nilai minimum antara `batch_len`, jadual muatan dan jadual alamat.
- `from_raw_batch`: memulihkan kelompok daripada token.

`UdpBatchMut` kelompok datagram yang diterima dalam satu panggilan.

- `batch_len` / `batch_cap`: bilangan slot dan bilangan slot maksimum.
- `into_raw_mut_batch`: menulis entri muatan boleh tulis.
- `from_raw_mut_batch`: memulihkan kelompok daripada token.
- `set_batch_len`: menggunakan metadata mengikut urutan; slot ekor yang tidak dilaporkan ditetapkan sifar, tanpa mengubah `batch_len`.

`UdpPktMeta` metadata penyelesaian bagi satu datagram.

- `addr`: alamat sumber semasa menerima atau alamat destinasi semasa menghantar.
- `len`: panjang muatan.
- `gso_seg`: saiz bait segmen yang dilaporkan oleh offload sebelah penerimaan, bukan bilangan segmen.
- `ecn`: bit pemberitahuan kesesakan eksplisit (ECN) bagi datagram.

### Topologi Perkakasan dan Pengikatan Teras

`Topology` menerangkan teras logik yang tersedia untuk proses, dan memilih sasaran pengikatan teras mengikut dasar penempatan.

- `probe`: mengesan topologi hos.
- `allowed_cpu_li`: subset teras yang boleh dijalankan oleh proses, sudah mencerminkan sekatan kontena `cpuset` dan `taskset`.
- `select_core_li`: memilih sehingga `cnt` teras mengikut `Placement`; apabila `cnt` ialah 0 atau set tersedia kosong, mengembalikan jadual kosong.
- `pin_current` / `pin_verify`: mengikat thread semasa ke teras yang ditentukan, dan membaca semula untuk pengesahan.

`Placement` lalai ialah `PerfCoreFirst`: ambil dahulu semua thread utama teras prestasi, kemudian thread utama teras cekap tenaga, akhirnya lengkapkan adik-beradik hyperthreading bagi kedua-dua jenis teras; `Autoяз` penuhkan dahulu teras fizikal kemudian guna teras adik-beradik, tanpa membezakan teras besar/kecil; `PinList` mengekalkan urutan pemanggil, membuang nombor di luar set tersedia, dan hanya mengekalkan kemunculan pertama bagi nombor berulang.

`CpuInfo` merekodkan `id`, `kind` (`Perf` / `Eff`), `numa` dan `smt_group`; thread bagi teras fizikal yang sama berkongsi `smt_group`. `CoreId` dan `NumaId` ialah jenis pengecam yang sepadan.

### Bangun Merentas Teras dan Tiket Pemusnah

Setiap teras memiliki secara eksklusif keadaan tugas `!Send`nya sendiri; teras lain dan thread luaran tidak boleh membebaskannya. `DropTicket` hanya menghantar kembali penunjuk dan fungsi pembebasannya kepada teras penciptaan, untuk dilaksanakan oleh thread teras tersebut.

- `RemoteWake`: `wake` mengganggu gelung peristiwa teras sasaran; `wake_from_core` secara lalai dihantar kepada `wake`, back end boleh mengkhususkan laluan penghantaran terus.
- `DropReturn::send_ticket`: pengeluar menghantar tiket kembali ke teras sasaran; jika gagal, tiket diambil semula, boleh dicuba semula atau dibiarkan sehingga teras pemilik boleh dicapai sebelum dilepaskan.
- `WakeSink`: baris gilir tiket di sebelah teras sasaran; `drop_return` mengambil pemegang pengeluar; `drain_ticket_li` melaksanakan tiket satu demi satu dan mengembalikan bilangan; `has_pending` untuk gelung utama menentukan sama ada perlu dikuras; penutupan mesti dilaksanakan atau memegang tiket, membuangnya akan membocorkan peruntukan yang dijaganya.
- `DropTicket`: `new` yang tidak selamat membalut penunjuk dan fungsi pembebasan; `exec_on_owner` melaksanakannya pada teras pemilik; ia bukan `Copy` dan bukan `Drop`; tiket yang sama tidak boleh dilaksanakan dua kali; membuangnya ialah pembocoran eksplisit, bukan pembebasan senyap pada thread yang salah.

### Platform dan Rangkaian Awam

`Platform` memilih back end sekali sahaja, dan mengaitkan `Topo`, `Wake` dan `Driver`.

- `probe_topo`: mengesan topologi perkakasan.
- `new_driver`: mencipta pemacu gelung peristiwa dan pemegang bangun mengikut `DriverCfg`; pemacu dikembalikan sebagai `Rc` dan kekal pada thread yang menciptanya.

`IoDriver` dipacu oleh thread teras tunggal.

- `flush_submit`: menyerahkan operasi yang berbaris dan mengembalikan bilangan yang diserahkan kepada kernel; berapa banyak diserahkan setiap pusingan ditentukan oleh `submit_all`.
- `submit_wait`: hantar dahulu kemudian tunggu penyelesaian; `None` menunggu sehingga selesai, bangun atau isyarat; `Some` mengehadkan tempoh menunggu.
- `reclaim_idle`: cangkuk penuntutan semula semasa melahu, kira-kira sekali sesaat, pelaksanaan lalai kosong.
- `local_wake`: mendapatkan pemegang bangun bagi gelung tersebut.

`DriverCfg` menerangkan kapasiti gelang, dan digunakan merentas back end.

- Lalai `sq_cap` ialah 256, `cq_mult` ialah 2, `fixed_fd_cap` ialah 0, dan `submit_all` ialah `true`.
- `cq_mult` ialah gandaan baris gilir penyelesaian berbanding baris gilir penyerahan; lebih daripada 1 boleh menyerap penyelesaian yang tiba semasa gelung sibuk.
- Apabila `fixed_fd_cap` ialah 0, pendaftaran tetap deskriptor dimatikan, dan back end kembali menyerahkan deskriptor bagi setiap operasi.
- Apabila `submit_all` benar, setiap pusingan menyerahkan semua operasi yang berbaris; jika tidak, penyerahan dibuat secara berkelompok.

`NetDriver` di atas `IoDriver` hanya menetapkan pemegang dan kolam penimbal.

- Jenis berkaitan: `UnboundSock` yang boleh dipindahkan merentas thread, `Sock` dan `BufPool` yang dipegang oleh pemacu, serta `ManagedBuf` yang diambil daripada kolam.
- `sock_open` / `sock_adopt`: yang pertama membuka dan mengkonfigurasi pemegang tidak berdaftar pada thread pemacu, dan `UnboundSock` yang dikembalikan boleh dipindahkan merentas thread; yang kedua mengambil alih pada thread teras sasaran, dan setiap pemegang hanya diambil alih sekali.
- `sock_from_std_tcp` / `sock_from_std_udp`: mengambil alih pemegang pustaka piawai yang telah disambung atau diikat, tanpa membuka semula deskriptor.
- `buf_pool_new`: mencipta kolam penimbal dengan `buf_cap` penimbal berukuran `buf_len` bait.
- `sock_close`: menutup pemegang, dan selesai selepas kernel melepaskan deskriptor.
- `sock_drop`: kontrak penguraian serentak, secara lalai terus membuang pemegang. Penguraian lapisan atas melalui ia membebaskan pada benang panggilan dengan alokasi sifar, tidak membariskan tugas, dan tidak memerlukan kitaran peristiwa sedang berjalan; backend boleh menulis semula untuk kembalikan daftar pendaftaran atau slot bersedia serta-merta.

`Domain` ialah `V4` / `V6`, `from_addr` mengambil keluarga daripada alamat. `SockType` ialah `Stream` / `Dgram`. `SockCfg` menerangkan pilihan semasa membuka: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` dan `v6_only`; lalai semuanya dimatikan atau `None`, ditentukan oleh sistem.

### Protokol Ortogon dan Pemacu Fail

`TcpDriver` menyediakan operasi aliran bait di atas `NetDriver`.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: mengembalikan pemegang tidak berdaftar dan alamat rakan, pemegang itu kemudiannya diambil alih oleh `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: yang kedua boleh membawa muatan segmen pertama dalam jabat tangan; back end yang tidak dapat membawanya akan menghantar selepas sambungan selesai.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: yang terakhir mengambil terus `ManagedBuf` daripada kolam, dan tidak lagi mengembalikan bilangan bait.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: apabila salinan sifar tidak tersedia, kembali kepada penghantaran biasa, mengembalikan bilangan bait yang diserahkan kepada kernel, tanpa menjamin tiada salinan.
- `tcp_shutdown`: menutup separuh atau sepenuhnya mengikut `Shutdown`.

`AsDriverSock<D>` mendedahkan pemacu dan pemegang daripada pembalut soket: `driver` mengembalikan `&Rc<D>`, `driver_sock` mengembalikan `&D::Sock`.

`KtlsKey` menyimpan bahan kunci offload TLS kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` dan `seq`; `key_slice` / `iv_slice` hanya mengembalikan bait sah; `Debug` menyembunyikan kunci; pemusnah menggunakan tulisan volatile kepada sifar. `KtlsVersion` ialah `Tls12` / `Tls13`, `KtlsCipher` ialah `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` menyediakan offload pilihan: secara lalai `ktls_raw_fd` mengembalikan `None`, `install_ktls` mengembalikan tidak disokong; `&T` dan `&mut T` dihantar secara automatik.

`UdpDriver` menyediakan kedua-dua laluan tak segerak dan tidak menyekat.

- `udp_bind` / `udp_connect` / `udp_local_addr`; selepas sambungan, panggilan datagram bersambung yang lebih murah boleh digunakan.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: back end boleh menerima kemudian mengabaikannya; `gso_max_seg` ialah bilangan bait muatan setiap segmen, 1 bermaksud tidak tersedia.
- `udp_recv_from` / `udp_send_to`: satu datagram.
- `udp_recv_batch` / `udp_send_batch`: mengembalikan bilangan datagram, bukan bilangan bait.
- `udp_send_gso`: memotong mengikut `seg_size` kepada segmen bersebelahan, dan mengembalikan jumlah bait muatan, bukan bilangan segmen.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: hanya mencuba sekali; hanya `WouldBlock` atau `EAGAIN` mengembalikan `None`.

`UdsDriver` menyatukan aliran setempat menggunakan laluan.

- `uds_bind`: mencipta dan mengikat pemegang pendengar, dan dipegang terus oleh pemacu.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Hantar dan terima senarai pemegang asli secara atomik bersama mesej.

`WatchDriver` dan `MountWatchDriver` menggabungkan pemantauan sistem dan perubahan pemasangan volum ke dalam gelung peristiwa yang sama.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` dan `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` dan `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` dan `TtyDriver` menyediakan kontrak penyalinan proses dan mod terminal rentas platform, di mana `ProcSignal` merangkumi `Interrupt`, `Terminate`, `Kill`, `Suspend` dan `Resume`.

`FsDriver` menyediakan operasi fail dan direktori di atas `IoDriver`.

- `direct_supported`: lalai `false`; apabila benar, pemanggil barulah mencuba `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: mengambil pemegang; menggunakannya semula selepas ditutup ialah ralat kompilasi.
- `file_drop`: kontrak penguraian serentak, secara lalai terus membuang pemegang. Penguraian `File` melalui ia membebaskan pada benang panggilan dengan alokasi sifar, membentuk dua laluan bersama `file_close`; backend boleh menulis semula untuk kembalikan penerangan dan keadaan kunci secara serentak.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` menerangkan pilihan pembukaan: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` dan `mode`; secara lalai tidak meminta sebarang kebenaran, `mode` lalai `0o666`. Apabila back end tidak dapat memenuhi `direct`, pembukaan gagal dan tidak akan menyangga secara senyap; `no_cache` boleh diabaikan.

`SyncMode` ialah `Data`, `Barrier` dan `Full`; yang terakhir paling kuat; apabila peranti lebih lemah, ia melaksanakan pembilasan paling kuat yang tersedia dan melaporkan kejayaan. `Advise` ialah `DontNeed`, `Sequential` dan `Random`.

`FileStat` mengandungi `size`, `is_file`, `is_dir` dan `mtime_ns`; masa ubah suai ialah nanosaat bertanda, dan mungkin lebih awal daripada epok. `DirEntry` mengandungi `name`, `is_file` dan `is_dir`; `name_str` mengembalikan `None` apabila nama bukan UTF-8.

`AsDriverFile<D>` mendedahkan `driver` dan `driver_file`. `SendFileDriver` memerlukan kedua-dua `TcpDriver` dan `FsDriver`; `send_file_raw` menghantar julat fail ke pemegang aliran, dan mengembalikan bilangan bait yang dipindahkan.

### Trait Aliran dan Cangkuk Penjadualan

Trait aliran hanya meminjamkan pemilikan; future yang dikembalikan tidak mempunyai kekangan `Send`; `use<..>` menangkap pinjaman dengan tepat, jadi jenis pembalut boleh memegang `&mut` merentas `.await`.

`AsyncReadRent` membaca secara berurutan ke dalam penimbal miliknya.

- `read`: apabila berjaya, `Ok(n)` berada dalam `0..=buf_cap()`, dan penimbal menggunakan `n` bait ini sebagai awalan yang telah dimulakan; `Ok(0)` bermaksud input tamat atau tiada kapasiti disediakan.
- `read_vec`: menulis merentas elemen mengikut urutan, bersamaan dengan melaksanakan satu `read` pada penimbal yang digabungkan.
- `&mut T` dihantar secara automatik.

`AsyncWriteRent` menulis secara berurutan daripada penimbal miliknya.

- `write`: satu panggilan membuat paling banyak satu penyerahan, kiraan pendek adalah normal; `Ok(0)` bermaksud penimbal kosong atau penerima tidak lagi menerima.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` dihantar secara automatik.

`AsyncReadAtRent` membaca pada offset dengan `&self`, tanpa memajukan kursor fail; kedua-dua `&T` dan `&mut T` dihantar.

`AsyncWriteAtRent` menulis pada offset dengan `&mut self`, secara eksklusif untuk mengelakkan berselang-seli; `&mut T` dihantar.

`AsyncReadManaged` meminjamkan tetingkap baca sahaja, mengelakkan salinan bait demi bait.

- `fill_buf`: mengembalikan tetingkap yang boleh dibaca serta-merta; tetingkap kosong bermaksud input tamat; aliran tidak boleh disentuh lagi semasa tempoh pinjaman.
- `consume`: menamatkan penggunaan `amt` bait daripada hadapan tetingkap sebelumnya; tidak boleh melebihi panjang tetingkap itu; pelaksanaan boleh memotong atau panik.
- `&mut T` dihantar secara automatik.

`LocalSpawn` memasukkan tugas berkotak ke dalam baris gilir pada teras pemiliknya; tugas itu tidak mempunyai `Send` dan boleh menangkap keadaan satu-thread seperti `Rc` dan `RefCell`; `&T` dan `Rc<T>` dihantar.

`Clock` membaca nanosaat monotonik daripada teras pemiliknya, asalan sewenang-wenangnya, dan hanya boleh dibandingkan dengan bacaan daripada jam yang sama; `&T` dan `Rc<T>` dihantar.

`ReclaimHook` melanggan penuntutan semula melahu frekuensi rendah bagi gelung; `on_reclaim` menerima `now_ns` dan cangkuk menentukan berapa banyak keadaan hendak dilepaskan; kaedah mengambil `&self`, dan boleh didaftarkan terus sebagai `Rc<dyn ReclaimHook>`; `&T` dan `Rc<T>` dihantar.

### Ralat dan Hasil

`BufResult<T, B>` ialah `(io::Result<T>, B)`; penimbal dikembalikan bersama walaupun gagal, dan boleh dinyahstruktur terus dengan `let (res, buf)`.

`TraitError` merangkumi `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` dan `InvalidArg`, dan boleh ditukar kepada `io::Error`: `Io` dihantar sebagaimana adanya, manakala varian lain masing-masing dipetakan kepada `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` dan `InvalidInput`.

`assert_size!` menetapkan saiz bait pada masa kompilasi: `assert_size!(T, 64)` tepat sama dengan 64; `assert_size!(T <= 24)` hanya melarang melebihi 24.

`assert_align!` menetapkan penjajaran pada masa kompilasi: `assert_align!(T, 64)` memerlukan penjajaran tepat 64 bait.
