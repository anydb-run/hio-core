# hio_buf

hio çalışma zamanının tampon temel katmanı; tek çekirdekli olay döngüsüne hizalı depolama, kompakt görüntüler, atomik olmayan yerel mülk sahipleri, sayfa hizalı sayfa bloğu havuzları ve kutulamasız okuma/yazma birleştiricileri sağlar.

Tamamlamalı okuma/yazma çağrılarında, çekirdek tamponu elinde tuttuğu sürece kullanıcı modunda münhasır bir pointer bırakılamaz; çağrı tamamlandıktan sonra tampon olduğu gibi iade edilir. `hio_buf` bu kısıtlamaları tipe yansıtır: adres yaşam döngüsü boyunca istikrarlıdır, mülkiyet bütünüyle devredilir ve yeniden inşa edilir; başarısızlık ya da iptal durumunda bile hiçbir dağıtım sızıntısı olmaz.

## Performans Değerlendirmesi

${ ./bench.md }

## Öne Çıkan Özellikler

- Devir teslimde takma ad bırakılmaz: belirteç tüm bloğun sahipliğini tutar, çekirdek kullanımı süresince asla asılı referans oluşmaz.
- Adres kararlılığı: satır içi yük, çekirdeğe devredilmeden önce paylaşılan bloğa yükseltilir; belirteç kaldırıldığında işaretçi geçersiz duruma düşmez.
- Sıkı görünüm: ofsetler `u32` ile saklanır, tekrarlı dilimleme ek dağıtım gerektirmez.
- Atomik olmayan sayaç: tek çekirdek içinde sahip sayısı sıradan tamsayılarla sürdürülür, atomik talimatlara gerek kalmaz.
- Kompakt mutasyonel mülk sahibi: `LocalBufMut`, işaretli `Backing` ile "çıplak dağıtım"ı ve "paylaşılan başlık"ı 32 bayta sığdırır; ön cephe geri kazanımı artık ayrı bir taban adres alanı gerektirmez.
- Tek seferlik dağıtım dondurma: `LocalBufMut::with_shared_cap` başlık ve yükü doğrudan dağıtır; ardından `freeze` yalnızca mevcut başlığı devreder, ikinci dağıtımı atlar.
- Aktif blok istatistikleri: `BufPool::total_live_block_cnt`, beş boyut sınıfındaki kullanımdaki blok sayısını toplar.
- Havuzlama Sıfır Kopya: Dondurma yalnızca sahipliği devreder; blok, son görünüm serbest bırakıldığında iade edilir; başlık havuz içinde önbelleğe alınıp yeniden kullanılır; kararlı durumda dondurma tahsis yapmaz.
- Kompakt Havuzlanmış Tutamaç: `PooledBuf` ve `ManagedBuf` sabit 24 bayttır; uzunluk ile kademe ve yuva işareti tek bir `u32` içinde sıkıştırılır.
- Boşta geri alma: aktif yüksek su seviyesine göre eşlenmenin kaldırılacağı mı yoksa kalıcı sayfanın yerinde atılacağı mı belirlenir.
- Sayfa boyutu birliği: `page_byte` sürecin temel sayfasını okur; `io_align`, temel sayfa ile `ALIGN_4K`'in büyüğünü alır; `page_round_up` / `page_round_down` sayfa bloğu eşlemesi ve geri kazanım genişliği için kullanılır. Apple Silicon'un 16 KiB sayfaları 4 KiB olarak ele alınmaz.
- Başarısızlıkta bölüntü kaybolmaz: birleştirici hatayı bölüntüyle birlikte geri verir.
- Varsayılan `no_std` + `alloc`: İşletim sistemi olmayan hedeflerde de derlenebilir; `std` yalnızca standart kitaplık hata dönüşümünü ekler.

## Dosya Düzeni

- `src/lib.rs`: modül dışa aktarımı; tüm genel tipler crate kökünden içe aktarılır.
- `src/error.rs`: `BufError` ve `io::Error`'a dönüştürme.
- `src/sys.rs`: Özel sistem çağrıları ve sayfa boyutu önbelleği; büyük sayfa ipuçları, sayfa bloğu eşleme ve serbest bırakma, ikamet sayfa bırakma.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ve `AlignedBuf`.
- `src/slice.rs`: `Slice` ve okuma-yazma taraflarındaki dilimleme uzantı trait'leri `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` ve token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ve `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` ve `ManagedBuf`, ağ backendlerinin yönetilen kabul tamponu yeniden kullanımını sağlar; `new`, inşada `buf_len`'i boyut sınıfına ayrıştırır ve önbelleğe alır; `acquire` bu kademe üzerinden doğrudan blok ödünç alır, en üst kademenin üzerine çıkıldığında desteklenmediğini bildirir.
- `src/comb.rs`: dört birleştirici trait ve `copy_managed` ile `copy_managed_pooled`.
- `examples/buf_basic.rs`: tam çalıştırılabilir demo.

## Kullanım ve Arayüz

```rust
//! `hio_buf`'un çekirdeğine bir bakış: hizalı depolama ve kompakt görüntüler, atomik olmayan yerel mülk sahipleri,
//! sayfa hizalı sayfa bloğu havuzları ve ödünç tabanlı akış birleştiricileri;
//! tamamı, parçalı simüle aktarım üzerindeki basit tek dosya yürütücü tarafından sürülür.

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

/// `fut`'u mevcut iş parçacığında tamamlanmaya kadar sürer.
///
/// Aşağıdaki her simüle aktarım, uyandırılmayı beklemeden biter; tek bir meşgul döngü yeterlidir.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Parça kaynağı: tek `read` en fazla `frag` bayt devreder.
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
    // SAFETY: Aşağıdaki kopyalama `0..take` aralığını tam olarak başlatır ve `set_len` aynı aralığı yayınlar.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Yükin içinden `pos` konumundan itibaren `take` okunabilir bayt vardır;
    // hedef tampon `buf_cap()` yazılabilir bayt taşır.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Yukarıdaki kopya tam olarak ilk `take` baytı başlatır.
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

/// Parça hedefi: tek `write` en fazla `frag` bayt kabul eder.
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
      // SAFETY: Bölünmeden sonra her özel tampon geçerli bir tablo öğesine karşılık gelir;
      // `take` hâlâ okunabilir aralık içinde kalır.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw`, bu çağrıda iade edilmemiş tek jeton'dur.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Yönetilen kaynak: `fill_buf` en fazla `frag` baytlık bir pencere ödünç verir.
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
  // Hizalı depolama ve kompakt görüntü. `slice_mut` yazılabilir pencereyi açar;
  // `read_exact` onu doldurur, `into_inner` mülk sahibini iade eder; ardından `slice`
  // başlatılmış önekiyi okur; ikinci bir dağıtım gerekmez.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // İki özel tampon tek bir dağıtılmış-toplanmış vektöre birleştirilir; tek çağrı için kullanılır.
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

  // Yerel mülk sahibi. Donmuş önek ve donmuş son, aynı dağıtımı paylaşır;
  // dilimleme kopya üretmez; blok tek mülk sahibi olduğunda geri alınır.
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

  // Sayfa bloğu havuzu. Uygun en küçük kademenin bir bloğu alınır, parçalarla okuyarak doldurulur ve kopyasız dondurulur;
  // donmuş görüntü yıkıldığında blok iade edilir; boş sayfa bloğu bölgesi bir sonraki budamada eşlemesi kaldırılır.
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

  // Ödünç tabanlı birleştirici. `read_exact` parça kaynağını doldurur, `write_all` parça hedefini boşaltır;
  // `copy_managed_pooled`, yönetilen okuyucunun penceresini aynı havuzlu blok üzerinden akıtır.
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

Tam çalıştırılabilir gösterim için [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) örneğine bakın.

## Arayüz

### Hizalı Depolama

`AlignedBuf`'un başlangıç adresi `ALIGN_4K` (4096 bayt) hizalıdır, yapı 24 bayt kaplar ve doğrudan okuma-yazma için kullanılır; tüm bloğun dağıtımını tek başına tutar, işler arasında taşınabilir, ancak yazılabilir baytları paylaşmaz.

- `try_with_cap` / `with_cap`: `cap` bayt dağıtır, görünür uzunluk sıfırdır; yerleşim ifade edilemediğinde ilki `BufError::CapOverflow` döndürür, ikincisi doğrudan panik yapar.
- `with_zeroed`: `cap` bayt dağıtır ve sıfırla başlatır, görünür uzunluk kapasiteye eşittir.
- `from_slice`: dağıtır ve `src`'i kopyalar, görünür uzunluk dilim uzunluğuna eşittir.
- `cap` / `len` / `is_empty`: kapasite, görünür uzunluk ve boşluk kontrolü.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ilk bayt adresi ve görünür ön ek.
- `clear` / `truncate` / `set_len`: Tüm baytları gizler, kısaltır, görünen uzunluğu ayarlar; `set_len` `unsafe`dir, çağıran taraf yeni uzunluğun kapasiteyi aşmamasını garanti etmelidir.

Boş değer, adresi `ALIGN_4K` olan asılı bir işaretçi kullanır; sıfır uzunluklu dilim hâlâ geçerlidir; `Deref`, `AsRef` ve `AsMut` hepsi görünür ön eği gösterir. `IoBuf` belirteci adres, kapasite ve uzunluktur; `IoBufMut` ayrıca tüm kapasiteyi çekirdeğe devreder.

### Sıkı Görünüm

`Slice<B>`, alttaki tamponun üzerinde `start..end` saklar; iki ofset `u32`'ye sıkıştırılır. `Slice<Vec<u8>>` 64 bit hedefte tam 32 bayt, 32 bit hedefte 20 bayttır; yeniden dilimleme dağıtım yapmaz.

- `Slice::new` / `new_mut`: sırasıyla başlatılmış ön ek ve yazılabilir kapasiteye göre aralığı denetler; sınıra aşım `BufError::SliceOutOfBound` döndürür, son ofset `u32`'ye sığmazsa `CapOverflow` döndürür.
- `into_inner` / `as_inner` / `as_inner_mut`: sahibini geri alır veya ödünç verir; son ikisi görünüm dışına çıkar.
- `start` / `end` / `range`: görünümün alt katman bölüntüsündeki mutlak ofsetleri.
- `flatten`: İki katmanlı görüntüyü tek katmana indirir; ofsetler en dış tampona göre belirlenir.
- `IoBufExt::try_slice` / `slice`: her salt-okunur bölüntü için görünüm keser; `slice` sınıra aşarsa panik yapar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: her yazılabilir bölüntü için yazılabilir görünüm keser.

`Slice`, `IoBuf`, `IoBufMut` ve `SetLen` uygular: çözüldüğünde alt adres görünür başlangıca kaydırılır, belirteç tüm bloğun dağıtımını tutar; geri yüklendiğinde belirtece göre aynı görünüm yeniden inşa edilir.

### İki Parçalı Vektör

`IoPair<A, B>`, iki bölüntünün sıralı ikilisidir, alanları açıktır ve tek çağrıda iki parça gönderilir.

- `new` / `into_inner`: iki sahibinin sarılması ve geri alınması.
- `IoVecBuf`: `vec_len` her zaman 2'dir, `total_len` iki başlatılmış uzunluğun toplamıdır, `into_raw_vec` en fazla iki kayıt yazar.
- `IoVecBufMut`: `total_cap` iki kapasitenin toplamıdır, `into_raw_mut_vec` en fazla iki yazılabilir kayıt yazar, `set_vec_len` önce birinci parçayı doldurur, sonra ikincini ayırır.

Birinci bölüntü çözüldüğünde belirteç önce koruyucu (guard) tarafından tutulur; ikincisi çözümlenirken panik olursa koruyucu birinciyi geri yükler — ne sızıntı ne de çifte serbest bırakma.

### Yerel Sahiplik

`LocalBuf` ve `LocalBufMut` yalnızca tek çekirdeğe aittir, referans sayısı `Cell<u32>` içinde tutulur, tipler ne `Send` ne de `Sync` olarak işaretlenmiştir.

`LocalBuf`'ın üç depolama yöntemi vardır: `INLINE_CAP` (23 bayt) sınırını aşmayan yükler değer içinde tutulur; statik yükler `&'static [u8]` ödünç alır; daha büyük yükler paylaşılan bloğa konur. Paylaşılan bloğun iki tür başlığı vardır: normal blok 16 baytlık `RcShared` ile yükü aynı tahsiste tutar, ayrık başlık `DetachedShared` ayrı olarak tahsis edilir ve tam boyutlu bir ham bloğa işaret eder. `Clone` yalnızca `LocalBuf` tarafından uygulanır: satır içi yük bayt bayt kopyalanır, statik yük paylaşılır, paylaşılan blok bir artırılır.

`LocalBuf`, `Deref<Target = [u8]>` ve `AsRef<[u8]>` uygular; `LocalBufMut` ayrıca `DerefMut` ve `AsMut<[u8]>` uygular.

- `INLINE_CAP`: Satır içi yük üst sınırı, sabit 23.
- `new` / `from_static`: boş değer dağıtım yapmaz, statik yük kopyalanmaz.
- `copy_from_slice`: Yükü satır içi değere veya normal ortak bloğa kopyalar.
- `from_vec`: `INLINE_CAP` eşiğini aşmayan yük satır içi kopyalanır; daha büyük yükler, `Vec`'in yığın atamasını doğrudan devralır, kopyalama veya yeniden atama yapılmaz; boş vektörler normal kopyalama gibi işlenir ve kendi kendine serbest bırakılır.
- `len` / `is_empty` / `as_slice`: görünür baytlar.
- `slice`: satır içi yük yeni bir satır içi değer olarak kopyalanır; statik ve paylaşılan bloklar sıfır kopya ile paylaşılır, paylaşılan blokta önce sayaç artırılır, sonra işaretçi ileri kaydırılır.
- `split_to` / `split_off`: belirtilen konumda görünür baytları ikiye böler; paylaşılan blokta yalnızca referans artırılır ve işaretçi taşınır, satır içi yük yerinde kopyalanır.
- `try_into_mut`: Yalnızca yük normal ortak blok veya ayrılmış başlıklı blok ve `ref_cnt == 1` olduğunda başarılı olur; satır içi, statik, hâlâ başka sahipleri bulunan veya havuzlanmış bloklar olduğu gibi döner. Ayrılmış başlıklı blok, başlığından da ayrılır; orijinal taban adresi ve kapasitesiyle başlıksız yazılabilir bir tampona geri döndürülür. Başarılı olduğunda `len > 0` durumunda `ptr`'dan blok sonuna kadar yazılabilir olur; `len == 0` durumunda önek doğrudan geri kazanılır.

`LocalBuf`'un `IoBuf::into_raw`'ı, boş olmayan satır içi yükü önce paylaşılan bloğa yükseltir; belirteç kaldırıldığında çekirdeğe devredilen adres geçersiz duruma düşmez. Boş satır içi, uzunluğu sıfır olan asılı bir adres döndürür. Belirteç `LocalRaw` orijinal değeri bütünüyle tutar, `from_raw` doğrudan geri alır.

`LocalBufMut`'in satır içi yolu yoktur ve `Clone` uygulamaz: `with_cap`, `cap > 0` iken tam olarak `cap` baytlık başlıksız bir ham blok atar, hiçbir başlık eklenmez; bu yüzden 4 KiB'lik istek doğrudan atayıcının 4 KiB boyut sınıfına isabet eder; `cap == 0` ise `new` ile aynı şekilde atama yapmaz. Yalnızca bu türü yok eden ayrıştırıcı ham bloğu doğrudan serbest bırakır.

- `new` / `with_cap` / `with_shared_cap`: Boş değer oluşturur, tam `cap` baytlık bir ham blok tahsis eder veya paylaşılan başlık ile yükü tek seferde tahsis ederek sonraki `freeze` işlemine doğrudan devredilmek üzere hazırlar.
- `len` / `cap` / `is_empty` / `remaining_mut`: görünür uzunluk, kapasite, boşluk kontrolü ve kalan yazılabilir alan.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: görünür baytların okuma-yazması ve uzunluk ayarı; `set_len` `unsafe`'tır.
- `clear`: Tüm baytları gizler; tek sahip olduğu durumda blok başındaki boşalan öneği kapasiteye geri sayar; ayrılmış başlıklı blok, başlığından da ayrılır ve başlıksız duruma geri döner.
- `reserve`: Kalan kapasite yeterliyse atama yapılmaz; tek sahip olup tüm blok yeterliyse önek blok başına geri taşınır ve önek geri kazanılır; yoksa yeni bir ham blok atanır, kapasite `len + additional`, `GROW_MIN` (64) ve eski kapasitenin iki katından en büyüğü olarak belirlenir, ardından önek kopyalanır.
- `put_slice` / `put_u8`: önce alan ayarlar, sonra ekler.
- `split_to_frozen` / `freeze`: İlk `at` bayt veya tüm aralık, okunur-yalnızca `LocalBuf` olarak dondurulur; değişken değeriyle aynı bloğu paylaşır ve aralıklar üst üste gelmez; başlıksız bloklar ilk paylaşımda ayrılmış başlık alır, `freeze` ise `INLINE_CAP` eşiğini aşmayan yükleri satır içi kopyalamaya çevirip ham bloğu serbest bırakır.

`LocalMutRaw`, çekirdeğe devredilen belirteçtir; `LocalBufMut`'un `into_raw`'ı görünür ön eği devreder, `into_raw_mut` ise tüm kapasiteyi devreder.

### Sayfa boyutu ve hizalama

`ALIGN_4K` (4096), yalnızca doğrudan I/O'nun minimum hizalamasıdır; çekirdek temel sayfasına eşit değildir: Apple Silicon'un temel sayfası 16 KiB, bazı arm64 Linux dağıtımlarında 64 KiB'dir. `PageArena`'nin eşleme uzunluğu, `discard_range` geri kazanım genişliği ve backend'in `F_NOCACHE`/doğrudan yazma ofsetleri mutlaka temel sayfaya göre hesaplanmalıdır.

- `page_byte`: Geçerli sürecin temel sayfası; Unix'te `sysconf(_SC_PAGESIZE)` ile çözümlenir. `feature = "std"` etkinse `OnceLock` ile yalnızca bir kez önbelleğe alınır; `no_std + alloc` derlemesinde her sorguda okunur, `OnceLock` kullanılmaz. Windows, Miri ve çıplak makinede `ALIGN_4K`'e düşer.
- `io_align`: `ALIGN_4K.max(page_byte())`; doğrudan I/O ile descriptör düzeyindeki önbelleksiz aktarım bu tanecikliliği kullanır.
- `page_round_up` / `page_round_down`: Uzunluğu tam temel sayfa birimlerine yukarı/aşağı yuvarlar; yukarı yuvarlamada taşma durumunda `usize::MAX`'a doyurur, dağıtım gerektiren hallerde hâlâ yerleşim denetimi reddeder.
- `PageArena`: `try_new` kapasiteyi tam temel sayfa birimlerine yukarı yuvarlar; `len` her zaman temel sayfanın tam katıdır. `discard_range` yalnızca tam temel sayfa sınırlarına doğru daraltır; sayfa arası aralık, hâlâ canlı alt sayfa verilerini etkilemez.

### Sayfa Bloğu Havuzu

`SizeClass` beş kademeli blok büyüklüğüdür, `CLASS_CNT` 5'tir.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` sırasıyla 1, 2, 4, 16 ve 64 KB'dir.
- `block_per_arena`: ilk üç kademede her sayfa bloğu arenasında 64 blok, `K16`'da 32 blok, `K64`'de 16 blok vardır.
- `arena_byte_len`: blok boyutu × blok sayısı, her zaman 4 KB'nin tam katıdır.
- `for_size`: bu boyutu alabilen en küçük kademe; sıfır veya 64 KB üzeri `None` döndürür.

`PoolCfg` geri alma stratejisini tanımlar; `new` varsayılan olarak sayfa bloğu arenasını tutmaz, ardışık iki boş zaman döngüsünden sonra geri alır.

- `with_min_keep_arena` / `min_keep_arena`: her kademe boşta en az tutulacak sayfa bloğu arenasının sayısı.
- `with_idle_tick_min` / `idle_tick_min`: kaç ardışık boş zaman döngüsü sonrası geri almanın izin verileceği eşik.

`BufPool`, tek bir çekirdek içinde beş kademeli sayfa blok bölgesi tutar; her sayfa blok bölgesi doğrudan çekirdekten eşlenir, blok durumları `u64` bit eşlemesine sıkıştırılır: ilk 64 sayfa blok bölgesinin boş bitleri kovada satır içi tutulur, fazlası tamamlayıcı bit eşlemesine taşınır. Atama ve iade satır içi sıcak yollardır; iade sırasında yalnızca bir sayfa blok bölgesi tam dolu durumundan boş blok içermeye geçerse boş bit yazılır, diğer durumlarda bit eşlemesine dokunulmaz. Kova durumu `UnsafeCell` içinde tutulur, her işlem yalnızca aynı çağrı içinde bir kez münhasır ödünç alır ve hemen sonlandırır; ödünç çakışması oluşmaz ve `RefCell`'in çalışma zamanı denetim maliyeti ödenmez; `handle_cnt` yapıda ilk alan olarak konumlandırılmış, `Rc` sayısı ve ilk kovanın sıcak alanlarıyla ilk önbellek satırını paylaşır; iade yolu önce onu okur, ardından boş durumuna dokunulup dokunulmayacağına karar verir.

- `new` / `with_cfg` / `cfg`: havuzu oluşturur ve stratejiyi okur ya da ayarlar.
- `alloc` / `alloc_for`: belirli kademenin veya boyutu alabilen en küçük kademenin bloğunu ödünç verir; ikincisi sıfır ve aşırı büyük boyutlar için `None` döndürür.
- `trim_idle_rss`: Monoton nanosaniye okumasını kabul eder, tam sayı üssel ağırlıklı hareketli ortalama ile yüksek su seviyesini tahmin eder; boşta sayfa bloğu bölgesi eşlemesini kaldırır veya sürekli sayfayı yerinde atar; aynı zamanda önbelleğe alınmış dondurulmuş başlığı serbest bırakır ve geri kazanılan adedi döndürür.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: Tek kademe veya tümü için canlı bloklar, eşlenmiş sayfa bloğu alanı ve eşlenmiş bayt sayısı.
- Klonlama yalnızca işaretçi sayacını artırır; son işaretc
- `PoolInner`, `ReclaimHook`'u uygular; `BufPool`'ün `on_reclaim` metodu `trim_idle_rss`'e yönlendirilir. `has_reclaim`'in kriteri, `trim_idle_rss`'in kararlı durum artığıyla tutarlıdır; kararlı durumda korunmuş ve kalıcı sayfaları atılmış sayfa bloğu bölgeleri geri kazanılabilir sayılmaz, boşta döngü uzun süre uyuyabilir.
- `reclaim_weak`: Paylaşılan havuz durumuna bağlı `Weak<dyn ReclaimHook>` döndürür. Kancalar sayfa bloğu alanıyla birlikte yaşar; sürücü geri kazanım kancasını tescil ederken yalnızca `Weak` için var olan bir `Rc<BufPool>` tutmak gerekmez.

`PooledBuf`, ödünç verilen yazılabilir bloktur; ayrıştırma, dondurma veya belirteç serbest bırakma bloğu sayfa bloğu arenasına geri döndürür.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: görünür uzunluk, blok boyutu, kademe ve uzunluk ayarı.
- `as_slice` / `as_mut_slice` / `set_len`: görünür baytlar ve `unsafe` uzunluk ayarı.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: Bloğun tamamına ait başlatılmamış görünüm ve ilk bayt adresi; `len` kısaltmasından etkilenmez. headroom/tailroom'u koruyan çağıranlar `len` sıfırken bile herhangi bir ofsite doğrudan adresleyebilir, kendi temel adresini ayrı önbelleğe alma gerekmez. `as_uninit_mut` `unsafe` bir yöntemdir; çağıran taraf görünür önekin başlatılmış kalmasını sağlamalıdır.
- `open_mut`: Görünür uzunluğu, talep üzerine `offset + need` değerine genişletir ve yazılabilir bir dilim döndürür; tam olarak başlatılmış bloklardaki tekrarlı sıfırlamayı atlar; yalnızca daha önce başlatılmamış bir görünüm yoluyla tüm blok semantiği bozulmuşsa, yazılmamış son bölgeyi talep üzerine sıfırlar.
- `freeze`: Görünen baytları `LocalBuf` olarak dondurur; başlık, özel serbest bırakma geri çağırması taşıyan bir blok başlığıyla değiştirilir. Başlık havuz önbelleğinden alınır; son görünüm imha edildiğinde iade edilip önbelleğe alınır. Kararlı durumda dondurma ve serbest bırakma tahsis yapmaz. Havuz tutamaçlarının tamamı serbest bırakılsa bile blok doğru sayfa bloğu bölgesine geri döner; boş değer doğrudan iade edilir.
- `IoBuf`, `IoBufMut` ve `SetLen` uygular; belirteç `PooledRaw` tüm bloğu tutar.

### Birleştirici

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ve `WriteAtRentExt` tüm uygun akışlar için otomatik uygulanır, kutulamasız yerel `impl Future` döndürür.

- `read_exact`: `0..buf_cap()` aralığını doldurur; ilk geçişte tamponu doğrudan akışa verir, `Slice` ile sarmalamaz, dolduğunda döner; yalnızca kısmi okuma veya `Interrupted` durumunda devam döngüsüne girilir; kapasite sıfır doğrudan başarılı olur, `u32::MAX`'i aşan istek teslimat öncesi reddedilir; kaynak erken biterse `UnexpectedEof`, akış tamponu küçültürse `InvalidData` raporlanır.
- `write_all`: Tamamı başlatılmış öneği yazar; ilk geçişte de tampon doğrudan teslim edilir, tek seferde yazılıp biterse döner; alıcı tek bayt kabul etmezse `WriteZero` raporlanır.
- `write_vec_all`: `total_len`'a göre vektörün tamamını yazar; kısmi yazımdan sonra iç imleç kabul edilen baytları gizler, sonraki tur doğru konumdan devam eder. `(sonuç, kabul edilen bayt sayısı, orijinal vektör)` döndürür; hata durumunda da yazılmış önekiyi sunar, çağrıcı tüm parçayı yeniden oynatıp oynatamayacağına buna göre karar verir.
- `write_pair_all`: `IoPair` ile iki arabellek bölümü tek seferde gönderilir; aktarım katmanı hiçbir bayt kabul etmemişse ve dağınık-birleşik yazmayı `Unsupported` ile reddediyorsa, otomatik olarak iki ardışık `write_all` işlemine geri düşülür ve iki arabellek olduğu gibi iade edilir.
- `read_exact_at`: `&self` ile `off` konumundan itibaren ardışık konumlandırılmış okuma yapar, ofset ilerledikçe ileri kayar; ofset toplami `u64`'ü aşarsa `BufError::OffsetOverflow` döndürür.
- `write_all_at`: `&self` ile konumlandırarak başlatılmış önekin tamamına yazar, aynı tanıtıcı üzerinde çakışmayan bölgelere eşzamanlı yazmaya izin verir.

Yöntemler hata verdiğinde bölüntü hata ile birlikte geri döner.

### Yönetilen Kopyalama

`copy_managed` ve `copy_managed_pooled`, yönetilen okuyucunun her seferinde ödünç verdiği pencereyi yazı ucuna aktarır; pencere önce geçiciye kopyalanır, sonra `consume` ile emekli edilir, ardından yazma devredilir; böylece yazma okuyucunun halka bölüntüsünü ödünç almaz.

- İkisi aynı döngüyü paylaşır: Geçici kapasite mevcut pencereye yetmediğinde yeniden edinilir, aksi halde yeniden kullanılır; pencere önce ham kopya olarak geçiciye aktarılır ve `set_len` ile boyutlandırılır, ardından `consume` ile emekliye ayrılır.
- `copy_managed`: İlk tur, sabit 64 KB'lık başlıksız bir `LocalBufMut` geçici alanı dağıtır.
- `copy_managed_pooled`: ilk turda pencere boyutuna göre havuzdan en küçük sığan bloğu alır, pencere büyüdükçe en fazla `K64`'e yükselir, tüm kademeleri aşarsa `InvalidInput` döndürür; geçici blok havuzdan gelir, başarısızlık veya iptal durumunda doğrudan iade edilir.
- İkisi de yazı ucunun kabul ettiği toplam baytı döndürür, sayaç `u64`'ü aşarsa `InvalidData` döndürür.

İkilik arasındaki tek fark geçici kaynağıdır: ilki kendi yığın bloğunu oluşturur, ikincisi havuz bloğunu yeniden kullanır.

### Özellikler ve derleme kapıları

Varsayılan olarak `std` etkindir; kapatıldığında `#![no_std]` + `alloc` ile derlenir ve `aarch64-unknown-none`, `x86_64-unknown-none` gibi işletim sistemi olmayan hedeflerde kullanılabilir.

- `default = ["std"]`: Konak davranışını değiştirmez.
- `std`: Yalnızca `std::io::Error` dönüşümü eklenir; ayrıca `hio_trait/std` ve `thiserror/std` şeffaf olarak iletilir.
- Unix `libc` bağımlılığının varsayılan özellikleri kapalıdır; bu sayede `--no-default-features` ile `#![no_std]` derlemesi kullanılabilir.

`std` yokken `BufError`, `hio_trait::IoError`'a hâlâ dönüştürülebilir; yalnızca `std::io::Error` dönüşümü kapılıdır. Çıplak makine hedefinde sayfa bloğu dağıtımı küresel dağıtıcının `alloc_zeroed`'ünü kullanır, serbest bırakma `dealloc` üzerinden yapılır; `discard_chunk` `false` döndürür.

### Hata

`BufError`'ın `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ve `OffsetOverflow { off, delta }` olmak üzere üç varyantı vardır. `std` etkinse `io::Error` dönüşümü birleşik olarak `InvalidInput`'a eşlenir; herhangi bir özellik kombinasyonunda `hio_trait::IoError`'a dönüştürülebilir.

## Performans Değerlendirmesi Detayları

${ ./bench/detail.md }
