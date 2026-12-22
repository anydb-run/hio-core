# hio_buf

hio çalışma zamanı üçün bufer əsas təbəqəsi, tək-çəkrək hadisə dövrü üçün düz rətlənmiş saxlanma, sıx görünüş, atomik olmayan lokal sahiblik, səhifə-düz rətlənmiş səhifə bloku hovuzu və qutulaşmadan oxuma-yazma kombinatoru təmin edir.

Tamamlanma-şəkilli oxuma-yazma çağırışlarında kernel buferi saxladığı müddətdə istifadəçi modunda təkbaşına imlec qoyulmamalıdır, qayıtdan sonra bufer orijinal halında təhvil verilməlidir. `hio_buf` bu məhdudiyyətləri tiplərə bənd edir: ünvan həyat dövrü ərzində sabit qalır, sahiblik tam təhvil olunur və yenidən qurulur, uğursuzluq və ya ləğv zamanı bölmə axını baş vermir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Təslimdə alias qalmır: token tam blok sahibini saxlayır, kernel istifadə etdiyi müddətdə asılı istinad yoxdur.
- Ünvan sabitliyi: inline yük kernelə verilməzdən əvvəl ortaq bloka qaldırılır, tokeni köçürmək imleci əsassızlaşdırmır.
- Sıxı görünüş: ofsetlər `u32`-də saxlanılır, təkrar kəsimlər bölmə tələb etmir.
- Atomik olmayan sayğac: tək çekirdekdə adi int-lərlə sahib sayı idarə olunur, atomik təlimatlar ləğv edilir.
- Sıx dəyişən sahiblik: `LocalBufMut` işarəli `Backing` vasitəsilə "çıl bölməni" və "paylaşılan başlığı" 32 bayta sığdırır, ön tərəf geri qaytarması ayrıca əsas ünvan sahəsi tələb etmir.
- Tək bölmə dondurması: `LocalBufMut::with_shared_cap` birbaşa başlıq və yükü bölməyə alır, bundan sonra `freeze` yalnız mövcud başlığı ötürür, ikinci bölməni ləğv edir.
- Aktiv bloq statistikasi: `BufPool::total_live_block_cnt` beş ölçü sinifinin istifadə olunan bloqlarını cəmləyir.
- Havuzlaşdırılmış sıfır-koç: dondurma yalnız mülkiyyəti ötürür, blok son görünüş sərbəst buraxıldıqda geri qaytarılır, başlıq havuzun keşində saxlanaraq yenidən istifadə olunur, sabit vəziyyətdə dondurma zamanı ayırma aparılmır.
- Kompakt havuzlaşdırılmış tutacaqlar: `PooledBuf` və `ManagedBuf` sabit 24 baytdır, uzunluq, səviyyə və yuva nişanları bir `u32`-də sıxılır.
- Boş qaytarış: aktiv hündürlük səviyyəsinə əsasən ya əlaqənin həll edilməsi, ya da daimi səhifələrin yerindəcə atılması seçilir.
- Səhifə ölçüsünün bənzəməsi: `page_byte` prosesin əsas səhifəsini oxuyur, `io_align` əsas səhifənin və `ALIGN_4K`-ın böyüyünü götürür, `page_round_up` / `page_round_down` səhifə bloku xəritələməsi və geri qaytarma məsafəsi üçün xidmət edir; Apple Silicon-da 16 KiB səhifələr 4 KiB kimi qəbul edilmir.
- Uğursuzluq buferi itməz: birləşdirici xəta və buferi birlikdə geri qaytarır.
- Default `no_std` + `alloc`: əməliyyat sistemi hədəfi olmasa belə kompilasiya olunur, `std` yalnız standart kitabxana səhv çevrilmələrini əlavə edir.

## Fayl düzülüşü

- `src/lib.rs`: modul eksportları, bütün ictimai tiplər crate kökündən idxal olunur.
- `src/error.rs`: `BufError` və `io::Error`-ə çevrilməsi.
- `src/sys.rs`: privat sistəm çağırışları və səhifə ölçüsü keşi, böyük səhifə göstərişləri, səhifə bloku xəritələməsi və azad edilməsi, davamlı səhifələrin atılması.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` və `AlignedBuf`.
- `src/slice.rs`: `Slice` və oxuma-yazma tərəflər üçün kəsim genişləndirmə xüsuliyyətləri `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`, `LocalBufMut` və tokenlar `LocalRaw`, `LocalMutRaw`.
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` və `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` və `ManagedBuf`, şəbəkə arxa tərəfinin idarə olunan qəbul buferlərinin təkrar istifadəsi üçün; `new` qurucuda `buf_len`-i ölçü sinifinə çevirir və keşləyir, `acquire` birbaşa bu sinfdən blok götürür, maksimum sinfdən yuxarı olduqda dəstəklənmədiyi bildirilir.
- `src/comb.rs`: dörd birləşdirici xüsuliyyəti, və `copy_managed` və `copy_managed_pooled`.
- `examples/buf_basic.rs`: tam icra olunan nümayiş.

## İstifadə və interfeys

```rust
//! `hio_buf`-un əsaslarını araşdırır: düz rətlənmiş saxlanma və sıx görünüş, atomik olmayan lokal sahiblik,
//! səhifə-düz rətlənmiş səhifə bloku hovuzu və icarə-şəkilli axın kombinatoru,
//! hamısı parçalanmış simulyasiya ötürmələrində sadə tək-fayl icraçı tərəfindən idarə olunur.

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

/// Mövcud əlaya `fut`-u tamamlanana qədər sür.
///
/// Aşağıdakı simulyasiya ötürmələrinin heç biri yandırma gözləmədən bitir, tək məşğul dövr kifayət edir.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Parça mənbəyi: tək `read` çağırışı ən çox `frag` bayt təhvil verir.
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
    // TƏHLÜKƏSİZLİK: Aşağıdakı kopyalama `0..take` aralığını tam olaraq ilkinləşdirir və `set_len` eyni aralığı yayımlayır.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Yükdə `pos`-dan `take` qədər oxuna bilən bayt var,
    // məqsəd buferində `buf_cap()` qədər yazıla bilən bayt saxlayır.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Yuxarıdakı kopyalama tamamilə ilk `take` baytını təyin etdi.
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

/// Parça məqsədi: tək `write` çağırışı ən çox `frag` bayt qəbul edir.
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
      // SAFETY: Bölündəndən sonra hər öz buferi keçərli bir cədvəl məqamına uyğundur,
      // `take` hələ də oxuna bilən intervalda qalır.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` bu çağırışda bərpası edilməmiş yeganə imlecdir.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// İdarə olunan mənbə: `fill_buf` ən çox `frag` bayt pəncərəni icarəyə verir.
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
  // Düz rətlənmiş saxlanma və sıx görünüş. `slice_mut` yazıla bilən pəncərəni açır,
  // `read_exact` onu doldurur, `into_inner` sahibliyi qaytarır, sonra `slice`
  // təyin edilmiş prefiksi oxuyur, ikinci bölmə aparılmır.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // İki öz bufer bir ayrılıb-toplanmış vektora birləşir, tək çağırış üçün istifadə olunur.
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

  // Lokal sahiblik. Donmuş prefiks və donmuş mətn eyni bölməni paylaşır,
  // kəsik kopya yaranmır, blok yeganə sahibliyi qələbəyə aldığında geri qaytarılır.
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

  // Səhifə bloku hovuzu. Ən kiçik uyğun sinfdən bir blok götür, parça oxuma ilə doldur və kopyasız dondur;
  // donmuş görünüşün yerdə edilməsində blok qaytarılır, boş səhifə bloku zonası növbəti qırtma zamanı xəritədən azad edilir.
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

  // İcarə-şəkilli kombinator. `read_exact` parça mənbəsini doldurur, `write_all` parça məqsədini boşaldır,
  // `copy_managed_pooled` idarə olunan oxuyucunun pəncərəsini eyni hovuzlaşdırılmış blokdan keçirir.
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

Tam işləyən nümunəni [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) faylında tapmaq olar.

## İnterfeys

### Hizalı saxlama

`AlignedBuf`-ın başlanğıc ünvanı `ALIGN_4K` (4096 bayt) üzrə hizalanır, strukt 24 bayt tutur, birbaşa oxuma-yazma üçün xidmət edir; o, tam blok bölməsini eksklüziv saxlayır, cross-thread köçürülə bilər, amma yazıla bilən baytları paylaşmır.

- `try_with_cap` / `with_cap`: `cap` bayt bölmə, görünən uzunluq sıfır; düzülüş təmsil olunmadıqda ilki `BufError::CapOverflow` qaytarır, ikincisi birbaşa panika atır.
- `with_zeroed`: `cap` bayt bölmə və sıfırla təchiz et, görünən uzunluq qabiliyyətə bərabər.
- `from_slice`: `src`-i bölmə və kopyala, görünən uzunluq kəsikin uzunluğuna bərabər.
- `cap` / `len` / `is_empty`: qabiliyyət, görünən uzunluq və boşluq yoxlaması.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ilk bayt ünvanı və görünən prefiks.
- `clear` / `truncate` / `set_len`: bütün baytları gizlədir, kəsir və görünən uzunluğu tənzimləyir; `set_len` `unsafe`-dir, çağırıcı yeni uzunluğun tutumdan çox olmamasını təmin etməlidir.

Boş dəyər ünvansız `ALIGN_4K` asılı imlec istifadə edir, sıfır uzunluq kəsik hələ də etibarlıdır; `Deref`, `AsRef` və `AsMut` bütün görünən prefiksləri göstərir. `IoBuf` token ünvansız, qabiliyyət və uzunluqdur, `IoBufMut` isə tam qabiliyyəti kernelə verir.

### Sıxı görünüş

`Slice<B>` alt bufer üzərində `start..end` saxlayır, iki ofset `u32`-a sıxışdırılır, `Slice<Vec<u8>>` 64-bit hədəflərdə tam 32 bayt, 32-bit hədəflərdə 20 bayt, yenidən kəsmə bölmə tələb etmir.

- `Slice::new` / `new_mut`: müvafiq olaraq təchiz edilmiş prefiks və yazıla bilən qabiliyyətə görə diapazon yoxlayır; hüdudan kənara `BufError::SliceOutOfBound`, son ofset `u32`-ə sığmadıqda `CapOverflow` qaytarır.
- `into_inner` / `as_inner` / `as_inner_mut`: sahibliyi alma və ya qirayə götürmə, son ikisi görünüşdən çıxır.
- `start` / `end` / `range`: görünüşün alt buferdəki mütləq ofsetləri.
- `flatten`: iki qat görünüşü bir qata birləşdirir, ofsetlər ən xarici buferə nisbətdə.
- `IoBufExt::try_slice` / `slice`: hər oxuma-yalnız buferi üçün görünüş kəsimi, `slice` hüdudan kənara çıxanda panika atır.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: hər yazıla bilən bufer üçün yazıla bilən görünüş kəsimi.

`Slice` `IoBuf`, `IoBufMut` və `SetLen`-i həyata keçirir: parçalananda alt ünvan görünən başlanğıca qaldırılır, token tam blok bölməsini saxlayır, bərpada token üzrə eyni görünüş yenidən qurulur.

### İki seqmentli vektor

`IoPair<A, B>` iki buferin cətləridir, sahələri açıqdır, bir çağırımla iki seqment təqdim oluna bilər.

- `new` / `into_inner`: iki sahibliyi sarğımla və geri alma.
- `IoVecBuf`: `vec_len` həmişə 2-dir, `total_len` iki təchiz edilmiş uzunluğun cəmi, `into_raw_vec` ən çox iki cədvəl elementini yazır.
- `IoVecBufMut`: `total_cap` iki qabiliyyətin cəmi, `into_raw_mut_vec` ən çox iki yazıla bilən cədvəl elementini yazır, `set_vec_len` əvvəl birinci seqmentı doldurur, sonra ikinci seqmentə təyinat verir.

İlk bufer parçalandıqda əvvəlcə qoruyucu tokeni saxlayır, ikinci parçalanma panika atanda qoruyucu birincini bərpalar, nə əritmə, nə də təkrar azad etmə yoxdur.

### Lokal sahib

`LocalBuf` və `LocalBufMut` yalnız bir çekirdekə məxsusdur, istinad sayğacları `Cell<u32>`-də saxlanılır, tip nə `Send` nə də `Sync` işarəlidir.

`LocalBuf` üçün üç saxlama üsulu var: `INLINE_CAP` (23 bayt)-dan böyük olmayan yüklər qiymət daxilində saxlanılır; statik yüklər `&'static [u8]` mənşəyindən istifadə olunur; daha böyük yüklər isə ortaq bloka yerləşdirilir. Ortaq blokların iki başlığı mövcuddur: adi blok 16 baytlıq `RcShared`-ı və yüklü eyni təyinedə saxlayır, ayrılıb başlıq `DetachedShared` isə ayrıca təyin olunur və dəqiq ölçülü xam bloka istinad göstərir. Yalnız `LocalBuf` `Clone`-u həyata keçirir: daxili yüklər bayt-bayt kopyalanır, statik yüklər paylaşılır, ortaq blok bir artırılır.

`LocalBuf` `Deref<Target = [u8]>` və `AsRef<[u8]>` həyata keçirir, `LocalBufMut` isə əlavə olaraq `DerefMut` və `AsMut<[u8]>` dəstəkləyir.

- `INLINE_CAP`: daxili yük limiti, sabit 23.
- `new` / `from_static`: boş dəyər bölmə etmir, statik yük kopyalanmır.
- `copy_from_slice`: yükü daxili dəyəriyə və ya normal ortaq bloqa kopyalayır.
- `from_vec`: `INLINE_CAP`-dan çox olmayan yük daxili kopyalanır; daha böyük yük `Vec`-in yığın yerləşdirməsini birbaşa devralır — nə kopyalama, nə yenidən yerləşdirmə aparılmır; boş vektor normal kopyalama kimi işlənir və öz-özünə azad olunur.
- `len` / `is_empty` / `as_slice`: görünən baytlar.
- `slice`: inline yük yeni inline qiymətə kopyalanır; statik və ortaq bloklar sıfır kopyalama ilə paylaşılır, ortaq blok əvvəl artırılır və sonra imlec qaldırılır.
- `split_to` / `split_off`: göstərilən mövqeedə görünən baytları ikinə böl, ortaq blok yalnız istinadı artırır və imleci köçürür, inline yük yerindəcə kopyalanır.
- `try_into_mut`: yalnız yük normal ortaq blok və ya ayrılmış başlıq bloqu olduqda və `ref_cnt == 1` olduqda uğur qazandırır; daxili, statik, hələ digər sahibə malik olanlar və toplanmış bloklar olduğu kimi qaytarılır. Ayrılmış başlıq bloqu başlıqdan ayrılır, ilkin əsas ünvani və qabiliyyət əsasında başlıqsız yazıla bilən bufera bərpasına qaytarılır. Uğur hallarında `len > 0` olduqda `ptr`-dan blokun sonuna qədər yazıla bilir, `len == 0` olduqda ön qısm birbaşa geri qaytarılır.

`LocalBuf`-un `IoBuf::into_raw`-ı boş olmayan inline yükü əvvəlcə ortaq bloka qaldırır, tokeni köçürmək kernelə verilən ünvanı əsassızlaşdırmır; boş inline uzunluğu sıfır olan asılı ünvan qaytarır. Token `LocalRaw` original qiyməti tam saxlayır, `from_raw` birbaşa geri alır.

`LocalBufMut`-ın daxili yolu yoxdur və `Clone` implement etmir: `with_cap` `cap > 0` olduqda dəqiq `cap` bayt başlıqsız xam blok birbaşa yerləşdirilir, heç bir başlıq əlavə olunmur, beləliklə 4 KiB tələbi tamamilə ayrılanın 4 KiB ölçü sinfinə düşür; `cap == 0` `new` kimi yerləşdirmə aparılmır. Müstəqil azad edilmə xam bloku birbaşa azad edir.

- `new` / `with_cap` / `with_shared_cap`: boş qiymət yaradır, dəqiq `cap` baytlıq xam blok təyin edir və ya ortaq başlıq ilə yüklü birbaşa təyin edir, bundan sonrakı `freeze` üçün birbaşa ötürməyə uyğun gəlir.
- `len` / `cap` / `is_empty` / `remaining_mut`: görünən uzunluq, qabiliyyət, boşluq yoxlaması və qalan yazıla bilən.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: görünən baytların oxuma-yazması və uzunluq tənzimi, `set_len` `unsafe`-dir.
- `clear`: bütün baytları gizlədir və təkcə sahib olduqda blok başında boşalan ön qısmı qabiliyyətə geri hesablayır; ayrılmış başlıq bloqu eyni zamanda başlıqdan ayrılır və başlıqsız vəziyyətə qaytarılır.
- `reserve`: qalan qabiliyyət kifayət olduqda yerləşdirmə aparılmır; təkcə sahibdirlər və bütün blok kifayət olduqda ön qısm blok başına köçürülərək geri qaytarılır; əks halda yeni xam blok yerləşdirilir, qabiliyyət `len + additional`, `GROW_MIN` (64) və köhnə qabiliyyətin iki misli üçündən ən böyük dəyərlə müəyyən edilir, sonra ön qısm kopyalanır.
- `put_slice` / `put_u8`: əvvəl yer təmin et, sonra əlavə et.
- `split_to_frozen` / `freeze`: ilk `at` baytını və ya bütün müddəti yalnız oxunan `LocalBuf`-a dondurur, dəyişən dəyərlə eyni bloğu paylaşır və müddətlər üst-üstə düşmür; başlıqsız blok ilk paylaşımda ayrılmış başlıq əlavə olunur, `freeze` `INLINE_CAP`-dan çox olmayan yük üçün daxili kopyalamaya çevrilir və xam blok azad olunur.

`LocalMutRaw` kernelə verilən tokendir; `LocalBufMut`-un `into_raw` görünən prefiksi verir, `into_raw_mut` tam qabiliyyəti verir.

### Səhifə ölçüsü və düz rətlənmə

`ALIGN_4K` (4096) yalnız birbaşa I/O üçün minimum düz rətlənmədir, kernel əsas səhifəsinə bərabər deyil: Apple Silicon-da əsas səhifə 16 KiB-dır, bəzi arm64 Linux-da isə 64 KiB. `PageArena`-ın xəritə uzunluğu, `discard_range`-in geri qaytarma məsafəsi və arxa tərəfin `F_NOCACHE`/birbaşa yazma ofsetləri hamısı əsas səhifəyə görə hesablanmalıdır.

- `page_byte`: cari prosesin əsas səhifəsi, Unix-da `sysconf(_SC_PAGESIZE)` ilə təyin edilir; `feature = "std"` istifadə olunanда `OnceLock` ilə bir dəfə keşləyir, `no_std + alloc` quruluşunda hər sorğuda yoxlayır, `OnceLock` istifadə olunmur; Windows, Miri və çıplaq hədəflər üçün `ALIGN_4K`-a qayıdır.
- `io_align`: `ALIGN_4K.max(page_byte())`, birbaşa I/O və təsvirci səviyyəli keşsiz ötürmələr bu hissəcni birlikdə istifadə edir.
- `page_round_up` / `page_round_down`: uzunluğu yuxarıya/aşağıya tam əsas səhifəyə yuvarlaq edir; yuxarı yuvarlaqlaşma daşması zamanı `usize::MAX`-a doyma, bölmə tələb olunanда layout yoxlaması rədd edir.
- `PageArena`: `try_new` özlüyü tam əsas səhifəyə yuxarıya yuvarlaqlaşdırır, `len` həmişə əsas səhifənin tam qatıdır; `discard_range` yalnız içəri tam əsas səhifəyə çəkər, səhifələr arası aralıq hələ yaşayan alt səhifə məlumatlarına zərər vermir.

### Səhifə blok hovuzu

`SizeClass` beş dərəcə blok ölçüsüdür, `CLASS_CNT` 5-dir.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` müvafiq olaraq 1, 2, 4, 16 və 64 KB-dır.
- `block_per_arena`: ilk üç dərəcə hər səhifə blok arены 64 blok, `K16` 32 blok, `K64` 16 blok.
- `arena_byte_len`: blok ölçüsü blokların sayına vurulur, həmişə 4KB-nin tam katəlidir.
- `for_size`: bu ölçüyə sığan ən kiçik dərəcə, sıfır və ya 64 KB-dan yuxarı `None` qaytarır.

`PoolCfg` qaytarış strategiyasını təsvir edir, `new` defolt olaraq səhifə blok arены saxlamır, ardıcıl iki boş zəncirdən sonra qaytarır.

- `with_min_keep_arena` / `min_keep_arena`: hər dərəcə boş olduqda ən azı saxlanacaq səhifə blok arены sayı.
- `with_idle_tick_min` / `idle_tick_min`: neçə ardıcıl boş zəncirdən sonra qaytarışa icazə verilir.

`BufPool` tək nüvə daxilində beş pilləli səhifə blok sahələrini saxlayır; hər səhifə blok sahəsi birbaşa kerndən xəritələnir, blok vəziyyəti `u64` bit xəritəsinə sıxışdırılır: ilk 64 səhifə blok sahəsinin boş yer bitləri kovada daxili saxlanılır, digərləri əlavə bit xəritəsinə qoyulur. Yerləşdirmə və qaytarma daxili isti yollardır; qaytarma zamanı yalnız səhifə blok sahəsi tam dolduqdan sonra boş blok var vəziyyətinə keçəndə boş yer biti yazılır, digər hallarda bit xəritəsinə toxunulmur. Kova vəziyyəti `UnsafeCell`-də saxlanılır; hər əməliyyat eyni çağırma daxilində yalnız bir dəfə müstəqil borc götürülür və dərhal bitir — borc münaqişəsi yaranmır, `RefCell`-ın iş zamanı yoxlaması da ödənmir; `handle_cnt` strukturun ilk sahəsi qoyulur, `Rc` saylayıcısı və ilk kovanın isti sahələri ilə ilk keş sətirini paylaşır; qaytarma yolu əvvəlcə onu oxuyur, sonra boş vəziyyətə toxunub-toxunmamağa qərar verir.

- `new` / `with_cfg` / `cfg`: hovuzu yarat və strategiyanı oxu və ya təyin et.
- `alloc` / `alloc_for`: göstərilən dərəcə və ya ən az sığan ölçü üçün blok qirayə et, ikincisi sıfır və super-böyük ölçülər üçün `None` qaytarır.
- `trim_idle_rss`: monoton nanosaniyə ölçüsünü qəbul edir, tam ədəd eksponentli çəkili hərəkətli orta hesabı əsasında yüksək su səviyyəsini təxmin edir, boş səhifə blok bölgələrinin xəritələnməsini ləğv edir və ya daimi səhifələri yerində atır, eyni zamanda keşlənmiş dondurulmuş başlıqları sərbəst buraxaraq geri qaytarılan miqdarı qaytarır.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: tək səviyyəli və ya bütün aktiv bloklar, xəritələnmiş səhifə blokları və xəritələnmiş baytlar sayı.
- Kopyalama yalnız növbəti sayğacları artırır; son növbəti azad olunduqda, tam boş səhifə blok arены birbaşa əlaqəsi həll olunur, məşğul olanlar son blok qaytarıldıqda öz azad olurlar.
- `PoolInner` `ReclaimHook`-i həyata keçirir, `BufPool`-un `on_reclaim` metodu `trim_idle_rss`-ə yönləndirilir; `has_reclaim` meyarı `trim_idle_rss`-in sabit rejimdəki artıq faizi ilə uyğun gəlir, sabit rejimdə saxlanılan və əsas səhifələri artıq atılmış səhifə bloqu blokları qaytarıla bilən kimi sayılmır, boş dövrlər uzun müddət yuxuya gedə bilər.
- `reclaim_weak`: bağlı paylaşılan hovuz vəziyyətini əks edən `Weak<dyn ReclaimHook>` qaytarır. Hük söhifə bloku zonası ilə birgə yaşayır, qaytarış hökümləməsini qeydiyyat zamanı yalnız `Weak` üçün mövcud olan `Rc<BufPool>` saxlanmasına ehtiyac qalmır.

`PooledBuf` qirayə edilən yazıla bilən blokdur, ləğv, dondurma və ya token azad edilməsi blok aranya qaytarır.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: görünən uzunluq, blok ölçüsü, dərəcə və uzunluq tənzimi.
- `as_slice` / `as_mut_slice` / `set_len`: görünən baytlar və `unsafe` uzunluq tənzimi.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: bütün bloğun ilkinləşdirilməmiş görünüşü və ilk bayt ünvanıdır, `len` kəsməsinə tabe deyil; headroom/tailroom-u qoruyan çağırıcılar `len` sıfır olduqda da istənilən ofsetə birbaşa ünvanlama edə bilir, əsas ünvanı öz keşinə saxlamasına ehtiyac yoxdur. `as_uninit_mut` `unsafe` metodudur, çağırıcı görünən prefiksin ilkinləşdirilmiş qalmasını təmin etməlidir.
- `open_mut`: lazım olduqda görünən uzunluğu `offset + need`-ə qədər uzadır və yazıla bilən dilim qaytarır; artıq blok səviyyəsində tam təşəkküləşdirilmiş bloqların təkrar sıfırlanmasını atır; yalnız başlanğıclandırılmamış görünüş vasitəsilə tam blok semantikasının pozulması halında, lazım olduqda sonuncu yazılmamış sahəni sıfırla doldurur.
- `freeze`: görünən baytları `LocalBuf` halına dondurur, başlığı xüsusi sərbəst buraxma geri çağırışına malik blok başlığı ilə əvəz edir; başlıq havuzun keşindən götürülür, son görünüş destruktorda sərbəst buraxıldıqda geri qaytarılıb yenidən keşlənir, sabit vəziyyətdə dondurma və sərbəst buraxma zamanı ayırma aparılmır. Havuz tutacaqları tam sərbəst buraxılsa belə, blok düzgün səhifə blok bölgəsinə geri qaytarılır; boş dəyər birbaşa geri qaytarılır.
- `IoBuf`, `IoBufMut` və `SetLen` həyata keçirir; token `PooledRaw` tam blok saxlayır.

### Birləşdiricilər

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` və `WriteAtRentExt` bütün uyğun axınlar üçün avtomatik həyata keçirilir, native `impl Future` qaytarır, qutulanmadan.

- `read_exact`: `0..buf_cap()` müddətini doldurur; ilk mərhələdə bufer birbaşa axına verilir, `Slice` əlavə olunmur, doldurulanda qaytarılır, yalnız qismən oxuma və ya `Interrupted` halında davam döngəsinə keçilir; qabiliyyət sıfırsa birbaşa uğur, `u32::MAX`-ı aşdıqda təhvil verməzdən əvvəl rədd edilir; mənbə əvvəl bitirsə `UnexpectedEof`, axın buferi kiçildirsə `InvalidData` qeyd olunur.
- `write_all`: bütün təchiz edilmiş ön qısmı yazır; ilk mərhələ eyni şəkildə birbaşa buferi təhvil verir, bir dəfə yazılanda qaytarılır; qəbuledici heç bir bayt qəbul etmirsə `WriteZero` qeyd olunur.
- `write_vec_all`: `total_len` üzrə bütün vektoru yazır, qismən yazmadan sonra daxili imlec qəbul edilmiş baytları gizlədir, növbəti tur düzgün mövqedə davam edir; `(nəticə, qəbul edilmiş bayt sayı, orijinal vektor)` qaytarır, uğursuzluqda da yazılmış prefiksi verir, çağırıcı buna görə tam yenidən oynadıla biləcəyini müəyyən edir.
- `write_pair_all`: `IoPair` vasitəsilə iki bufer segmentini bir cəhddə təqdim edir; ötürmə qatı heç bir bayt qəbul etmədiyi və dağılma-toplama yazmasını `Unsupported` səbəbi ilə rədd etdiyi təqdirdə, avtomatik olaraq iki ardıcıl `write_all` çağırışına geri dönür və hər iki buferi dəyişməz şəkildə qaytarır.
- `read_exact_at`: `&self` ilə `off`-dan ardıcıl müəyyən oxuma, ofset irəliləyişlə qaldırılır; ofsetlərin cəmi `u64`-dan kənara çıxarsa `BufError::OffsetOverflow`.
- `write_all_at`: `&self` vasitəsilə təşkil olunmuş bütün prefiksi yazmaq, eyni əməliyyat əvvəlcəsinə kəsişməyən hissələrə paralel yazmağa imkan verir.

Bütün metodlar xəta olduqda bufer xəta ilə birlikdə qaytarılır.

### İdarə olunan kopyalama

`copy_managed` və `copy_managed_pooled` idarə olunan oxucunun hər dəfə qirayə etdiyi pəncərəni yazma tərəfinə yazır, pəncərə əvvəl stonda kopyalanır, sonra `consume` ilə təqaüd etdirilir, sonra yazma təqdim olunur, beləliklə yazma oxucunun halqabufərdən istifadə etmir.

- Hər ikisi eyni dövrü paylaşır: aniq saxlama özlüyü cari pəncərəyə çatmayan zaman yenidən alınır, əks halda təkrar istifadə olunur; pəncərə əvvəl aniq saxlamaya xam kopyalanır və `set_len` təyin edilir, sonra `consume` ilə emekliyə çıxarılır.
- `copy_managed`: ilk turda sabit 64 KB başlıqsız `LocalBufMut` aniq saxlama bölməyə alır.
- `copy_managed_pooled`: ilk dövr pəncərə ölçüsünə görə hovuzdan ən az sığan bloğu götürür, pəncərə böyüdükdə ən çox `K64`-ə qalxır, bütün dərəcələrdən kənara çıxarsa `InvalidInput` xətası; ston bloqu hovuzdan gəlir, uğursuzluq və ya ləğvdə birbaşa qaytarılır.
- İkisi də yazma tərəfinin qəbul etdiyi ümumi bayt sayını qaytarır, sayğac `u64`-dan kənara çıxarsa `InvalidData`.

İkisinin fərqi yalnız ston mənbəyindədir: ilki öz yaddaş blokunu yaradır, ikincisi hovuz bloklarını təkrar istifadə edir.

### Xüsusiyyətlər və kompilasiya qapıları

Default olaraq `std` aktivdir; söndürüldükdə `#![no_std]` + `alloc` ilə kompilasiya olunur, `aarch64-unknown-none`, `x86_64-unknown-none` kimi əməliyyat sistemi olmayan hədəflərdə işlədə bilir.

- `default = ["std"]`: məzmun davranışını dəyişməz saxlayır.
- `std`: yalnız `std::io::Error` çevrilməsini əlavə edir, eləcə də `hio_trait/std` və `thiserror/std` xüsusiyyətlərini şəffaf şəkildə ötürür.
- Unix-in `libc` asılılığı default xüsusiyyətləri söndürür, `--no-default-features`-ın `#![no_std]` quruluşu belə işləyə bilir.

`std` olmasa belə, `BufError` yenə `hio_trait::IoError`-a çevrilə bilir, yalnız `std::io::Error` çevrilməsi qapılanır. Çıplaq hədəflərdə səhifə bloku bölmələri qlobal bölməçinin `alloc_zeroed`-ından keçir, azad edilmə `dealloc`-dan, `discard_chunk` `false` qaytarır.

### Xəta

`BufError`-da üç variant var: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` və `OffsetOverflow { off, delta }`. `std` aktiv olanda `io::Error`-a çevrilmə birlikdə `InvalidInput`-a xəritələnir; istənilən xüsusiyyət kombinasiyasında `hio_trait::IoError`-a çevrilmə mümkün.

## Performans qiymətləndirmə detalları

${ ./bench/detail.md }
