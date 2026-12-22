# hio_buf

hio runtime'ning bufer asosiy qatlami — bir yadroli voqealar sikli uchun tuzilgan saqlash, siqilgan ko'rinishlar, atomik bo'lmagan mahalliy egalik, sahifa moslashuvli blok havuzi va boxing'siz o'qish/yozish birlashtiruvchisini taqdim etadi.

Bajarilish turidagi o'qish/yozish chaqiruvlari yadro buferni ushlab turgan davrda foydalanuvchi holati monolyk ko'rsatgich qoldira olmaydi; qaytdan keyin bufer shakli o'zgarib topshirilishi shart. `hio_buf` ushbu cheklovlarni turlarga joylashtiradi: manzillar hayot davri mobaynida barqaror, egalik butun o'tkaziladi va qayta quriladi; muvaffaqiyatsizlik yoki bekor qilishda ham taqsimot yiroq bo'lmaydi.

## Ishlash samaradorligi baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Topshirishda aliaslar qoldirilmasligi: token butun blok egasini saqlaydi, yadro ishlatganda osir referentlar bo'lmaydi.
- Manzil barqarorligi: inline yuk yadorga topshirilishidan avval umumiym blokka ko'tariladi, tokenni olib ketish ko'rsatkichni nojo'ya qilmaydi.
- Ixchansoq ko'rinish: siljishlar `u32` da saqlanadi, takroriy bo'lish qo'shimcha ajratishni talab qilmaydi.
- Atomarli bo'lmagan hisoblash: yadro ichida oddiy butun son bilan egalarni soni saqlanadi, atomary komandalardan voz kechiladi.
- Siqilgan o'zgaruvchan egalik: `LocalBufMut` belgilangan `Backing` orqali «xom taqsimot» va «umumiy sarlavhani» 32 bayt ichiga siqadi; old qayta olishda alohida boshlang'ich manzil maydoni ortiqcha bo'ldi.
- Yagona taqsimot muzlatish: `LocalBufMut::with_shared_cap` sarlavhani va yukni to'g'ridan-to'g'ri taqsimlaydi; undan keyin `freeze` faqat mavjud sarlavhani o'tkazadi, ikkinchi taqsimotdan chetlab o'tadi.
- Faol blok statistikasi: `BufPool::total_live_block_cnt` besh o'lcham sinfidagi ishlatilayotgan bloklar sonini umumlashtiradi.
- Пуллдаги нол-кўчириш: музлатиш faqat egalikni topshiradi, blok so‘nggi ko‘rinish bekor qilinganda qaytariladi, bosh qismi pullda keshlanib qayta ishlatiladi, barqaror holatda muzlatish paytida alohida ajratish amalga oshmaydi.
- Siqilgan pulldagi handle: `PooledBuf` va `ManagedBuf` doimiy ravishda 24 bayt bo‘lib, uzunlik, daraja va uyachaga oid belgilar bitta `u32` ichiga joylanadi.
- Bo'sh holatda qayta tiklash: faol yuqori daraja asosida mappingni bekor qilish yoki doimiy sahifalarni o'z joyida tashlab yuborish hal qilinadi.
- Sahifa o'lchami birlashtirilgan: `page_byte` jarayon asosiy sahifasini o'qiydi; `io_align` asosiy sahifa va `ALIGN_4K` ning kattasini oladi; `page_round_up` / `page_round_down` sahifa bloklari xaritalash va qayta olish diapazoni uchun xizmat qiladi; Apple Silicon'ning 16 KiB sahalari 4 KiB deb olinmaydi.
- Muvaffaqiyatsizlikda bufer yo'qotilmaydi: kombinator xatolikni va buferni birga qaytaradi.
- Default `no_std` + `alloc`: operatsion tizimsiz maqsadlar uchun ham kompilyatsiya qilinadi; `std` faqat standart kutubxona xato konversiyalarini qo'shadi.

## Fayllar joylashuvi

- `src/lib.rs`: modul eksporti, barcha ommaviy tiplar crate ildizidan import qilinadi.
- `src/error.rs`: `BufError` va uni `io::Error` ga konversiyalash.
- `src/sys.rs`: maxfiy tizim chaqiruvlari va sahifa o'lchami keshi; katta sahifa maslahatlari, sahifa bloklari xaritalash va chiqarish; resident sahifalarni tashlash.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` va `AlignedBuf`.
- `src/slice.rs`: `Slice` hamda o'qish/yozish tomonlari uchun bo'lish kengaytirish xususiyatlari `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`、`LocalBufMut` va tokenlar `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` va `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` va `ManagedBuf` — tarmoq backendlari uchun boshqariladigan qabul buferlarini qayta ishlatish; `new` yaratishda `buf_len` ni o'lcham sinfiga aylantirib keshlaydi; `acquire` ushbu darajadan blokni to'g'ridan-to'g'ri oladi; maksimal darajadan oshganda qo'llab-quvvatlanmasligini hisobot qiladi.
- `src/comb.rs`: to'rtta kombinator xususiyati hamda `copy_managed` va `copy_managed_pooled`.
- `examples/buf_basic.rs`: to'liq ishga tushiriladigan namoyish.

## Ishlatish va interfeys

```rust
//! `hio_buf` yadrosini ko'zdan kechirish: tuzilgan saqlash va siqilgan ko'rinishlar, atomik bo'lmagan mahalliy egalik,
//! sahifa moslashuvli blok havuzi va ijaradagi oqim birlashtiruvchisi,
//! hammasi fragmentatsiyalangan simulyatsion uzatishdagi oddiy yagona fayl ijrochisi bilan boshqariladi.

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

/// Joriy parvozda `fut` ni yakunlanishgacha boshqaradi.
///
/// Quyidagi har bir simulyatsion uzatish uyg'otishni kutmasdan tugaydi; yagona band sikli yetarli.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragment manbai: yagona `read` ko'piroq `frag` bayt topshiradi.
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
    // XAVFSIZLIK: Quyidagi nusxalash aynan `0..take` diapazonini dastlabki holatga keltiradi va `set_len` orqali ayni diapazon e‘lon qilinadi.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Yukdan `pos` dan boshlab `take` tasi o'qiladigan bayt mavjud;
    // maqsad buferi `buf_cap()` tasi yoziladigan bayt ushlaydi.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Yuqoridagi nusxalash aniq birinchi `take` baytini boshladi.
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

/// Fragment jo'shi: yagona `write` ko'piroq `frag` bayt qabul qiladi.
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
      // SAFETY: Bo'linishdan keyin har bir o'z buferi to'liq elementga mos keladi;
      // `take` hali-da ushbu o'qiladigan oraliqda qoladi.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ushbu chaqiruvdagi yagona qayta tiklanmagan token.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Boshqariladigan manba: `fill_buf` ko'piroq `frag` bayt derazasini ijaraga oladi.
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
  // Tuzilgan saqlash va siqilgan ko'rinish. `slice_mut` yoziladigan derazani ochadi;
  // `read_exact` uni to'ldiradi, `into_inner` egani qaytaradi; keyin `slice`
  // boshlangan prefiksni o'qiydi; ikkinchi taqsimot kerak emas.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Ikki o'z bufer yagona tarqoq-yig'ish vektoriga birlashtiriladi; yagona chaqiruv uchun ishlatiladi.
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

  // Mahalliy egalik. Muzlatilgan prefiks va muzlatilgan dumi yagona taqsimotni umun qilib oladi;
  // kesma nusxa yaratmaydi; blok yagona ega bo'lganda qayta olinadi.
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

  // Sahifa blok havuzi. Eng kichik mos darajadan blok olinadi; fragment o'qish bilan to'ldirilib nusxasiz muzlatiladi;
  // muzlatilgan ko'rinish yechilganda blok qaytariladi; bo'sh sahifa bloklar keyingi tozalashda xaritadan chiqariladi.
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

  // Ijaradagi birlashtiruvchi. `read_exact` fragment manbasini to'ldiradi; `write_all` fragment jo'shini bo'shatadi;
  // `copy_managed_pooled` boshqarilgan o'quvchining derazasi bir xil hovuz bloki orqali oqib o'tadi.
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

To‘liq ishlaydigan namoyishni [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs) da ko‘ring.

## Interfeys

### Tekislangan saqlash

`AlignedBuf` ning boshlang'ich manzili `ALIGN_4K` (4096 bayt) ga tekislanadi, struktura 24 bayt band qiladi va to'g'ridan-to'ri o'qish/yozish uchun ishlatiladi; u butun blok ajratishini ekskluziv ishlatadi, potoklar orqali harakatlanishi mumkin, lekin yozish mumkin bo'lgan baytlarni umumiym qilmaydi.

- `try_with_cap` / `with_cap`: `cap` bayt ajratiladi, ko'rinadigan uzunlik nol; tuzilma ifodalanmasa, birinchi `BufError::CapOverflow` qaytaradi, ikkinchisi to'g'ridan-to'ri panika qiladi.
- `with_zeroed`: `cap` bayt ajratiladi va nol bilan inicializatsiya qilinadi, ko'rinadigan uzunlik sig'imga teng.
- `from_slice`: ajratiladi va `src` nusxalanadi, ko'rinadigan uzunlik slays uzunligiga teng.
- `cap` / `len` / `is_empty`: sig'im, ko'rinadigan uzunlik va bo'shlikni tekshirish.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: birinchi bayt manzili va ko'rinadigan prefiks.
- `clear` / `truncate` / `set_len`: barcha baytlarni yashiradi, qisqartiradi yoki ko‘rinadigan uzunlikni o‘zgartiradi; `set_len` — `unsafe`, shuning uchun chaqiruvchi yangi uzunlik sig‘imdan oshmasligini kafolatlashi shart.

Bo'sh qiymat manzili `ALIGN_4K` bo'lgan osir ko'rsatkichdan foydalanadi, nol uzunlikli slays hali ham qonuniy; `Deref`, `AsRef` va `AsMut` barcha ko'rinadigan prefiksga ishora qiladi. `IoBuf` tokeni — manzil, sig'im va uzunlik, `IoBufMut` esa butun sig'imni yadorga topshiradi.

### Ixchansoq ko'rinish

`Slice<B>` asosiy bufer ustida `start..end` ni saqlaydi; ikki siljish `u32` ga siqiladi. `Slice<Vec<u8>>` 64 bitli maqsadlarda aniq 32 bayt, 32 bitli maqsadlarda 20 bayt; qayta kesishda taqsimot bo'lmaydi.

- `Slice::new` / `new_mut`: mos ravishda inicializatsiya qilingan prefiks va yozish mumkin bo'lgan sig'im bo'yicha diapazonni tekshiradi; chegaradan tashqari bo'lsa `BufError::SliceOutOfBound` qaytaradi, tugali siljish `u32` ga sig'masa `CapOverflow` qaytaradi.
- `into_inner` / `as_inner` / `as_inner_mut`: egalini qaytarib olish yoki qarzga olish, oxirgisi ikkitasini ko'rinishdan chiqaradi.
- `start` / `end` / `range`: ko'rinishning pastki qatlam buferidagi mutlaq siljishlari.
- `flatten`: ikki qatlamli ko'rinishlarni bitta qatlamga birlashtiradi; siljishlar eng tashqi buferga nisbatan.
- `IoBufExt::try_slice` / `slice`: har bir faqat o'qish buferi uchun ko'rinishni bo'lib olish, `slice` chegaradan tashqarida bo'lsa panika qiladi.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: har bir yozish mumkin bo'lgan bufer uchun yozish mumkin bo'lgan ko'rinishni bo'lib olish.

`Slice` — `IoBuf`, `IoBufMut` va `SetLen` ni amalga oshiradi: buzilganda pastki manzil ko'rinadigan boshlanish nuqtasigacha oldinga siljitiladi, token butun blok ajratishini saqlaydi, tiklanganda token bo'yicha xuddi shu ko'rinish qayta quriladi.

### Ikki qismli vektor

`IoPair<A, B>` — ikkita bufer juftligi, maydonlar ommaviy, bitta chaqiruvda ikkala qism ham topshiriladi.

- `new` / `into_inner`: ikkala egalini qoplash va qaytarib olish.
- `IoVecBuf`: `vec_len` doim 2, `total_len` — ikkita inicializatsiya qilingan uzunlik yig'indisi, `into_raw_vec` ko'piyi ikkita jadval elementini yozadi.
- `IoVecBufMut`: `total_cap` — ikkita sig'im yig'indisi, `into_raw_mut_vec` ko'piyi ikkita yozish mumkin bo'lgan jadval elementini yozadi, `set_vec_len` avval birinchi qismni to'ldiradi, keyin ikkinchi qismni ajratadi.

Birinchi bufer buzilganda tokenni avval gvardiya saqlaydi, ikkinchi buzishda panika bo'lsa gvardiya birinchiini tiklaydi, na oqish, na takroriy ozod qilish bo'lmaydi.

### Lokal egalar

`LocalBuf` va `LocalBufMut` faqat bitta yadroga tegishli, referent soni `Cell<u32>` da saqlanadi, tip na `Send` na `Sync` deb belgilangan.

`LocalBuf` ning uch xil saqlash usuli bor: `INLINE_CAP` (23 bayt)dan oshmaydigan yuk qiymat ichida joylashtiriladi; statik yuk `&'static [u8]` orqali qarzga olinadi; kattaroq yuk esa umumiy blokka joylashtiriladi. Umumiy bloklarning ikki xil sarlavhasi bor: oddiy blokda 16 baytli `RcShared` yuk bilan birga bitta xotira ajratishda joylashtiriladi, ajratilgan `DetachedShared` sarlavhasi esa alohida ajratiladi va hajmi aniq mos keladigan xom blokni ko‘rsatadi. `Clone` faqat `LocalBuf` uchun amalga oshirilgan: ichki yuk baytma-bayt nusxalanadi, statik yuk umumiy foydalaniladi, umumiy blokning havolalar hisoblagichi esa bir birlikka oshiriladi.

`LocalBuf` `Deref<Target = [u8]>` va `AsRef<[u8]>` ni amalga oshiradi, `LocalBufMut` esa qo‘shimcha ravishda `DerefMut` va `AsMut<[u8]>` ni amalga oshiradi.

- `INLINE_CAP`: ichki yuk hajmining yuqori chegarasi, konstanta qiymati 23.
- `new` / `from_static`: bo'sh qiymat ajratmaydi, statik yuk nusxalanmaydi.
- `copy_from_slice`: yuklamani inline qiymatga yoki oddiy umumiy blokka nusxalash.
- `from_vec`: `INLINE_CAP` o'lchamidan oshmaydigan yuklamalar inline nusxalanadi; kattaroq yuklamalar `Vec` ning stek ajratilisini bevosita o'ziga oladi, nusxalamasdan va qayta ajratmasdan; bo'sh vektor oddiy nusxalash bilan ishlash va o'zi ajratish.
- `len` / `is_empty` / `as_slice`: ko'rinadigan baytlar.
- `slice`: inline yuk yangi inline qiymatga nusxalanadi; statik va umumiym blok nol nusxa olish bilan umumiym, umumiym blok birga oshirib keyin ko'rsatkich oldinga siljitiladi.
- `split_to` / `split_off`: belgilangan pozitsiyada ko'rinadigan baytlarni ikkiga bo'lish, umumiym blok faqat referent oshirib ko'rsatkichni harakatlantiradi, inline yuk o'z joyida nusxalanadi.
- `try_into_mut`: faqat yuklama oddiy umumiy blok yoki ajratilgan tasi bloki bo'lib `ref_cnt == 1` bo'lganda muvaffaqiyatli; inline, statik, hali boshqa egalar bor, hamda pooling bloklar o'z holida qaytariladi. Ajratilgan tasi bloki tasasidan ham ajralib, dastlabki asosiy manzil va sig'im bilan tashasiz yozuvli buferga tiklanadi. Muvaffaqiyatda `len > 0` bo'lganda `ptr` dan blok oxirigacha yozish mumkin, `len == 0` bo'lganda oldingi qism to'g'ridan-to'g'ri qaytariladi.

`LocalBuf` ning `IoBuf::into_raw` bo'sh emas inline yukni avval umumiym blokka ko'taradi, tokenni olib ketish yadorga topshirilgan manzilni nojo'ya qilmaydi; bo'sh inline uzunligi nol bo'lgan osir manzil qaytaradi. Token `LocalRaw` asl qiymatni to'liq saqlaydi, `from_raw` to'g'ridan-to'ri qaytarib oladi.

`LocalBufMut` da inline yo'lboshi yo'q, `Clone`'ni ham amalga oshirmaydi: `with_cap` `cap > 0` bo'lganda aynan `cap` bayt tashasiz xam blok ajratadi, hech qanday tasha qo'shmasdan, shuning uchun 4 KiB so'rovi ajratuvchining 4 KiB o'lcham siniga aniq to'g'ri keladi; `cap == 0` va `new` bir xil bo'lib, ajratmaydi. Yolg'iz egar bo'lganda xulosi xam blokni to'g'ridan-to'g'ri qaytaradi.

- `new` / `with_cap` / `with_shared_cap`: bo‘sh qiymat yaratadi, hajmi aynan `cap` bayt bo‘lgan xom blok ajratadi yoki umumiy sarlavha va yukni yagona xotira ajratishda joylashtiradi, bu ularni keyingi `freeze` chaqiruvida to‘g‘ridan-to‘g‘ri topshirish imkonini beradi.
- `len` / `cap` / `is_empty` / `remaining_mut`: ko'rinadigan uzunlik, sig'im, bo'shlikni tekshirish va qolgan yozish mumkin bo'lgan qism.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ko'rinadigan baytlarni o'qish/yozish va uzunlikni sozlash, `set_len` — `unsafe`.
- `clear`: barcha baytlarni yashiradi va u yagona egar bo'lganda blok boshida bo'shlab qoldirilgan oldingi qismini sig'imga qaytadan hisoblaydi; ajratilgan tasi bloki tasasidan ajralib, tashasiz holatga tiklanadi.
- `reserve`: qolgan sig'im yetarli bo'lsa ajratilmaydi; yagona egar va butun blok yetarli bo'lsa oldingi qism blok boshiga o'tkazib, oldingi qism qaytariladi; aks holda yangi xam blok ajratiladi, sig'im `len + additional`, `GROW_MIN` (64) va eski sig'imning ikki baravarini eng kattasi olinadi, so'ng oldingi qism nusxalanadi.
- `put_slice` / `put_u8`: avval joyni ta'minlaydi, keyin qo'shadi.
- `split_to_frozen` / `freeze`: dastlabki `at` baytni yoki butun oraliqni o'qish uchun `LocalBuf` ga muzlatadi, o'zgaruvchan qiymat bilan xuddi shu blokni umumbiy ishlatadi va diapazonlari almashmasligi kerak; tashasiz blok birinchi marta umumbiy bo'lganda ajratilgan tasi qo'shiladi, `freeze` `INLINE_CAP` o'lchamidan oshmaydigan yuklamalarni inline nusxalashga o'tkazadi va xam blokni qaytaradi.

`LocalMutRaw` — yadorga topshiriladigan token; `LocalBufMut` ning `into_raw` uning ko'rinadigan prefiksini topshiradi, `into_raw_mut` butun sig'imni topshiradi.

### Sahifa o'lchami va moslashuv

`ALIGN_4K` (4096) to'g'ridan-to'g'ri I/O uchun minimal moslashuvdan iborat; yadro asosiy sahifasiga teng emas: Apple Silicon'ning asosiy sahifasi 16 KiB, ba'zi arm64 Linux tizimlarda 64 KiB. `PageArena` ning xarita uzunligi, `discard_range` ning qayta olish diapazoni va backend'ning `F_NOCACHE`/to'g'ridan-to'g'ri yozish siljishlari asosiy sahifaga ko'ra hisoblanishi shart.

- `page_byte`: joriy jarayonning asosiy sahifasi; Unix'da `sysconf(_SC_PAGESIZE)` orqali aniqlanadi; `feature = "std"` da `OnceLock` bilan faqat bir bor keshlanadi; `no_std + alloc` qurilishlar har qo'yilda so'rov qiladi, `OnceLock` ishlamasligi; Windows, Miri va yalangay maqsadlar `ALIGN_4K` ga orqaga qaytadi.
- `io_align`: `ALIGN_4K.max(page_byte())`; to'g'ridan-to'g'ri I/O va deskriptor darajasidagi keshsiz uzatishlar yagona ushbu donadorlikdan foydalanadi.
- `page_round_up` / `page_round_down`: uzunlikni butun asosiy sahifaga yuqoriga/pastga yaxlitlaydi; yuqoriga yaxlitlashda osib chiqish `usize::MAX` ga to'ylanadi; taqsimot talab qilinganda ham layout tekshiruvi rad etadi.
- `PageArena`: `try_new` sig'imini butun asosiy sahifaga yuqoriga yaxlitlaydi; `len` doim asosiy sahifaning butun ko'paytuvchisi; `discard_range` faqat ichkariga butun asosiy sahifaga qisqartiradi; sahifa orasidagi diapazon hali jonli bo'lgan qo'shi sahifa ma'lumotlariga zarar bermaydi。

### Sahifa bloklar hovuli

`SizeClass` — besh darajali blok o'lchamlari, `CLASS_CNT` — 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` mos ravishda 1, 2, 4, 16 va 64 KB.
- `block_per_arena`: birinchi uch darajada har bir sahifa bloklar hududiga 64 blok, `K16` — 32 blok, `K64` — 16 blok.
- `arena_byte_len`: blok o'lchami bloklar soniga ko'paytiriladi, doim 4KB ning butun soni barobar.
- `for_size`: ushbu o'lchamni sig'diradigan eng kichik daraja, nol yoki 64 KB dan oshganda `None` qaytaradi.

`PoolCfg` qayta tiklash strategiyasini tavsiflaydi, `new` standartda sahifa bloklar hududlarini saqlamaydi, faqat ikkita ketma-ket bo'sh takt o'tgandan so'ng qayta tiklaydi.

- `with_min_keep_arena` / `min_keep_arena`: har bir darajada bo'sh holatda kamida saqlanadigan sahifa bloklar hududlari soni.
- `with_idle_tick_min` / `idle_tick_min`: qancha ketma-ket bo'sh takt o'tgandan so'ng qayta tiklashga ruxsat beriladi.

`BufPool` yadro ichida besh darajali sahifa blok zonalarini ushlaydi, har bir sahifa blok zonasi to'g'ridan-to'g'ri yadrodan karta qilinadi, blok holati `u64` bit matritsaga siqiladi: dastlabki 64 sahifa blok zonalarining bo'sh bitlari sandiq ichiga siqilgan, qolganlari qo'shimcha bit matritsaga joylanadi. Ajratish va qaytarish inline issiq yo'l; qaytarishda faqat sahifa blok zonasi to'liq to'ldirilgandan bo'sh blok borligiga o'tganda bo'sh bit yoziladi, qolgan holatlarda bit matritsaga tegilmaydi. Sandiq holati `UnsafeCell` da saqlanadi, har bir operatsiya faqat xuddi shu chaqiruv ichida bir marta alohida qarz olinadi va darhol tugatadi, bu qarz to'qnashuviga olib kelmaydi hamda `RefCell` ning runtime tekshiruvini to'lamaydi; `handle_cnt` strukturining birinchi maydoniga joylashtirilgan, `Rc` hisoblagichi va birinchi sandiqning issiq maydonlari bilan birinchi kesh satrini umumbiy ishlatadi, qaytarish yo'li avval uni o'qiydi, so'ng bo'sh holatga tegish kerakligini hal qiladi.

- `new` / `with_cfg` / `cfg`: hovuli yaratish va strategiyani o'qish yoki sozlash.
- `alloc` / `alloc_for`: belgilangan daraja yoki eng kichik sig'adigan o'lchamdagi blokni qarzga beradi, ikkinchisi nol va juda katta o'lchamlar uchun `None` qaytaradi.
- `trim_idle_rss`: monoton nanosekund qiymatini qabul qiladi, butun sonli eksponensial vaznli harakatlanuvchi o‘rtacha yordamida yuqori suv sathini baholaydi, bo‘sh qolgan sahifa bloklari hududining tasvirlanishini bekor qiladi yoki doimiy sahifalarni joyida tashlab yuboradi, shu bilan birga keshlangan muzlatilgan bosh qismlarni ham ozod etadi va qaytarib olingan miqdorni qaytaradi.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bitta toifadagi yoki barcha faol bloklar, xotiraga akslantirilgan sahifa-blok arenalari va akslantirilgan baytlar soni.
- Klonlash faqat tutqichlar sonini oshiradi; oxirgi tutqich ozod qilinganda, to'liq bo'sh sahifa bloklar hududlari darhol mappingdan chiqariladi, band hududlar esa oxirgi blok qaytarilganda o'zi ozod qilinadi.
- `PoolInner` `ReclaimHook` ni amalga oshiradi, `BufPool` ning `on_reclaim` usuli `trim_idle_rss` ga yo‘naltiriladi; `has_reclaim` ning mezonlari `trim_idle_rss` ning barqaror holatdagi zaxirasiga mos keladi, barqaror holatda saqlangan va allaqachon tashlab yuborilgan doimiy sahifalarga ega sahifa bloklari qayta tiklanadigan deb hisoblanmaydi, bo‘sh aylanish esa uzoq vaqt uyquda bo‘lishi mumkin.
- `reclaim_weak`: umumiy havuz holatiga bog'langan `Weak<dyn ReclaimHook>` ni qaytaradi. Huk sahifa bloki hududi bilan birga yashaydi; drayver qayta olish hukini ro'yxatga olishda faqat `Weak` uchun mavjud bo'lgan `Rc<BufPool>` ni saqlab qolish shart emas.

`PooledBuf` — qarzda berilgan yozish mumkin bo'lgan blok, buzilish, to'xtatish yoki token ozod qilishda blok sahifa bloklar hududiga qaytariladi.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ko'rinadigan uzunlik, blok o'lchami, daraja va uzunlikni sozlash.
- `as_slice` / `as_mut_slice` / `set_len`: ko'rinadigan baytlar va `unsafe` uzunlikni sozlash.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: butun blokning dastlabki holatdagi ko‘rinishi va birinchi bayt manzili bo‘lib, `len` tomonidan qisqartirilishiga ta’sirlanmaydi; headroom/tailroom ni saqlab qoladigan chaqiruvchilar `len` nol bo‘lganda ham istalgan ofsetga bevosita manzil topa oladi, boshlang‘ich manzilni o‘zlari keshlab qo‘yishlari shart emas. `as_uninit_mut` — `unsafe` usul, chaqiruvchi ko‘rinadigan prefiksning dastlabki holatda bo‘lishini ta’minlashi shart.
- `open_mut`: Kerak bo'lganda ko'rinadigan uzunlikni `offset + need` gacha kengaytiradi va yoziladigan slice'ni qaytaradi; to'liq blokda tashlangan bloklarni takroran nolga to'ldirishdan o'tkazib yuboradi; faqat nolashilmagan ko'rinish orqali butun blok semantikasi buzilgan bo'lsa, kerak bo'lganda oxiridagi yozilmagan sohani nol bilan to'ldiradi.
- `freeze`: ko‘rinadigan baytlarni `LocalBuf` ga muzlatadi, bosh qismini esa maxsus bekor qilish callback’iga ega blok boshlig‘i bilan almashtiradi; bosh qismi pulldagi keshdan olinadi, so‘nggi ko‘rinish destruktorlanishida qaytarilib, yana keshlanadi, barqaror holatda muzlatish va bekor qilish paytida alohida ajratish amalga oshmaydi. Hatto pulldagi barcha handle’lar bekor qilinganda ham, blok tegishli sahifa bloklari hududiga qaytariladi, bo‘sh qiymat esa bevosita qaytariladi.
- `IoBuf`, `IoBufMut` va `SetLen` ni amalga oshiradi; token `PooledRaw` butun blokni saqlaydi.

### Kombinatorlar

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` va `WriteAtRentExt` barcha mos oqimlar uchun avtomatik amalga oshiriladi, native `impl Future` qaytaradi, quti bilan ushlamasdan.

- `read_exact`: `0..buf_cap()` to'ldiradi; birinchi davrda bufer to'g'ridan-to'g'ri oqimga topshiriladi, `Slice` qo'shilmaydi, to'lganda qaytaradi, faqat qisman o'qish yoki `Interrupted` bo'lganda davom etish sikliga kiradi; sig'im nol bo'lsa to'g'ridan-to'g'ri muvaffaqiyat, `u32::MAX` dan oshganda topshirishdan oldin rad etiladi; manba erta tugasa `UnexpectedEof`, oqim buferni kichraytirsang `InvalidData`.
- `write_all`: butun boshlangan oldingi qismini yozadi; birinchi davr ham xuddi shu tushuncha bo'lib, bufer to'g'ridan-to'g'ri topshiriladi, bir martalik to'liq yozilsa qaytariladi; qabul qiluvchi bitta ham bayt qabul qilmasang `WriteZero`.
- `write_vec_all`: `total_len` bo'yicha butun vektorni yozadi; qisman yozishdan keyin ichki kursor qabul qilingan baytlarni yashiradi, keyingi davra to'g'ri pozitsiyada davom etadi; qaytaradi `(natija, qabul qilingan baytlar soni, asl vektor)`; muvaffaqiyatsizlikda ham yozilgan prefiksni beradi — chaqiruvchi shu asosida to'liq takrorlash mumkinligini baholaydi.
- `write_pair_all`: `IoPair` orqali ikkita bufer bo‘linmasini bir martada yuboradi; agar uzatish qatlami bitta ham bayt qabul qilmasa va tarqoq-jamlangan yozuvni `Unsupported` bilan rad etsa, avtomatik ravishda ketma-ket ikkita `write_all` ga qaytadi va ikkala buferni o‘z holicha qaytaradi.
- `read_exact_at`: `&self` orqali `off` dan boshlab uzluksiz joylashgan o'qish, siljish progressga qarab oldinga siljiydi; siljishlar yig'indisi `u64` dan oshsa `BufError::OffsetOverflow` xatosi beriladi.
- `write_all_at`: `&self` orqali butun initsializatsiya qilingan prefiksni belgilangan pozitsiyadan yozadi va bir tutqichda o‘zaro kesishmaydigan segmentlarga konkurent yozishga ruxsat beradi.

Har bir metod xatolikda bufer xatolik bilan birga qaytariladi.

### Boshqariladigan nusxalash

`copy_managed` va `copy_managed_pooled` boshqariladigan o'quvchi har safar qarzda berilgan oynani yozuvchi tomonga yozadi, oyna avval vaqtinchalik saqlashga nusxalanadi, keyin `consume` bilan bekor qilinadi, undan keyin yozuv topshiriladi, shuning uchun yozuv o'quvchining halqabufini qarzga olmaydi.

- Ikkala ham yagona sikl uchun: vaqtinchalik sig'imi joriy derazaga yetarli bo'lmasa qayta olinadi, aks holda qayta ishlatiladi; deraza avval xom nusxalanib vaqtinchalik joyga ko'chiriladi va `set_len` qo'yiladi, keyin `consume` orqali nafaqatga chiqariladi.
- `copy_managed`: birinchi davrada mustaqam 64 KB sarlavhasiz `LocalBufMut` vaqtinchalik joyi taqsimlanadi.
- `copy_managed_pooled`: birinchi davrada oyna o'lchamiga ko'ra hovulidan eng kichik sig'adigan blok olinadi, oyna kattashsa ko'piyi `K64` gacha ko'tariladi, barcha darajalardan oshsa `InvalidInput` xatosi; vaqtinchalik blok hovulidan keladi, muvaffaqiyatsizlik yoki bekor qilishda to'g'ridan-to'ri qaytariladi.
- Ikkalasi ham yozuvchi tomon qabul qilgan baytlar umumiy sonini qaytaradi, hisob `u64` dan oshsa `InvalidData` xatosi beriladi.

Ikkalasining farqi faqat vaqtinchalik saqlash manbasi: birinchi o'z kopa blokin yaratadi, ikkinchi hovuli blokini qayta ishlatadi.

### Xususiyatlar va kompilyatsiya eslatmalari

`std` default yoqilgan; o'chirilgach `#![no_std]` + `alloc` bilan kompilyatsiya qilinadi; `aarch64-unknown-none`, `x86_64-unknown-none` kabi operatsion tizimsiz maqsadlar uchun ham ishlatish mumkin。

- `default = ["std"]`: mezon xulqatini o'zgarmas saqlab qoladi.
- `std`: faqat `std::io::Error` ga o‘zgartirishni qo‘shadi, shuningdek `hio_trait/std` va `thiserror/std` ni uzatib yuboradi.
- Unix'dagi `libc` bog'liqligi default xususiyatlari o'chirilgan; shuning uchun `--no-default-features` bilan `#![no_std]` qurilishlar ham mavjud.

`std` bo'lmasa, `BufError` hali-da `hio_trait::IoError` ga aylantiriladi; faqat `std::io::Error` konversiyasi eslatilgan. Yalangay maqsadlarda sahifa bloklari taqsimoti global taqsimotchi `alloc_zeroed` orqali, chiqarish `dealloc` orqali; `discard_chunk` `false` qaytaradi.

### Xatolar

`BufError` uch xil variantga ega: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` va `OffsetOverflow { off, delta }`. `std` yoqilganda `io::Error` ga konversiya yagona `InvalidInput` ga xaritalanadi; istalgan xususiyat kombinatsiyasida ham `hio_trait::IoError` ga aylantirish mumkin.

## Ish samaradorligi baholash tafsilotlari

${ ./bench/detail.md }
