# hio_buf

Lapisan dasar buffer runtime hio, menyediakan penyimpanan teraliansi, tampilan kompak, pemilik lokal non-atomik, pool blok halaman teraliansi halaman, serta komposer pembacaan-penulisan tanpa pengemasan.

Panggilan baca-tulis berbasis penyelesaian: selama kernel memegang buffer, pengguna tidak boleh menyisakan pointer eksklusif; setelah kembali, buffer harus dikembalikan apa adanya. `hio_buf` mengunci konstrain ini menjadi tipe: alamat stabil selama siklus hidup, kepemilikan diserahkan utuh lalu dibangun ulang, kegagalan atau pembatalan tidak membocorkan alokasi.

## Uji Kinerja

${ ./bench.md }

## Fitur utama

- Serah terima tanpa alias: token memegang kepemilikan blok utuh, tidak ada referensi mengambang selama penggunaan kernel.
- Alamat stabil: muatan inline diangkat ke blok bersama sebelum diserahkan ke kernel, memindahkan token tidak membatalkan pointer.
- Tampilan ringkas: offset disimpan dengan `u32`, pemotongan berulang tidak alokasi lagi.
- Penghitung non-atomik: di dalam satu inti, jumlah pemilik dipelihara dengan integer biasa, menghemat instruksi atomik.
- Pemilik mutable kompak: `LocalBufMut` menggunakan `Backing` bertanda untuk menekan "alokasi mentah" dan "kepala bersama" ke dalam 32 byte, rekapitulasi frontier tidak lagi membutuhkan field basis terpisah.
- Bekukan alokasi tunggal: `LocalBufMut::with_shared_cap` langsung mengalokasikan kepala dan beban, setelah itu `freeze` hanya memindahkan kepala yang sudah ada, menghemat alokasi kedua.
- Statistik blok aktif: `BufPool::total_live_block_cnt` merangkum jumlah blok terpakai dari lima kelas ukuran.
- Zero-copy berpool: pembekuan hanya memindahkan kepemilikan; blok dikembalikan saat pandangan terakhir dibebaskan; header di-cache dan dipakai ulang di dalam pool; pembekuan pada keadaan stabil tidak melakukan alokasi.
- Handle pool yang kompak: `PooledBuf` dan `ManagedBuf` berukuran tetap 24 byte, dengan panjang, tingkat, dan penanda slot dipadatkan ke dalam satu `u32`.
- Pemulihan idle: berdasarkan tingkat tinggi aktif, memutuskan apakah mencabut pemetaan atau membuang halaman permanen di tempat.
- Penyatuan ukuran halaman: `page_byte` membaca halaman dasar proses, `io_align` mengambil yang lebih besar antara halaman dasar dan `ALIGN_4K`, `page_round_up` / `page_round_down` untuk pemetaan blok halaman dan rentang rekapitulasi; halaman 16 KiB pada Apple Silicon tidak diperlakukan sebagai 4 KiB.
- Kegagalan tidak kehilangan buffer: komposer mengembalikan kesalahan dan buffer bersama-sama.
- Default `no_std` + `alloc`: tetap bisa dikompilasi tanpa target sistem operasi, `std` hanya menambahkan konversi error pustaka standar.

## Tata letak file

- `src/lib.rs`: ekspor modul, semua tipe publik diimpor dari akar crate.
- `src/error.rs`: `BufError` dan konversi ke `io::Error`.
- `src/sys.rs`: sistem panggil privat dan cache ukuran halaman, petunjuk halaman besar, pemetaan dan pelepasan blok halaman, pembuangan halaman menetap.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` dan `AlignedBuf`.
- `src/slice.rs`: `Slice` dan fitur ekstensi pemotongan sisi baca-tulis `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`, `LocalBufMut`, dan token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass`, dan `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` dan `ManagedBuf`, untuk penggunaan ulang buffer penerima terkelola pada backend jaringan; `new` pada konstruksi menyelesaikan `buf_len` menjadi kelas ukuran dan meng-cache, `acquire` langsung meminjam blok dari kelas tersebut, jika melebihi kelas maksimum dilaporkan tidak didukung.
- `src/comb.rs`: empat fitur komposer, serta `copy_managed` dan `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrasi lengkap yang dapat dijalankan.

## Penggunaan dan antarmuka

```rust
//! Menelusuri inti `hio_buf`: penyimpanan teraliansi dan tampilan kompak, pemilik lokal non-atomik,
//! pool blok halaman teraliansi halaman, serta komposer stream berbasis pinjaman,
//! semuanya digerakkan oleh eksekutor single-file sederhana di atas transmisi simulasi berfragmentasi.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Menggerakkan `fut` hingga selesai di thread saat ini.
///
/// Setiap transmisi simulasi di bawah tidak menunggu wake-up untuk selesai, satu busy-loop sudah cukup.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Sumber fragmentasi: satu `read` menyerahkan paling banyak `frag` byte.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: Penyalinan di bawah ini menginisialisasi tepat `0..take`, dan `set_len` mempublikasikan rentang yang sama.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Dari `pos` di dalam beban terdapat `take` byte yang dapat dibaca,
    // buffer tujuan memegang `buf_cap()` byte yang dapat ditulis.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Salinan di atas tepat menginisialisasi `take` byte pertama.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Tujuan fragmentasi: satu `write` menerima paling banyak `frag` byte.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: Setelah dipecah, setiap buffer yang dimiliki berkorespondensi dengan satu entri valid,
      // `take` tetap berada dalam rentang baca tersebut.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` adalah satu-satunya token yang belum dikembalikan pada panggilan ini.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Sumber terkelola: `fill_buf` meminjamkan jendela hingga `frag` byte.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Penyimpanan teraliansi dan tampilan kompak. `slice_mut` membuka jendela tulis,
  // `read_exact` mengisinya, `into_inner` mengembalikan kepemilikan, lalu `slice`
  // membaca prefix yang sudah diinisialisasi, tanpa alokasi kedua.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dua buffer yang dimiliki digabungkan menjadi satu vektor scatter-gather, untuk satu kali panggilan.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Pemilik lokal. Prefix beku dan ekor beku berbagi alokasi yang sama,
  // slice tidak menghasilkan salinan, blok ditarik kembali saat menjadi satu-satunya pemilik.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Pool blok halaman. Ambil satu blok dari tier terkecil yang cocok, isi dengan baca berfragmentasi dan bekukan tanpa salin;
  // saat tampilan beku dihancurkan blok dikembalikan, area blok halaman idle di-unmap pada pemangkasan berikutnya.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Komposer berbasis pinjaman. `read_exact` mengisi sumber fragmentasi, `write_all` mengosongkan tujuan fragmentasi,
  // `copy_managed_pooled` membuat jendela pembaca terkelola mengalir melalui blok ter-pool yang sama.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Demo lengkap yang dapat dijalankan tersedia di [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Antarmuka

### Penyimpanan selaras

Alamat awal `AlignedBuf` selaras terhadap `ALIGN_4K` (4096 byte), struktur menempati 24 byte, untuk penggunaan baca-tulis langsung; ia menguasai alokasi blok utuh, dapat dipindahkan lintas thread, tetapi tidak membagikan byte yang dapat ditulis.

- `try_with_cap` / `with_cap`: mengalokasikan `cap` byte, panjang terlihat nol; jika tata letak tidak dapat merepresentasikan, yang pertama mengembalikan `BufError::CapOverflow`, yang kedua langsung panik.
- `with_zeroed`: mengalokasikan `cap` byte dan menginisialisasi nol, panjang terlihat sama dengan kapasitas.
- `from_slice`: mengalokasikan dan menyalin `src`, panjang terlihat sama dengan panjang slice.
- `cap` / `len` / `is_empty`: kapasitas, panjang terlihat, dan pemeriksaan kosong.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: alamat byte pertama dan prefiks terlihat.
- `clear` / `truncate` / `set_len`: menyembunyikan semua byte, memotong, dan menyesuaikan panjang yang terlihat; `set_len` bersifat `unsafe`; pemanggil harus menjamin panjang baru tidak melebihi kapasitas.

Nilai kosong menggunakan pointer mengambang dengan alamat `ALIGN_4K`, slice nol panjang tetap sah; `Deref`, `AsRef` dan `AsMut` semuanya menunjuk ke prefiks terlihat. Token `IoBuf` berisi alamat, kapasitas, dan panjang, `IoBufMut` tambahan menyerahkan seluruh kapasitas ke kernel.

### Tampilan ringkas

`Slice<B>` menyimpan `start..end` di atas buffer dasar, dua offset ditekan menjadi `u32`, `Slice<Vec<u8>>` pada target 64 bit tepat 32 byte, target 32 bit 20 byte, pemotongan ulang tidak mengalokasikan.

- `Slice::new` / `new_mut`: masing-masing memeriksa rentang berdasarkan prefiks terinisialisasi dan kapasitas yang dapat ditulis; keluar batas mengembalikan `BufError::SliceOutOfBound`, offset akhir tidak muat dalam `u32` mengembalikan `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: mengambil kembali atau meminjam pemilik, dua yang terakhir keluar dari tampilan.
- `start` / `end` / `range`: offset absolut tampilan dalam buffer bawah.
- `flatten`: menggabungkan dua lapisan tampilan menjadi satu, offset relatif terhadap buffer terluar.
- `IoBufExt::try_slice` / `slice`: memotong tampilan untuk setiap buffer hanya-baca, `slice` panik saat keluar batas.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: memotong tampilan dapat-tulis untuk setiap buffer dapat-tulis.

`Slice` mengimplementasikan `IoBuf`, `IoBufMut` dan `SetLen`: saat pembongkaran, alamat bawah dimajukan ke titik awal terlihat, token memegang alokasi blok utuh, saat restorasi tampilan yang sama dibangun ulang sesuai token.

### Vektor dua segmen

`IoPair<A, B>` adalah tupel dua buffer, medan terbuka, satu panggilan cukup untuk mengirim dua segmen.

- `new` / `into_inner`: membungkus dan mengambil kembali dua pemilik.
- `IoVecBuf`: `vec_len` selalu 2, `total_len` adalah jumlah dua panjang terinisialisasi, `into_raw_vec` menulis hingga dua entri.
- `IoVecBufMut`: `total_cap` adalah jumlah dua kapasitas, `into_raw_mut_vec` menulis hingga dua entri dapat-tulis, `set_vec_len` mengisi segmen pertama dulu lalu mengalokasikan segmen kedua.

Setelah pembongkaran buffer pertama, token ditahan oleh penjaga; saat pembongkaran kedua panik, penjaga memulihkan yang pertama, tidak bocor dan tidak pelepasan ganda.

### Pemilik lokal

`LocalBuf` dan `LocalBufMut` hanya milik satu inti, penghitung referensi diletakkan dalam `Cell<u32>`, tipe ditandai tidak `Send` dan tidak `Sync`.

`LocalBuf` memiliki tiga cara penyimpanan: payload yang tidak melebihi `INLINE_CAP` (23 byte) disimpan di dalam nilai; payload statis meminjam `&'static [u8]`; payload yang lebih besar ditempatkan dalam blok bersama. Blok bersama memiliki dua jenis header: blok biasa menempatkan `RcShared` 16 byte dan payload dalam alokasi yang sama, sedangkan header terpisah `DetachedShared` dialokasikan secara terpisah dan menunjuk ke blok mentah berukuran tepat. Hanya `LocalBuf` yang mengimplementasikan `Clone`: payload inline disalin byte demi byte, payload statis dibagi, blok bersama ditambah satu.

`LocalBuf` mengimplementasikan `Deref<Target = [u8]>` dan `AsRef<[u8]>`, sedangkan `LocalBufMut` menambahkan `DerefMut` dan `AsMut<[u8]>`.

- `INLINE_CAP`: batas atas payload inline, konstanta 23.
- `new` / `from_static`: nilai kosong tidak alokasi, muatan statis tidak disalin.
- `copy_from_slice`: menyalin payload ke nilai inline atau blok bersama biasa.
- `from_vec`: payload tidak lebih dari `INLINE_CAP` disalin ke inline; payload yang lebih besar langsung mengambil alih alokasi heap `Vec`, tanpa menyalin dan tanpa mengalokasi ulang; vektor kosong diperlakukan sebagai salinan biasa dan dilepas secara mandiri.
- `len` / `is_empty` / `as_slice`: byte yang terlihat.
- `slice`: muatan inline disalin menjadi nilai inline baru; statis dan blok bersama dibagikan tanpa salin, blok bersama ditambah satu dulu lalu pointer dimajukan.
- `split_to` / `split_off`: di posisi yang ditentukan, byte terlihat dibagi menjadi dua, blok bersama hanya menambah referensi dan memindahkan pointer, muatan inline disalin di tempat.
- `try_into_mut`: hanya berhasil ketika payload berupa blok bersama biasa atau blok header terpisah dengan `ref_cnt == 1`; inline, statis, masih ada pemilik lain, serta blok berpool dikembalikan apa adanya. Blok header terpisah akan melepaskan header-nya sekaligus, lalu dipulihkan menjadi buffer tanpa header yang dapat ditulis berdasarkan alamat dasar dan kapasitas asli. Saat berhasil dengan `len > 0`, dari `ptr` hingga akhir blok dapat ditulis; `len == 0` langsung mereklamasi prefiks.

`IoBuf::into_raw` dari `LocalBuf` mengangkat muatan inline non-kosong ke blok bersama dulu, memindahkan token tidak membatalkan alamat yang diserahkan ke kernel; inline kosong mengembalikan alamat mengambang panjang nol. Token `LocalRaw` memegang nilai asli secara utuh, `from_raw` mengambil kembali langsung.

`LocalBufMut` tidak memiliki jalur inline, dan tidak mengimplementasikan `Clone`: `with_cap` saat `cap > 0` langsung mengalokasikan blok mentah tanpa header tepat `cap` byte, tanpa menambahkan header apa pun, sehingga permintaan 4 KiB tepat mengenai kelas ukuran 4 KiB pada alokator; `cap == 0` tidak mengalokasikan, sama seperti `new`. Destruksi eksklusif langsung melepaskan blok mentah.

- `new` / `with_cap` / `with_shared_cap`: membuat nilai kosong, mengalokasikan blok mentah tepat `cap` byte, atau mengalokasikan header bersama dan payload sekaligus untuk kemudian langsung diserahkan oleh `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: panjang terlihat, kapasitas, pemeriksaan kosong, dan sisa dapat-tulis.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: baca-tulis byte terlihat dan penyesuaian panjang, `set_len` bersifat `unsafe`.
- `clear`: menyembunyikan seluruh byte, dan saat menjadi satu-satunya pemilik, menggeser prefiks yang kosong di awal blok kembali ke kapasitas; blok header terpisah juga melepaskan header-nya sekaligus, dipulihkan ke status tanpa header.
- `reserve`: jika sisa kapasitas sudah cukup, tidak mengalokasikan; jika satu-satunya pemilik dan seluruh blok sudah cukup, memindahkan prefiks kembali ke awal blok dan mereklamasi prefiks tersebut; jika tidak, mengalokasikan blok mentah baru dengan kapasitas diambil dari nilai maksimum antara `len + additional`, `GROW_MIN` (64), dan dua kali kapasitas lama, lalu menyalin prefiks ke blok baru.
- `put_slice` / `put_u8`: memastikan ruang dulu lalu menambahkan.
- `split_to_frozen` / `freeze`: membekukan `at` byte pertama atau seluruh segmen menjadi `LocalBuf` read-only, berbagi blok yang sama dengan nilai mutable dan rentangnya tidak tumpang tindih; blok tanpa header saat pertama kali dibagikan akan ditambah header terpisah, `freeze` untuk payload tidak lebih dari `INLINE_CAP` diubah menjadi salinan inline dan blok mentah dilepas.

`LocalMutRaw` adalah token yang diserahkan ke kernel; `into_raw` dari `LocalBufMut` menyerahkan prefiks terlihatnya, `into_raw_mut` menyerahkan seluruh kapasitas.

### Ukuran Halaman dan Aliansi

`ALIGN_4K` (4096) hanya aliansi minimum untuk I/O langsung, tidak sama dengan halaman dasar kernel: halaman dasar Apple Silicon adalah 16 KiB, beberapa arm64 Linux adalah 64 KiB. Panjang mapping `PageArena`, rentang rekapitulasi `discard_range` serta offset `F_NOCACHE`/tulis langsung backend harus dihitung berdasarkan halaman dasar.

- `page_byte`: halaman dasar proses saat ini, pada Unix dipecahkan oleh `sysconf(_SC_PAGESIZE)`; dengan `feature = "std"` menggunakan `OnceLock` untuk meng-cache sekali, build `no_std + alloc` meng-query setiap kali, tidak menggunakan `OnceLock`; Windows, Miri, dan bare-metal kembali ke `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, I/O langsung dan transmisi tanpa cache tingkat deskriptor secara seragam menggunakan granularitas ini.
- `page_round_up` / `page_round_down`: membulatkan panjang ke atas/ke bawah ke kelipatan halaman dasar penuh; overflow pembulatan ke atas jenuh ke `usize::MAX`, saat perlu alokasi tetap ditolak oleh pemeriksaan layout.
- `PageArena`: `try_new` membulatkan kapasitas ke atas ke halaman dasar penuh, `len` selalu kelipatan bulat halaman dasar; `discard_range` hanya menyusut ke dalam ke halaman dasar penuh, rentang lintas halaman tidak akan merusak data sub-halaman yang masih hidup.

### Kolom blok halaman

`SizeClass` adalah lima kelas ukuran blok, `CLASS_CNT` bernilai 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` masing-masing 1, 2, 4, 16, dan 64 KB.
- `block_per_arena`: tiga kelas pertama 64 blok per arena blok halaman, `K16` 32 blok, `K64` 16 blok.
- `arena_byte_len`: ukuran blok dikali jumlah blok, selalu kelipatan 4KB.
- `for_size`: kelas minimum yang dapat menampung ukuran tersebut, nol atau melebihi 64 KB mengembalikan `None`.

`PoolCfg` mendeskripsikan strategi pemulihan, `new` secara default tidak menahan arena blok halaman, pemulihan dilakukan setelah dua beat idle berturut.

- `with_min_keep_arena` / `min_keep_arena`: jumlah minimum arena blok halaman yang ditahan saat idle per kelas.
- `with_idle_tick_min` / `idle_tick_min`: berapa beat idle berturut sebelum pemulihan diizinkan.

`BufPool` di dalam satu inti menahan lima tingkatan daerah blok halaman, setiap daerah blok halaman dipetakan langsung dari kernel, status blok dipadatkan ke bitmap `u64`: 64 daerah blok halaman pertama menyimpan bit ketersediaan-nya secara inline pada bucket, yang lebih banyak ditempatkan ke bitmap pelengkap. Alokasi dan pengembalian adalah jalur panas inline; saat pengembalian, hanya daerah blok halaman yang berubah dari penuh total menjadi memiliki blok kosong yang menulis bit ketersediaan, kasus lainnya tidak menyentuh bitmap. Status bucket ditempatkan di `UnsafeCell`, setiap operasi hanya mengambil satu peminjaman eksklusif dalam satu panggilan yang sama dan langsung mengakhirinya, sehingga tidak akan terjadi konflik peminjaman, dan tidak perlu membayar biaya pemeriksaan runtime `RefCell`; `handle_cnt` ditempatkan di field pertama struct, berbagi cache line pertama dengan penghitung `Rc` dan field panas bucket pertama, jalur pengembalian membacanya terlebih dahulu, baru memutuskan apakah perlu menyentuh status idle.

- `new` / `with_cfg` / `cfg`: membuat kolam dan membaca atau menetapkan strategi.
- `alloc` / `alloc_for`: meminjamkan blok kelas tertentu atau blok ukuran minimum yang muat, yang terakhir mengembalikan `None` untuk nol dan ukuran melebihi batas.
- `trim_idle_rss`: menerima pembacaan nano-sekon monoton, memperkirakan high watermark dengan rata-rata bergerak tertimbang eksponensial bilangan bulat, memetakan ulang area blok halaman yang menganggur atau membuang halaman resident secara in-place, sekaligus membebaskan header beku yang ter-cache, dan mengembalikan jumlah yang dipulihkan.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blok aktif per tingkat atau seluruhnya, area blok halaman yang dipetakan, dan jumlah byte yang dipetakan.
- Kloning hanya menambah penghitung handle; saat handle terakhir dibebaskan, arena blok halaman yang benar-benar idle langsung dicabut pemetaannya, arena yang sibuk dilepas sendiri saat blok terakhir dikembalikan.
- `PoolInner` mengimplementasikan `ReclaimHook`; `on_reclaim` pada `BufPool` meneruskan ke `trim_idle_rss`; kriteria `has_reclaim` konsisten dengan sisa cadangan steady-state `trim_idle_rss`, wilayah blok halaman yang dipertahankan dalam steady-state dan telah membuang halaman resident tidak dihitung sebagai dapat direklamasi, sehingga loop pengosongan dapat tertidur dalam.
- `reclaim_weak`: mengembalikan `Weak<dyn ReclaimHook>` yang terikat ke keadaan pool bersama. Hook hidup selaras dengan area blok halaman, driver yang mendaftarkan hook rekapitulasi tidak perlu mempertahankan `Rc<BufPool>` yang hanya ada untuk `Weak`.

`PooledBuf` adalah blok dapat-tulis yang dipinjam, destruksi, pembekuan, atau pelepasan token semuanya mengembalikan blok ke arena blok halaman.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: panjang terlihat, ukuran blok, kelas, dan penyesuaian panjang.
- `as_slice` / `as_mut_slice` / `set_len`: byte terlihat dan penyesuaian panjang `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: pandangan tidak terinisialisasi atas seluruh blok dan alamat byte pertama, tidak terpotong oleh `len`; pemanggil yang mempertahankan headroom/tailroom tetap dapat meng-alamatkan offset apa pun secara langsung saat `len` bernilai nol, tanpa perlu meng-cache alamat dasar sendiri. `as_uninit_mut` adalah metode `unsafe`; pemanggil harus memastikan prefix yang terlihat tetap terinisialisasi.
- `open_mut`: menambah panjang yang terlihat hingga `offset + need` sesuai kebutuhan dan mengembalikan slice yang dapat ditulis, melewati pengnolan ulang blok yang telah diinisialisasi sepenuhnya; hanya jika semantik blok utuh pernah dirusak oleh penulisan melalui view yang belum diinisialisasi, barulah area ekor yang belum ditulis diisi nol sesuai kebutuhan.
- `freeze`: membekukan byte yang terlihat menjadi `LocalBuf`, header diganti dengan kepala blok yang memiliki callback pelepasan kustom; header diambil dari cache dalam pool, dikembalikan dan di-cache saat pandangan terakhir di-destruk; pembekuan dan pelepasan pada keadaan stabil sama-sama tidak melakukan alokasi. Meskipun semua handle pool dibebaskan, blok tetap dikembalikan ke area blok halaman yang benar; nilai kosong langsung dikembalikan.
- Mengimplementasikan `IoBuf`, `IoBufMut` dan `SetLen`; token `PooledRaw` memegang blok utuh.

### Komposer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` dan `WriteAtRentExt` diimplementasikan otomatis untuk semua stream yang sesuai, mengembalikan `impl Future` native, tanpa pembungkusan.

- `read_exact`: mengisi `0..buf_cap()`; putaran pertama langsung menyerahkan buffer ke stream tanpa membungkus `Slice`, jika terisi penuh langsung kembali, hanya pembacaan sebagian atau `Interrupted` yang masuk ke loop berkelanjutan; kapasitas nol langsung berhasil, melebihi `u32::MAX` ditolak sebelum penyerahan; sumber berakhir lebih awal melaporkan `UnexpectedEof`, stream memperkecil buffer melaporkan `InvalidData`.
- `write_all`: menulis seluruh prefiks yang sudah diinisialisasi; putaran pertama juga menyerahkan buffer langsung, jika selesai dalam satu kali langsung kembali; penerima tidak menerima satu byte pun melaporkan `WriteZero`.
- `write_vec_all`: menulis seluruh vektor sesuai `total_len`, setelah penulisan parsial kursor internal menyembunyikan byte yang sudah diterima, putaran berikutnya melanjutkan dari posisi yang benar; mengembalikan `(hasil, jumlah byte diterima, vektor asli)`, saat kegagalan tetap memberikan prefix yang sudah ditulis, pemanggil berdasarkan ini memutuskan apakah dapat mengulang seluruh segmen.
- `write_pair_all`: mengirim dua segmen buffer sekaligus melalui `IoPair`; jika lapisan transmisi tidak menerima byte apa pun dan menolak penulisan scatter-gather dengan `Unsupported`, maka secara otomatis beralih ke dua kali `write_all` berurutan dan mengembalikan kedua buffer apa adanya.
- `read_exact_at`: dengan `&self` membaca berurutan terposisi mulai dari `off`, offset dimajukan seiring progres; penjumlahan offset melebihi `u64` melaporkan `BufError::OffsetOverflow`.
- `write_all_at`: menulis seluruh prefiks yang telah diinisialisasi dengan posisi `&self`, memungkinkan penulisan bersamaan pada rentang yang tidak tumpang tindih pada handle yang sama.

Saat setiap metode mengalami kesalahan, buffer dikembalikan bersama kesalahan.

### Salinan terkelola

`copy_managed` dan `copy_managed_pooled` menulis setiap jendela yang dipinjam dari pembaca terkelola ke ujung tulis, jendela dulu disalin ke buffer sementara, lalu `consume` untuk mengundurkan, barulah diserahkan ke tulis, sehingga tulis tidak meminjam buffer cincin pembaca.

- Keduanya berbagi loop yang sama: baru mengambil ulang saat kapasitas staging tidak cukup untuk jendela saat ini, selain itu digunakan kembali; jendela terlebih dahulu disalin secara mentah ke staging lalu `set_len`, kemudian `consume` untuk pensiun.
- `copy_managed`: putaran pertama mengalokasikan staging `LocalBufMut` tanpa header berukuran tetap 64 KB.
- `copy_managed_pooled`: putaran pertama mengambil blok minimum yang muat dari kolam sesuai ukuran jendela, saat jendela membesar naik hingga `K64`, melebihi semua kelas melaporkan `InvalidInput`; blok buffer sementara berasal dari kolam, saat kegagalan atau pembatalan langsung dikembalikan.
- Keduanya mengembalikan total byte yang diterima ujung tulis, penghitung melebihi `u64` melaporkan `InvalidData`.

Perbedaan keduanya hanya pada sumber buffer sementara: yang pertama membuat blok heap sendiri, yang kedua menggunakan ulang blok kolam.

### Fitur dan Penggating Kompilasi

Secara default `std` diaktifkan; setelah dimatikan, dikompilasi dengan `#![no_std]` + `alloc`, dapat digunakan pada target tanpa sistem operasi seperti `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: perilaku host tetap tidak berubah.
- `std`: hanya menambahkan konversi `std::io::Error`, serta meneruskan `hio_trait/std` dan `thiserror/std`.
- Dependensi `libc` Unix mematikan fitur default, build `#![no_std]` dengan `--no-default-features` karenanya tersedia.

Tanpa `std`, `BufError` tetap dapat dikonversi ke `hio_trait::IoError`, hanya konversi ke `std::io::Error` yang di-gate. Alokasi blok halaman pada target bare-metal menggunakan `alloc_zeroed` dari alocator global, pelepasan menggunakan `dealloc`, `discard_chunk` mengembalikan `false`.

### Kesalahan

`BufError` memiliki tiga varian: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, dan `OffsetOverflow { off, delta }`. Saat `std` diaktifkan, konversi ke `io::Error` secara seragam dipetakan ke `InvalidInput`; pada kombinasi fitur apa pun tetap dapat dikonversi ke `hio_trait::IoError`.

## Rincian Evaluasi Performa

${ ./bench/detail.md }
