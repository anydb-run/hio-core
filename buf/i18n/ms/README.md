# hio_buf

Lapisan asas penampan runtime hio, menyediakan storan selaras, papak padat, pemilik tempatan bukan atomik, kolam blok halaman selaras halaman, serta pengkomposer baca/tulis tanpa pembungkusan.

Panggilan baca/tulis selesaan semasa teras memegang penampar, ruang pengguna tidak boleh meninggalkan penunjuk eksklusif; selepas dipulangkan, penampar harus dikembalikan seperti asal. `hio_buf` membekukan kekangan ini kepada jenis: alamat stabil sepanjang kitaran hidup, pemilikan diserahkan sepenuhnya kemudian dibina semula, kegagalan atau pembatalan tidak menyalahguna alokasi.

## Penilaian Prestasi

${ ./bench.md }

## Ciri teras

- Serahan tidak meninggalkan alias: token memegang pemilikan keseluruhan blok, tiada rujukan tergantung semasa penggunaan teras.
- Alamat stabil: muatan dalaman dinaikkan ke blok kongsian sebelum diserahkan kepada teras, memindahkan token tidak mengosongkan penunjuk.
- Paparan padat: pemalaran disimpan dalam `u32`, potongan berulang tidak lagi mengalokasi.
- Kiraan bukan atom: dalam teras tunggal, integer biasa digunakan untuk mengekalkan bilangan pemilik, menjimatkan arahan atom.
- Pemilik boleh ubah padat: `LocalBufMut` menggunakan `Backing` berlabel untuk memampatkan "alokasi telanjang" dan "kepala berkongsi" dalam 32 bait; pemulihan hadapan tidak lagi memerlukan medan alamat asas berasingan.
- Pembekuan alokasi tunggal: `LocalBufMut::with_shared_cap` mengaluksikan kepala dan beban terus, kemudian `freeze` hanya menyerahkan kepala sedia ada, menjimatkan alokasi kedua.
- Statistik blok aktif: `BufPool::total_live_block_cnt` mengumpul jumlah blok dalam guna bagi lima kelas saiz.
- Pengkalian sifar salinan kumpulan: pembekuan hanya memindahkan pemilikan; blok dikembalikan apabila paparan terakhir dilepaskan, manakala pengepala disimpan dalam cache kumpulan dan diguna semula. Dalam keadaan stabil, pembekuan tidak membuat peruntukan.
- Pemegang penyatuan padat: `PooledBuf` dan `ManagedBuf` masing-masing berukuran 24 bait tetap; panjang, tahap saiz, dan penanda slot dimampatkan ke dalam satu `u32`.
- Pemulihan pengangguran: berdasarkan paras tinggi aktif, menentukan sama ada menanggalkan pemetaan atau membuang halaman terus di tempat.
- Keseragaman saiz halaman: `page_byte` membaca halaman asas proses, `io_align` mengambil yang lebih besar antara halaman asas dan `ALIGN_4K`; `page_round_up` / `page_round_down` digunakan untuk pemetaan blok halaman dan rentang pemulihan; halaman 16 KiB Apple Silicon tidak dianggap sebagai 4 KiB.
- Kegagalan tidak menghilangkan penimbal: penggabungan menyerahkan balik ralat dan penimbal bersama-sama.
- Lalai `no_std` + `alloc`: boleh dikompilasi untuk sasaran tanpa sistem operasi; `std` hanya menambah konversi ralat pustaka standard.

## Susunan fail

- `src/lib.rs`: eksport modul, semua jenis awam diimport dari akar crate.
- `src/error.rs`: `BufError` dan penukaran ke `io::Error`.
- `src/sys.rs`: Panggilan sistem privi dan cache saiz halaman, petanda halaman besar, pemetaan dan pelepasan blok halaman, pembuangan halaman sentiasa.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` dan `AlignedBuf`.
- `src/slice.rs`: `Slice` dan ciri sambungan potongan sisi baca-tulis `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`, `LocalBufMut` dan token `LocalRaw`, `LocalMutRaw`。
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` dan `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` dan `ManagedBuf`, untuk pemulangan semula penampar penerima terurus bagi backend rangkaian; `new` mengurai `buf_len` kepada kelas saiz pada masa pembinaan dan mengekangnya, `acquire` terus meminjam blok pada tahap tersebut; jika melebihi tahap maksimum, melaporkan tidak disokong.
- `src/comb.rs`: empat ciri penggabungan, serta `copy_managed` dan `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrasi lengkap boleh laksana.

## Penggunaan dan antara muka

```rust
//! Menelusuri teras `hio_buf`: storan selaras dan papak padat, pemilik tempatan bukan atomik,
//! kolam blok halaman selaras halaman, serta pengkomposer aliran berpinjam,
//! semua dipacu oleh penggerak fail tunggal ringkas atas penghantaran simulasi berpecah.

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

/// Memandu `fut` hingga selesai pada thread semasa.
///
/// Setiap penghantaran simulasi di bawah berakhir tanpa menunggu pengaktifan; satu gelung sibuk memadai.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Sumber pecahan: satu `read` menyerahkan paling banyak `frag` bait.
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
    // KESALAHAN: Salinan di bawah memulakan tepat julat `0..take`, dan `set_len` menerbitkan julat yang sama.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Bermula dari `pos` dalam beban, terdapat `take` bait boleh dibaca,
    // penampar sasaran mempunyai `buf_cap()` bait boleh ditulis.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Salinan di atas tepat sekali menginisikan `take` bait pertama.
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

/// Destinasi pecahan: satu `write` menerima paling banyak `frag` bait.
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
      // SAFETY: Selepas pecahan, setiap penampar milik sendiri sepadan dengan satu entri sah,
      // `take` masih berada dalam julat boleh baca tersebut.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ialah satu-satunya token yang tidak dikembalikan dalam panggilan ini.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Sumber terurus: `fill_buf` meminjam tingkap selagi `frag` bait.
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
  // Storan selaras dan papak padat. `slice_mut` membuka tingkap boleh tulis,
  // `read_exact` mengisinya, `into_inner` mengembalikkan pemilik, kemudian `slice`
  // membaca prafiks berinisiasi, tanpa alokasi kedua.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dua penampar milik sendiri digabungkan menjadi satu vektor tersebar-berkumpul untuk panggilan tunggal.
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

  // Pemilik tempatan. Prafiks beku dan ekor beku berkongsi alokasi yang sama,
  // penimbulan tidak menghasilkan salinan; blok ditarik balik apabila menjadi pemilik tunggal.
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

  // Kolam blok halaman. Ambil satu blok pada tahap minimum yang sesuai, isikan dengan bacaan pecahan dan bekukan tanpa salinan;
  // ketika papak beku diurai, blok dikembalikan; kawasan blok halaman kosong dilepaskan pemetaan pada pemotongan seterusnya.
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

  // Pengkomposer berpinjam. `read_exact` mengisi sumber pecahan, `write_all` mengosongkan destinasi pecahan,
  // `copy_managed_pooled` membolehkan tingkap pembaca terurus mengalir melalui blok terkolum yang sama.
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

Untuk demonstrasi lengkap yang boleh dijalankan, lihat [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Antara muka

### Penyimpanan selaras

Alamat permulaan `AlignedBuf` diselaraskan mengikut `ALIGN_4K` (4096 bait), struktur mengambil 24 bait, untuk penggunaan baca-tulis langsung; ia memegang alokasi blok sepenuhnya, boleh dipindahkan rentas benang, tetapi tidak berkongsi bait boleh ditulis.

- `try_with_cap` / `with_cap`: mengalokasi `cap` bait, panjang nampak sifar; jika susunan tidak dapat mewakili, yang pertama mengembalikan `BufError::CapOverflow`, yang kedua panik terus.
- `with_zeroed`: mengalokasi `cap` bait dan awal sifar, panjang nampak sama dengan keupayaan.
- `from_slice`: mengalokasi dan menyalin `src`, panjang nampak sama dengan panjang slais.
- `cap` / `len` / `is_empty`: keupayaan, panjang nampak dan pemeriksaan kosong.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: alamat bait pertama dan prefix nampak.
- `clear` / `truncate` / `set_len`: menyembunyikan semua bait, memendekkan, atau melaraskan panjang yang kelihatan; `set_len` ialah `unsafe`, dan pemanggil mesti memastikan panjang baharu tidak melebihi kapasiti.

Nilai kosong menggunakan penunjuk bergantung beralamat `ALIGN_4K`, slais panjang sifar masih sah; `Deref`, `AsRef` dan `AsMut` semuanya menunjuk kepada prefix nampak. Token `IoBuf` ialah alamat, keupayaan dan panjang, `IoBufMut` turut menyerahkan keseluruhan keupayaan kepada teras.

### Paparan padat

`Slice<B>` menyimpan `start..end` di atas penampar asas; dua sesaran dipampatkan kepada `u32`. `Slice<Vec<u8>>` tepat 32 bait pada sasaran 64-bit, 20 bait pada sasaran 32-bit; pemotongan semula tidak mengaluksikan.

- `Slice::new` / `new_mut`: memeriksa julat mengikut prefix dipanjangkan dan keupayaan boleh ditulis masing-masing; keluar had mengembalikan `BufError::SliceOutOfBound`, jika pemalaran hujung tidak muat dalam `u32` mengembalikan `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: mengambil balik atau meminjam pemilik, dua yang terakhir keluar dari paparan.
- `start` / `end` / `range`: pemalaran mutlak paparan dalam penimbal dasar.
- `flatten`: menggabungkan dua lapis papak menjadi satu; sesaran relatif kepada penampar paling luar.
- `IoBufExt::try_slice` / `slice`: memotong paparan bagi setiap penimbal baca-hanya, `slice` panik jika keluar had.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: memotong paparan boleh ditulis bagi setiap penimbal boleh ditulis.

`Slice` mengimplementasi `IoBuf`, `IoBufMut` dan `SetLen`: semasa penguraian, alamat dasar digerakkan ke titik permulaan nampak, token memegang alokasi blok sepenuhnya, semasa pembinaan semula, paparan sama dibina semula mengikut token.

### Vektor dua segmen

`IoPair<A, B>` ialah tupel dua penimbal, medan awam, satu panggilan boleh menyerahkan dua segmen.

- `new` / `into_inner`: membungkus dan mengambil balik dua pemilik.
- `IoVecBuf`: `vec_len` sentiasa 2, `total_len` ialah jumlah dua panjang dipanjangkan, `into_raw_vec` menulis maksimum dua item.
- `IoVecBufMut`: `total_cap` ialah jumlah dua keupayaan, `into_raw_mut_vec` menulis maksimum dua item boleh ditulis, `set_vec_len` mengisi segmen pertama dahulu kemudian mengalokasi segmen kedua.

Selepas penguraian penimbal pertama, token dipegang oleh penjaga; jika penguraian kedua panik, penjaga memulihkan yang pertama, tiada kebocoran dan tiada pelepasan berkali-kali.

### Pemilik tempatan

`LocalBuf` dan `LocalBufMut` hanya milik satu teras, kiraan rujukan diletakkan dalam `Cell<u32>`, jenis ditanda sebagai bukan `Send` dan bukan `Sync`.

`LocalBuf` mempunyai tiga cara penyimpanan: muatan yang tidak melebihi `INLINE_CAP` (23 bait) disimpan dalam nilai; muatan statik meminjam `&'static [u8]`; muatan yang lebih besar dimasukkan ke dalam blok kongsi. Blok kongsi mempunyai dua jenis kepala: blok biasa meletakkan `RcShared` 16 bait bersama muatan dalam peruntukan yang sama, kepala terpisah `DetachedShared` diperuntukkan secara berasingan, menunjuk kepada blok mentah bersaiz tepat. Hanya `LocalBuf` melaksanakan `Clone`: muatan inline disalin bait demi bait, muatan statik dikongsi, blok kongsi ditambah satu.

`LocalBuf` melaksanakan `Deref<Target = [u8]>` dan `AsRef<[u8]>`, `LocalBufMut` menambah `DerefMut` dan `AsMut<[u8]>`.

- `INLINE_CAP`: had atas muatan inline, pemalar 23.
- `new` / `from_static`: nilai kosong tidak mengalokasi, muatan statik tidak disalin.
- `copy_from_slice`：salin muatan ke dalam nilai dalam talian atau blok kongsi biasa。
- `from_vec`：muatan tidak melebihi `INLINE_CAP` disalin dalam talian；muatan yang lebih besar terus mengambil alih penugasan tumpukan `Vec`，tiada salinan dan tiada penugasan semula；vektor kosong diproses sebagai salinan biasa dan dibebaskan sendiri。
- `len` / `is_empty` / `as_slice`: bait nampak.
- `slice`: muatan dalaman disalin ke nilai dalaman baharu; muatan statik dan blok kongsian dikongsikan tanpa salinan, blok kongsian ditambah satu dahulu sebelum penunjuk digerakkan maju.
- `split_to` / `split_off`: membahagikan bait nampak kepada dua bahagian pada kedudukan yang dinyatakan, blok kongsian hanya menambah rujukan dan memindahkan penunjuk, muatan dalaman disalin di tempat.
- `try_into_mut`：berjaya hanya jika muatan ialah blok kongsi biasa atau blok header berasingan dan `ref_cnt == 1`；dalam talian、statik、masih ada pemilik lain，serta blok perbendaharaan semua dikembalikan seperti biasa。Blok header berasingan akan melepaskan header secara serentak，dipulihkan sebagai buf boleh tulis tanpa header mengikut alamat asas dan kapasiti asal。Apabila berjaya，`len > 0` dari `ptr` ke hujung blok boleh ditulis，`len == 0` terus memulangkan prefiks。

`IoBuf::into_raw` bagi `LocalBuf` menaikkan muatan dalaman tidak kosong ke blok kongsian dahulu, memindahkan token tidak mengosongkan alamat yang diserahkan kepada teras; dalaman kosong mengembalikan alamat bergantung panjang sifar. Token `LocalRaw` memegang nilai asal sepenuhnya, `from_raw` mengambil balik terus.

`LocalBufMut` tiada laluan dalam talian，dan tidak melaksanakan `Clone`：`with_cap` apabila `cap > 0` terus menugaskan blok telanjang tanpa header tepat `cap` bait，tiada header tambahan，jadi permintaan 4 KiB tepat akan mencapai kelas saiz 4 KiB perugak；`cap == 0` seperti `new` tiada penugasan。Pemusnah eksklusif terus membebaskan blok telanjang。

- `new` / `with_cap` / `with_shared_cap`: mencipta nilai kosong, memperuntukkan blok mentah bersaiz tepat `cap` bait, atau memperuntukkan kepala kongsi dan muatan sekali gus, untuk diserahkan terus oleh `freeze` berikutnya.
- `len` / `cap` / `is_empty` / `remaining_mut`: panjang nampak, keupayaan, pemeriksaan kosong dan baki boleh ditulis.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: baca-tulis bait nampak dan pelarasan panjang, `set_len` ialah `unsafe`.
- `clear`：sembunyikan semua bait，dan apabila ia pemilik tunggal，prefix yang dikosongkan di kepala blok dikira semula ke kapasiti；blok header berasingan akan melepaskan header secara serentak，dipulihkan kepada keadaan tanpa header。
- `reserve`：apabila kapasiti baki mencukupi，tiada penugasan；pemilik tunggal dan seluruh blok mencukupi，prefix dipindahkan kembali ke kepala blok dan prefix dipulangkan；jika tidak，tugaskan blok telanjang baharu，kapasiti diambil nilai maksimum dari `len + additional`、`GROW_MIN`（64）dan dua kali kapasiti lama，kemudian salin prefix。
- `put_slice` / `put_u8`: pastikan ruang dahulu sebelum menambah.
- `split_to_frozen` / `freeze`：bekukan `at` bait pertama atau seluruh segmen kepada `LocalBuf` hanya-baca，berkongsi blok yang sama dengan nilai boleh ubah dan julat tidak bertindih；blok tanpa header apabila dikongsi kali pertama diberi header berasingan，`freeze` untuk muatan tidak melebihi `INLINE_CAP` diubah kepada salin dalam talian dan bebaskan blok telanjang。

`LocalMutRaw` ialah token yang diserahkan kepada teras; `into_raw` bagi `LocalBufMut` menyerahkan prefix nampaknya, `into_raw_mut` menyerahkan keseluruhan keupayaan.

### Saiz halaman dan penjajaran

`ALIGN_4K` (4096) hanyalah penjajaran minimum I/O langsung, tidak sama dengan halaman asas teras: halaman asas Apple Silicon ialah 16 KiB, sesetengah arm64 Linux ialah 64 KiB. Panjang pemetaan `PageArena`, rentang pemulihan `discard_range` serta sesaran `F_NOCACHE`/tulisan langsung backend mesti dikira mengikut halaman asas.

- `page_byte`: halaman asas proses semasa; di Unix, diurai oleh `sysconf(_SC_PAGESIZE)`. Dengan `feature = "std"`, `OnceLock` hanya mengekang sekali; binaan `no_std + alloc` bertanya setiap kali tanpa `OnceLock`; Windows, Miri dan bare metal kembali kepada `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; I/O langsung dan penghantaran bebas-cache tahap peranti menggunakan kehalusan ini secara seragam.
- `page_round_up` / `page_round_down`: membundarkan panjang ke atas/ke bawah kepada halaman asas penuh; apabila pembundaran atas melimpah, tepu kepada `usize::MAX`; jika perlu mengaluksikan, masih ditolak oleh semakan susun atur.
- `PageArena`: `try_new` membundarkan ke atas kepada halaman asas penuh; `len` sentiasa gandaan integer halaman asas. `discard_range` hanya mengecut ke dalam kepada halaman asas penuh; julat merentas halaman tidak merosakkan data sub-halaman yang masih hidup.

### Kolam blok halaman

`SizeClass` ialah lima kelas saiz blok, `CLASS_CNT` ialah 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` masing-masing 1, 2, 4, 16 dan 64 KB.
- `block_per_arena`: tiga kelas pertama setiap arena blok halaman 64 blok, `K16` ialah 32 blok, `K64` ialah 16 blok.
- `arena_byte_len`: saiz blok darab bilangan blok, sentiasa gandaan integer 4KB.
- `for_size`: kelas minimum yang mampu menampung saiz tersebut, sifar atau melebihi 64 KB mengembalikan `None`.

`PoolCfg` menggambarkan strategi pemulihan, `new` secara lalai tidak menyimpan arena blok halaman, pemulihan berlaku selepas dua ketuk pengangguran berturutan.

- `with_min_keep_arena` / `min_keep_arena`: bilangan arena blok halaman yang disimpan sekurang-kurangnya bagi setiap kelas semasa pengangguran.
- `with_idle_tick_min` / `idle_tick_min`: berapa banyak ketuk pengangguran berturutan sebelum pemulihan dibenarkan.

`BufPool` dalam teras tunggal memegang lima darjah kawasan blok halam，setiap kawasan blok halam dipetakan terus daripada teras，status blok dipadatkan ke dalam bitmap `u64`：64 kawasan blok halam pertama bit tersedia dalam talian pada tong，yang lebih banyak diletakkan dalam bitmap pelengkap。Pengagihan dan pemulangan ialah laluan panas dalam talian；semasa pemulangan，hanya apabila kawasan blok halam berubah daripada penuh kepada mempunyai blok kosong barulah bit tersedia ditulis，situasi lain tidak menyentuh bitmap。Status tong diletakkan dalam `UnsafeCell`，setiap operasi hanya mengambil pinjaman eksklusif sekali dalam panggilan yang sama dan tamat segera，tiada konflik pinjaman，dan tidak menanggung pemeriksaan masa laksana `RefCell`；`handle_cnt` diletakkan di medan pertama struktur，berkongsi baris kasa pertama dengan pengiraan `Rc` dan medan panas tong pertama，laluan pemulangan membacanya dahulu，kemudian memutuskan sama ada menyentuh status kosong。

- `new` / `with_cfg` / `cfg`: mencipta kolam dan membaca atau menetapkan strategi.
- `alloc` / `alloc_for`: meminjamkan blok kelas yang dinyatakan atau saiz minimum yang mampu ditampung, yang kedua mengembalikan `None` untuk sifar dan saiz luar biasa.
- `trim_idle_rss`: menerima bacaan nanosaat monotonik, menganggar paras tinggi menggunakan purata bergerak berpemberat eksponen integer, memutuskan pemetaan kawasan blok halaman terbiar atau membuang halaman kekal secara setempat, serta melepaskan pengepala beku yang disimpan dalam cache; ia mengembalikan jumlah yang dikitar semula.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blok aktif satu aras atau keseluruhan, kawasan blok halaman terpeta dan bilangan bait terpeta.
- Klon hanya menambah kiraan pemegang; apabila pemegang terakhir dilepaskan, arena blok halaman sepenuhnya penganggur segera ditanggalkan pemetaannya, arena blok halaman sibuk dilepaskan sendiri apabila blok terakhir dikembalikan.
- `PoolInner` melaksanakan `ReclaimHook`, `on_reclaim` bagi `BufPool` memajukan kepada `trim_idle_rss`; kriteria `has_reclaim` selaras dengan baki keadaan mantap `trim_idle_rss`, kawasan blok halaman yang dikekalkan dalam keadaan mantap dan telah membuang halaman kekal tidak dikira boleh dituntut semula, gelung kekosongan boleh tertidur panjang.
- `reclaim_weak`: mengembalikan `Weak<dyn ReclaimHook>` yang terikat kepada keadaan kolam berkongsi. Hooks hidup bersama kawasan blok halaman; pemacu tidak perlu lagi memegang `Rc<BufPool>` yang wujud semata-mata untuk `Weak` ketika mendaftar hooks pemulihan.

`PooledBuf` ialah blok boleh ditulis yang dipinjamkan, penguraian, pembekuan atau pelepasan token akan mengembalikan blok ke arena blok halaman.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: panjang nampak, saiz blok, kelas dan pelarasan panjang.
- `as_slice` / `as_mut_slice` / `set_len`: bait nampak dan pelarasan panjang `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: memberikan paparan belum dimulakan bagi keseluruhan blok serta alamat bait pertamanya, tanpa terjejas oleh pemendekan `len`; pemanggil yang mengekalkan headroom/tailroom boleh terus mengakses sebarang ofset walaupun `len` bernilai sifar, tanpa perlu menyimpan alamat asas secara manual. `as_uninit_mut` ialah kaedah `unsafe`, dan pemanggil mesti memastikan awalan yang kelihatan kekal telah dimulakan.
- `open_mut`：memperluas panjang yang kelihatan mengikut keperluan sehingga `offset + need` dan mengembalikan slais boleh ditulis, sambil melewati pengisian sifar berulang bagi blok yang telah diinisialisasi sepenuhnya; hanya mengisi kawasan hujung yang belum ditulis dengan sifar mengikut keperluan jika semantik blok penuh telah rosak melalui penulisan pada paparan yang belum diinisialisasi.
- `freeze`: membekukan bait yang kelihatan menjadi `LocalBuf`, dan menggantikan pengepala dengan pengepala blok yang mempunyai fungsi panggilan balik pelepasan tersuai; pengepala diambil daripada cache kumpulan, dikembalikan dan disimpan semula dalam cache apabila paparan terakhir dimusnahkan. Dalam keadaan stabil, pembekuan dan pelepasan tidak membuat sebarang peruntukan. Walaupun semua pemegang kumpulan telah dilepaskan, blok tetap dikembalikan ke kawasan blok halaman yang betul; nilai kosong dikembalikan secara langsung.
- Implementasi `IoBuf`, `IoBufMut` dan `SetLen`; token `PooledRaw` memegang blok sepenuhnya.

### Penggabungan

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` dan `WriteAtRentExt` dilaksanakan secara automatik bagi semua aliran sepadan, mengembalikan `impl Future` asli, tanpa pembungkusan.

- `read_exact`：isi `0..buf_cap()`；laluan pertama terus menyerahkan penimbal kepada aliran、tidak dibungkus `Slice`，apabila penuh terus pulangkan，hanya baca separa atau `Interrupted` yang masuk ke gelung sambungan；kapasiti sifar terus berjaya，melebihi `u32::MAX` ditolak sebelum penyerahan；sumber tamat awal laporkan `UnexpectedEof`，aliran mengecilkan penimbal laporkan `InvalidData`。
- `write_all`：tulis keseluruhan prefix yang diinisialisasi；laluan pertama juga menyerahkan penimbal secara langsung，selesai menulis sekali terus pulangkan；penerima tidak menerima sebarang bait laporkan `WriteZero`。
- `write_vec_all`: menulis keseluruhan vektor mengikut `total_len`; selepas sebahagian ditulis, kursor dalaman menyembunyikan bait yang diterima, pusingan seterusnya meneruskan dari kedudukan yang betul. Mengembalikan `(hasil, bilangan bait diterima, vektor asal)`; kegagalan turut memberikan prafiks tertulis, pihak pemanggil menentukan sama ada boleh membalas seluruh segmen.
- `write_pair_all`: menghantar dua segmen penimbal sekaligus melalui `IoPair`; jika lapisan penghantaran tidak menerima sebarang bait dan menolak penulisan berselerak-berhimpun dengan `Unsupported`, maka secara automatik kembali kepada dua `write_all` berurutan dan memulangkan kedua-dua penimbal seperti asal.
- `read_exact_at`: dengan `&self` baca terkawal kedudukan serentak dari `off`, pemalaran bergerak maju mengikut kemajuan; penjumlahan pemalaran melebihi `u64` laporkan `BufError::OffsetOverflow`.
- `write_all_at`: menulis keseluruhan awalan yang telah dimulakan dengan kedudukan `&self`, membenarkan penulisan serentak pada segmen yang tidak bertindih pada pemegang yang sama.

Apabila kaedah berlalat, penimbal dikembalikan bersama ralat.

### Salinan diuruskan

`copy_managed` dan `copy_managed_pooled` menulis tetingkap yang dipinjamkan oleh pembaca diuruskan setiap kali ke penghujung penulisan, tetingkap dahulu disalin ke simpanan sementara, kemudian `consume` berundur, barulah penyerahan penulisan, maka penulisan tidak meminjam penimbal cincin pembaca.

- Kedua-dua berkongsi gelung yang sama: hanya dapatkan semula apabila keupayaan storan sementara tidak mencukupi tingkap semasa, jika tidak, guna semula; tingkap dahulu disalin mentah ke storan sementara dan `set_len`, kemudian `consume` untuk bersara.
- `copy_managed`: pusingan pertama mengaluksikan `LocalBufMut` tanpa kepala berkapasiti tetap 64 KB sebagai storan sementara.
- `copy_managed_pooled`: pusingan pertama mengambil blok minimum mampu ditampung dari kolam mengikut saiz tetingkap, apabila tetingkap membesar maksimum sehingga `K64`, melebihi semua kelas laporkan `InvalidInput`; blok simpanan dari kolam, kegagalan atau pembatalan dikembalikan terus.
- Keduanya mengembalikan jumlah keseluruhan bait yang diterima oleh penghujung penulisan, kiraan melebihi `u64` laporkan `InvalidData`.

Perbezaan keduanya hanya pada sumber simpanan: yang pertama membina blok tumpukan sendiri, yang kedua menggunakan semula blok kolam.

### Ciri dan kawalan kompilasi

`std` aktif secara lalai; setelah ditutup, dikompilasi dengan `#![no_std]` + `alloc`, boleh digunakan pada sasaran tanpa sistem operasi seperti `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: mengekalkan tingkah laku hos tanpa perubahan.
- `std`: hanya menambah penukaran kepada `std::io::Error`, serta meneruskan `hio_trait/std` dan `thiserror/std` secara telus.
- Bergantungan `libc` Unix menutup ciri lalai, maka binaan `#![no_std]` dengan `--no-default-features` boleh digunakan.

Tanpa `std`, `BufError` masih boleh ditukarkan kepada `hio_trait::IoError`; hanya konversi kepada `std::io::Error` dikawal. Alokasi blok halaman untuk sasaran bare metal menggunakan `alloc_zeroed` pengalokasi global; pelepasan melalui `dealloc`; `discard_chunk` mengembalikan `false`.

### Ralat

`BufError` mempunyai tiga variasi: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` dan `OffsetOverflow { off, delta }`. Apabila `std` diaktifkan, konversi kepada `io::Error` dipetakan secara seragam kepada `InvalidInput`; dalam mana-mana gabungan ciri, boleh ditukarkan kepada `hio_trait::IoError`.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }
