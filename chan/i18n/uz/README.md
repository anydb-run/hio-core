# hio_chan

hio kanallari kutubxonasi: bir xil yoki-eksiz navbat yadrosi bir vaqtda bloklashuvchi va asinxron endpointlarni taqdim etadi.

Kanal yaratilganda statik tur belgilanadi, endpointlar nol nusxalash bilan yoʻnalishini oʻzgartiradi. Turgʻuzish va uygʻotish uchun kutish tuzilishlari Future yoki chaqiruvchi stek framerida qatʼiy oʻrnatiladi, oddiy yuborish/qabul qilishda toʻrt xotira ajratilmaydi.

## Ishlash samaradorligi baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Stekda qatʼiy oʻrnatilgan kutish tuzilishlari: `SingleWait` kanal yadrosiga kirli joylashtirilgan, `WaitNode` toʻgʻridan-toʻgʻri `RecvFut` va `SendFut` maydonlari sifatida ishlatiladi, asinxron turgʻuzish va bloklashuvchi turgʻuzish bir xil holat mashinasini ulashadi, kutish yoʻli qutiqa qilinmaydi.
- Statik turlar: `spsc`, `mpsc`, `mpmc` kompilyatsiya davrida navbat implementatsiyasi, ishlab chiqarish va isteʼmol qilish soni hamda kutish reyestrini belgilaydi; `Single` va `Multi` ushbandaning klonlanishi va cross-thread ulashilishini belgilaydi.
- Bloklashuvchi va asinxron endpointlar oʻzaro bogʻliq: toʻrt xil qurilish kombinatsiyasi bloklashuvchi yuborish/qabul qilish, asinxron yuborish/qabul qilish va aralash yuborish/qabul qilishni qamrab oladi; `into_async` va `into_blocking` yadro egalikini toʻgʻridan-toʻgʻri oʻtkazadi, maʼlumotlarni nusxalamaydi.
- Bir marta atomli oʻqish/yozish qoidalari asosidagi bir martalik kanal: `oneshot` yuvoruvchi va qabul qiluvchining chiqish belgilari orqali yadroga ega boʻlishni belgilaydi, tugallangan bosqichda qabul qiluvchida atomli amallar yoʻq; `OneshotPool` yadro qayta ishlatish orqali takroriy ajratilishdan saqlaydi.
- Yopish kengaytmasi: `NullQueue` xabarlarni olib bormaydi, faqat barcha yuvoruvchilar yopilganligi haqida kengaytmani yuboradi; `CloseHandle` klonlanishi mumkin, oxirgi ushbanda boʻshatilganda yoki aniq `close` qilinganda qabul qiluvchi uygʻotiladi.
- Sirk kutish guruhi: `WaitGroup` kutish bitlari, muhofiz soni va egalar hisobini yagona 64-bit atomli soʻz ichiga qatlaydi, `guard` va muhofiz yechilishi har biri bir marta atomli yangilanishni bajaradi; `InlineWaitGroup` toʻgʻridan-toʻgʻri ichki joylashtirilishi mumkin.
- Marshrutlanish primitivi: `Select` bit xaritasida eng ko'p 64 ta kanalning kelib tushish hodisalarini ro'yxatga oladi, chegaradan oshganda kerak bo'lgan toshish so'zlari ulanadi, bloklash va asinxron kutishni qo'llab-quvvatlaydi; faol slotlar bir xil turga ega bo'lsa, to'liq aylanma skanerlash monomorfik funktsiya ichida bajariladi. `TypedSelect` imzoda qabul qiluvchi tipini mahkamalaydi, ish vaqtida `Select`ning xuddi shu aylanma marshrutlanishidan foydalanadi, faqat tip parametrlari yordamida kompilyatsiya davrida boshqa turdagi qabul qiluvchilarni rad etadi; `Multiplex` har bir kanal og'irligi asosida izomorfik kanallarni bo'shatadi.
- Bir thread kanali: `*_local_async` `!Send` endpointlarni qaytaradi, kompilyator ikkala tugun bir thread da qolishini taʼminlaydi, yadro shuning uchun barcha cross-core uygʻotish toʻsiqlarini oʻchiradi.
- Platforma va sig'imga qarab uyg'otish protokolini tanlash: o'zaro treddli uchoqlar yaratilganda protokol `barrier::light_barrier_free()` va sig'im asosida belgilanadi. Linuxda tezlashtirilgan `membarrier` ro'yxatga olingan; Windowsda katta sig'imli va cheksiz uchoqlar «issiq yo'lda nol apparat to'sig'i + to'xtab turuvchi yon yo'lakda bir martalik jarayon darajasidagi yangilash» asosidagi nosimmetrik protokoldan foydalanadi. Kichik sig'imlarda (`cap <= ASYNC_SC_MAX_BOUND`, 256) va qolgan platformalarda simmetrik SC saqlanadi; `shared::async_sc_bounded` ga qarang.
- Ixtiyoriy runtime integratsiyasi: `rt` yoqilganda, bir xil yadroda uygʻotish 0 atomli LIFO navbatiga kiritiladi, timeout 4KB taymer aylanishini qayta ishlatadi, 1Hz xoki orqali segmentlangan navbatning boʻsha bloklarini qayta oladi.

## Xususiyatlar eshigi

- Standart yig'ish (xususiyatlar yo'q): kanallar, blokirovkalovchi va asinxron uchoqlar, yo'l tanlash, kutish guruhlari, bir martalik kanallar va yopish translyatsiyasi
- `rt` (standart emas): [hio_exec](https://docs.rs/hio_exec) joriy etiladi; asinxron uchoqlarga `send_timeout` va `recv_timeout` qo'shiladi, shuningdek `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` va UI uyg'otish darvozasi
- `spin-stats` (standart emas): treddga xos tanlovchi hisoblagichlar (`spin_stat::Stats`, `take` va `record_*`), shuningdek `hio_queue/spin-stats` ma'lumotlari uzatiladi; yo'l tanlovchi har bir tredd uchun yuvalak aniqlashlar sonini qayd etadi; standart holatda hisoblash xarajati nolga teng

`rt` moduli oʻzi `pub(crate)` boʻlib, tashqariga ochilmaydi; yoqilganda faqat crate ildizidan `TrimSpare` eksport qilinadi, UI oʻrgin eshigi `ui_wake` moduli va `ChanUiGate` orqali eksport qilinadi.

Asinxron endpointlar `rt` ga bogʻliq emas: `send`, `recv` nol qutiqa future larni hosil qiladi, `send_with_timer` va `recv_with_timer` istalgan taymer future ni qabul qiladi.

## Fayllar joylashuvi

- `src/lib.rs`: modul deklaratsiyalari, endpoint va xato turlarini qayta eksport qilish, hamda `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` birlashtirilgan traitlar.
- `src/error.rs`: kanal amallari va timeout xato turlari.
- `src/block_tx.rs`: bloklashuvchi yuvoruvchi `Tx`, `MTx` va `WeakTx`.
- `src/block_rx.rs`: bloklashuvchi qabul qiluvchi `Rx`, `MRx`, `WeakRx` va iterator koʻrinishlari.
- `src/async_tx.rs`: asinxron yuvoruvchi `AsyncTx`, `MAsyncTx` va nol qutiqa yuborish future `SendFut`.
- `src/async_rx.rs`: asinxron qabul qiluvchi `AsyncRx`, `MAsyncRx` va nol qutiqa qabul qilish future `RecvFut`.
- `src/local.rs`: bir thread endpointlar `LocalTx`, `LocalRx` va `!Send` future lar `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: bitta ishlab chiqaruvchi, bitta isteʼmolchi quruvchisi, hamda `Ring`, `One`, `Seg` tur aliaslari.
- `src/mpsc.rs`: ko'p ishlab chiqaruvchili, bir iste'molchili konstrüktor, shuningdek `Ring`, `One`, `Seg`, `SegFifo` va `Null` tur aliaslari.
- `src/mpmc.rs`: ko'p ishlab chiqaruvchili, ko'p iste'molchili konstrüktor, shuningdek `Ring`, `One`, `Seg`, `SegFifo` va `Null` tur aliaslari.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statik turlar taʼrifi.
- `src/shared.rs`: `ChanShared` yadro, 128 baytli kesh qatorida navbatni va sovuq referens hisoblashini ajratib turadi.
- `src/wait/`: kutish reyestri `WaitReg`, bloklanuvchi tugi `BlockNode`, kelajakka oʻrnatiladigan asinxron tugi `WaitNode` va inline `SingleWait`.
- `src/wait_multi.rs`: koʻp kutuvchi reyestri `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` va `SelectRx`, asinxron kirish nuqtalari va slot realizatsiyasi bilan.
- `src/typed.rs`: `Select`ning bir xil turga asoslangan qobiq `TypedSelect` va `TypedToken`, tip parametrlari yordamida kompilyatsiya davrida qabul qiluvchi tipini mahkamalash.
- `src/sel_state.rs`: `Select` va `Multiplex` ulashadigan yoki-eksiz kelish bitmasi va kutish holati.
- `src/mux.rs`: ogʻirlik asosida parrtada boʻshatish `Multiplex`, `Mux` va `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: bir martalik kanal `OneshotTx`, `OneshotRx` va yadro hovuzi `OneshotPool`.
- `src/null.rs`: nol buferli yopish kengaytmasi navbati `NullQueue` va `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` va `WaitGuard`.
- `src/stream.rs`: taymer poygasi yordamchi vositalari va qayta ishlatiladigan `AsyncStream`, `AsyncSink` polling holati.
- `src/rt.rs`: `rt` xususiyati ostidagi maxfiy modul, `TrimSpare` va boʻsh blokni qayta qoʻllash xudjonlari taqdim etadi, faqat crate ildizidan `TrimSpare` eksport qilinadi.
- `src/ui_wake.rs`: `rt` xususiyati ostida bir tomonlama UI uyg'otish eshigi `ChanUiGate`, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) paketidagi `SleepGate`'dan foydalanadi.
- `src/spin_stat.rs`: `spin-stats` xususiyati ostidagi treddga xos tanlovchi hisoblash moduli (`Stats`, `take` va `record_*`).
- `examples/basic.rs`: bloklashuvchi routa tanlash va bloklashuvchidan asinxronga oʻtishning toʻliq namoyishi.
- `examples/typed_select.rs`: bir xil turdagi kanallar uchun `TypedSelect` bloklashuvchi routa tanlash namoyishi.
- `examples/mem_audit.rs`: boʻsh kanalning doimiy xotirini hisoblaydi, qurilish, bitta yuborish va boʻshalgandan soʻng uch bosqichda ajratish hodisalarini hisobot qiladi.

## Ishlatish va interfeys

Quyidagi toʻliq misol `examples/basic.rs` ga mos:

```rust
//! Bloklashuvchi va asinxron aralashtirilgan hio_chan, Select routa tanlash va rt timeout ni namoyish etadi.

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
  // 1. Bloklashuvchi MPSC va OS thread lararasi koʻp kanalli Select.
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

  // 2. Bloklashuvchi ishlab chiqaruvchi -> asinxron hio_exec qabul qiluvchi, 4KB taymer aylanishi timeout bilan.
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

Namoyish ikki qator chiqaradi: `blocking select received: ["alpha", "beta"]` (tartib ikki ishlab chiqaruvchi thread ning ketma-ketligiga bogʻliq) va `hybrid async value: 42`. Ikkinchi qism uchun `rt` xususiyatini yoqish kerak.

### Quruvchilar

`hio_chan::spsc`, `mpsc`, `mpmc` har biri quyidagi funksiyalarni eksport qiladi:

- `bounded_block(cap)`: cheklangan halqa, bloklashuvchi yuvoruvchi va bloklashuvchi qabul qiluvchi.
- `bounded_async(cap)`: cheklangan halqa, asinxron yuvoruvchi va asinxron qabul qiluvchi.
- `bounded_block_async(cap)`: cheklangan halqa, bloklashuvchi yuvoruvchi va asinxron qabul qiluvchi.
- `bounded_async_block(cap)`: cheklangan halqa, asinxron yuvoruvchi va bloklashuvchi qabul qiluvchi.
- `one_block()`, `one_async()`: sigʻimi 1 boʻlgan almashtirish navbati.
- `unbounded_block()`, `unbounded_async()`: cheksiz segmentli navbat.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: cheksiz segmentli navbatning global FIFo varianti (`SegFifo`), ticket raqamlari orqali barcha ishlab chiqaruvchilar orasida hamda ushbanda cross-thread siljitsishdan keyin ham qabul tartibini taʼminlaydi, narxi – koʻp ishlab chiqaruvchilar bir ticket qatorini ulashishi. `mpmc` va `mpsc` ikkalasida ham mavjud.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` va `mpsc` uchun bir thread kanali, `LocalTx` va `LocalRx` qaytaradi.
- `mpsc` va `mpmc` da qoʻshimcha ravishda `null_block()`, `null_async()`: yopish kengaytmasi kanali, `CloseHandle` va qabul qiluvchi qaytaradi.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` va `new::<F, S, R>()`: moslashtirilgan `Flavor` dan endpoint yaratish; `build_sc` ikkala tomondagi oʻrgin protokolini majbur qiladi.

Konstruktorlar endpoint juftliklariga alias qaytaradi: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` va `AsyncBlockPair<F>`; `spsc` va `mpsc` da shu thread uchun `LocalPair<F>` ham mavjud.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` va `mpsc::unbounded_local_async()` ning `Seg` i ishlab chiqaruvchi thread lar boʻyicha kanalga boʻlingan cheksiz navbat: bir ishlab chiqaruvchi thread ichidagi yuborish qatʼiy FIFO tartibda, turli ishlab chiqaruvchilar orasida tartib kafolatlanmaydi. Kanal thread asosida yuborish ushbandasi asosida emas, shuning uchun `MTx` yoki `MAsyncTx` ushbandasini boshqa thread ga koʻchirganda, ushbandaning oʻzi bundan oldin yuborgan xabarlari yangi thread yuborgan xabarlardan keyin kelishi mumkin. Cross-thread siljitsishdan keyin ham bitta ushbanda tartibini saqlash kerak boʻlsa, ushbandani bitta thread da yuborish uchun qatʼiylashtiring yoki yuborishni oʻzingiz sinxronlang.

Global tartib kerak boʻlsa `mpsc::unbounded_block_fifo()` yoki `mpsc::unbounded_async_fifo()` (`SegFifo`) dan foydalaning: u bitta ticket zanjirini saqlaydi, qabul qiluvchi barcha ishlab chiqaruvchilarning xabarlarini yuborish tartibida koʻradi, ushbanda cross-thread siljitsishda ham tartib buzilmaydi; narxi – har bir ishlab chiqaruvchi har bir xabar yuborishda bir xil ticket kesh qatori uchun kurashadi, throughput ishlab chiqaruvchilar soni oshganda kamayadi. Throughput muhim va faqat bitta thread ichida tartibga tayanilganda default `Seg` dan foydalaning.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` ning `Seg` i ham ishlab chiqaruvchi thread lar boʻyicha kanalga boʻladi: 16 ta mustaqil `MpmcSeg` kanallari har biri bir nechta ishlab chiqaruvchi va isteʼmolchilarni qayta ishlaydi, isteʼmolchilar kanallar orasida aylanib skanlaydi. Bir ishlab chiqaruvchi thread ichida FIFO, turli ishlab chiqaruvchilar orasida tartib yoʻq; ushbanda cross-thread siljitsish taʼsiri `mpsc` dagi kabi. Bitta ushbanda cross-thread tartibi yoki global ticket tartibi kerak boʻlsa `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) ga oʻting, u yagona `tail`/`head` zanjiriga qaytadi, narxi – barcha thread lar bir xil ticket qatori uchun kurashadi.

Ikki default `Seg` ning 16 ta kanali zarur boʻlganda oʻrnatiladi, har biri faqat 1/2 ta zaxira blokni keshlaydi, boʻsh kanal doimiy xotira taxminan 1.2 KB (MPSC) va 0.9 KB (MPMC), bitta kanalli `SegFifo` taxminan 2.0 KB va 1.4 KB (`u64` yuklama). Ishlatilmagan kanallar xabar bloklarini ajratmaydi, har bir ishlab chiqaruvchi kanali birinchi yuborishda oʻrnatmani oʻrnatadi va birinchi blokni ajratadi (`u64` da oʻrnatma 512 bayt, blok 2072/1024 bayt); isteʼmolchi `used` bitma boʻyicha skanlaydi, bitta ishlab chiqaruvchi yuqori raqamli kanalda boʻlsa ham faqat bitta kanalni tekshiradi. Kanallar koʻp, yuborish thread lar kam boʻlsa `Ring` yoki `SegFifo` ni afzal turing.

### Bloklashuvchi endpointlar

`Tx`, `MTx` uchun `try_send`, `send`, `send_timeout`, `send_batch` va `send_batch_vec` mavjud; `Rx`, `MRx` uchun `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` mavjud.

Ikkala tugun ham `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` holat soʻrovlariga ega, `into_async` orqali asinxron endpointga aylanadi. `MTx`, `MRx` ning `downgrade` si `WeakTx`, `WeakRx` ni beradi, zaif ushbanda kanal umrini uzaytirmaydi.

### Asinxron endpointlar

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` uchun `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, shuningdek `send_with_timer` va `recv_with_timer` mavjud. `rt` yoqilganda qoʻshimcha `send_timeout`, `recv_timeout`, `bind_ui_wake` va `register_reclaim` mavjud. `MAsyncTx` va `MAsyncRx` ning `downgrade` orqali `WeakAsyncTx`, `WeakAsyncRx` olinadi, kuchsiz iboratlar kanal umrini uzaytirmaydi.

`AsyncTx`, `AsyncRx` yagona kutish slotlari ro'yxatidan foydalanadi; `send`, `recv` va ularning vaqti o'lchangan variantlari `&mut self` ni eksklyuziv qarz oladi, shu sababli bir xil uch nuqta faqat bitta turg'un future'ga ega bo'lishi mumkin; `MAsyncTx`, `MAsyncRx` esa ko'p kutiluvchili ro'yxatdan foydalanadi, hali ham `&self` dan foydalanadi, bir vaqtning o'zida kutish mumkin.

`AsyncStream`, `AsyncSink` tuzilish paytida mos ravishda `AsyncRx`, `AsyncTx` ni eksklyuziv qarz oladi (`new(&mut rx)`, `new(&mut tx)`), protsessorlararo future holatini saqlab qoladi, select sikli uchun qayta-qayta yuborish va qabul qilish poll'lashni ta'minlaydi.

### Bir thread kanallari

Ikkala tugun bir thread da ishlatilganda, uygʻotish protokolining toʻsiqlari faqat xarajat. `spsc::bounded_local_async`, `mpsc::bounded_local_async` kabi quruvchilar `LocalTx`, `LocalRx` ni qaytaradi, ularning `PhantomData<Rc<()>>` si endpointlar va `send`, `recv` hosil qilgan future larni `!Send` qiladi, kompilyator cross-thread koʻchirishni rad etadi, yadro shunga qarama-qarshi `sc_fence`, `light_barrier` va turgʻuzish chekkasidagi toʻsiqlarni oʻtaydi.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Bir thread ichida toʻgʻridan-toʻgʻri bloklashuvchan boʻlmagan yuborish/qabul qilish, navbat bilan bajarilganda hech qachon turgʻuzilmaydi.
tx.try_send(1).expect("boʻsh joy bor");
assert_eq!(rx.try_recv().expect("navbatga qoʻyildi"), 1);

// Halqa toʻlganda send future uygʻotishni roʻyxatga oladi, bir thread dagi qarama-qarshi tomondan navbattan chiqishni kutadi.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` `try_send`, `send`, `try_send_batch` va holat soʻrovlarini taqdim etadi, `LocalRx` `try_recv`, `recv`, `try_recv_batch` va holat soʻrovlarini taqdim etadi. `mpsc` ning `LocalTx` i bir thread ichida `clone` qilinadi, `spsc` niki klonlanmaydi.

Bir thread endpointlar bloklashuvchi yuborish/qabul qilish, `into_blocking`, zaif ushbanda, `Select` roʻyxati va `register_reclaim` ni taqdim etmaydi: bu interfeyslar yadroni boshqa thread ga oʻtkazadi yoki cross-thread chegarasini kiritadi, toʻsiq boʻlmagan shart bilan zid.

### Uygtish protokoli

Yo'llararo uch nuqtalar uchun Dekker chegarasini yopishni ta'minlaydigan ikkita yo'l mavjud; tuzilish paytida platforma va sig'imga qarab bittasi tanlanadi (`shared::async_sc` / `shared::async_sc_bounded`; blokirovkalovchi va asinxron uch nuqtalar bir xil qoidaga bo'ysunadi, faqat aralash tuzilishda blokirovkalovchi uch nuqta asimmetrik yo'lni mahkamlaydi):

- Simetrik boʻlmagan: issiq yoʻlda ishlab chiqaruvchi faqat `light_barrier` ni bajaradi, Linuxda `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (yoki Windows) roʻyxatdan oʻtkazilgan boʻlsa u `compiler_fence` ga aylanadi, yaʼni har xabarga nol qurilma toʻsiqlari; turgʻuzish tomonida bitta jarayon darajasidagi `heavy_barrier` toʻlanadi (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetrik SC: ikkala tugun ham nashr va tekshiruv orasida bir marta `fence(SeqCst)` bajariadi, har xabar taxminan 7.5 ns, lekin turgʻuzishda jarayon darajasidagi yangilanish talab qilinmaydi.

Asimetrik rejim har xabar uchun ikkita barierni tejaydi, narxi esa faqat haqiqiy toʻxtashda paydo boʻladi. Toʻxtash darakasi past boʻlganda u tezroq ishlaydi (oqim senariylarida −25% −44%), lekin toʻxtash zich boʻlganda aksincha 1.5–1.6 barobar sekinroq boʻladi (sigʻimi 1 boʻlgan ping-pong shakl). Shuning uchun chegaralangan nuqta uchun standart qiymat: `cap <= ASYNC_SC_MAX_BOUND` (256) boʻlsa SC orqali, `cap > 256` va chegarasiz nuqtalar uchun platforma standarti boʻyicha asimetrik protokol ishlatiladi; `Multiplex` har oqim oʻz sigʻimi asosida tomoyi tanlaydi. `chan/rt_*_park` senariylari `_asym` taqqoslash qatorlariga, `chan/rt_*_b100` senariylari esa `_sc` taqqoslash qatorlariga ega, `./tool/benchGuard.js` ularning mediana nisbatidan foydalanib shu qoidaning ikkala chetini nazorat ostida saqlaydi.

### Routa tanlash

`Select::new(mode)` tanlagichni yaratadi; `add` `Result<usize, SelectError>` qaytaradi, muvaffaqiyatli bo'lsa slot raqamini ham o'z ichiga oladi; `remove` ro'yxatdan o'chirishni bajaradi, `active_cnt` ro'yxatdagi kanallarni hisoblaydi. Bir xil qabul qiluvchi uch nuqta tanlagichda ko'pi bilan bitta slot egallaydi; bitta kutiluvchili (SPSC/MPSC) qabul qiluvchi uch nuqta bir vaqtning o'zida faqat bitta tanlagichga bog'lanishi mumkin; cheklov buzilsa, `SelectError::AlreadySelected` qaytariladi, avvalgi bog'lanish o'zgarmay qoladi. Ko'p kutiluvchili (MPMC) qabul qiluvchi uch nuqtani bir nechta tanlagich birgalikda ishlatishi mumkin. Tanlagich ko'pi bilan `sel_state::SLOT_CAP` ta slotni ro'yxatga oladi; bundan oshsa, `add` `SelectError::Full` qaytaradi; rad etilgan `add` tayyorlik bitlarini o'zgartirmaydi, ro'yxatga olish xarajati ro'yxatdagi kanallar soniga bog'liq emas.

Bloklashuvchi kutish `try_select`, `select`, `select_timeout` dan foydalanadi; asinxron kutish `select_async`, `select_with_timer` dan foydalanadi, `select_timeout_async` `rt` ostida taymer aylanishini qayta ishlatadi. `SelectMode` ning `Rr`, `Rand`, `Bias` i bir nechta kanal bir vaqtda tayyor boʻlganda skanlash tartibini belgilaydi.

`SelectToken::slot_idx` slot raqamini oʻqiydi, `recv` mos qabul qiluvchidan xabarni oladi; token isteʼmol qilinmaganda yechilishda zaxira slot boʻshatiladi.

`state` tanlagich va har bir kanal o'rtasida umumiy bo'lgan `sel_state::SelState` ni qaytaradi; boshqa yo'llar undan kutish holatini kuzatish uchun foydalanishi mumkin (`is_waiting_sc`), chunki tanlagichning o'zi yo'llararo almashilmaydi.

Bir xil turdagi bir nechta qabullovchi bo'lsa, `TypedSelect` dan foydalanish mumkin: u imzoda qabullovchi turini qat'iy belgilaydi, ish vaqtida esa `SelectMode::Rr` rejimida ishlaydigan `Select` hisoblanadi; yuvalaklar, bit kartasi, bir xil turlarni skanerlash va uyg'otish protokoli butunlay bir xil. Tur parametri faqat kompilyatsiya paytida turli qabullovchilarni rad etishni ta'minlaydi. Interfeys `Select` bilan bir xil: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` holatida yana `select_timeout_async` mavjud. `TypedToken::slot_idx` yuvalak indeksini beradi, `recv(&R)` esa xabarni olib chiqadi.

Quyidagi namoyish `examples/typed_select.rs` ga mos:

```rust
//! Bir xil turdagi kanallarda tur olingan `TypedSelect` dan foydalanishni ko'rsatadi.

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

`Multiplex::new()` izomorfik koʻp oqimli murakkaslashuvchini yaratadi, `bounded_tx`, `bounded_tx_with_weight` yuvoruvchilarni ulanadi va `MTx` qaytaradi. Bloklashuvchi boʻshatish `try_recv`, `recv`, `recv_timeout` dan foydalanadi, asinxron boʻshatish `recv_async`, `recv_with_timer` dan foydalanadi, `recv_timeout_async` `rt` ostida taymer aylanishini qayta ishlatadi. Har bir kanal har aylanishda koʻpi bilan ogʻirlik qadar xabarni boʻshatadi, `DEFAULT_WEIGHT` 128.

### Bir martalik kanallar

`oneshot::channel()` `(OneshotTx, OneshotRx)` qaytaradi. Yuboruvchining `send(self, val)` metodi faqat bir marta chaqirilishi mumkin; qabullovchi `try_recv`, `recv` va `recv_timeout` orqali blokirovkalab o'qiydi, shuningdek bevosita `Future` sifatida ishlatilishi yoki `recv_with_timer` orqali asinxron kutishi mumkin; `rt` yoqilganda `recv_timeout_async` va `bind_ui_wake` ham taqdim etiladi.

`OneshotPool::new(cap)` koʻpi bilan `cap` ta yadro keshlaydi, `channel()` ularni olib foydalanadi va yakunlangach qaytaradi, keyingi soʻrovlar avval keshdagi yadro qayta ishlatiladi.

### Yopish kengaytmasi

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` va qabul qiluvchi qaytaradi.

`CloseHandle` nusxalanishi mumkin; `tx_cnt` qolgan handle sonini qaytaradi, `close` joriy handle'ni aniq sarflaydi; yuboruvchi uch nuqta handle'ning `is_closed` barcha qabul qiluvchi uch nuqtalar chiqib ketganmi, shuni bildiradi. Oxirgi handle ozod etilganda, qabul qiluvchi uch nuqtadagi `recv` yopilish xatosi bilan qaytadi.

### Kutish guruhlari

`WaitGroup::new`, `with_data` va `with_threshold` kutish guruhini yaratadi; `guard` orqali `WaitGuard` hosil qilinadi, garda destruktori bajarilganda hisob birga kamayadi; `set_threshold` uyg'otish chegarasini dinamik o'zgartiradi; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` va `wait_async` orqali holatni tekshirish va kutish mumkin; `rt` yoqilganda yana `bind_ui_wake` taqdim etiladi.

`InlineWaitGroup` doimiy umumlashma orqali chegarani beradi, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` ni taqdim etadi, oʻzi struktura ichiga kirli joylashtirilishi mumkin.

### Xotira oʻlchashi

`examples/mem_audit.rs` hisoblagich allocator ni oʻrnatadi, har bir kanal turi uchun toʻrt xotira ajratishning uch aniq hodisani chop etadi: qurilgandan keyin, bitta xabar yuborilgandan keyin, va boʻshatilgandan keyin hali qoʻllab turilayotgan zaxira bloklar.

```sh
cargo run -p hio_chan --example mem_audit
```

Kirli qism qoʻshimcha ravishda `size_of` orqali alohida chop etiladi. Cheklangan halqa va xabar bloklarlari asosan toʻrt xotirada, ushbanda va kanallar massivi asosan kirli qismda.

### Birlashtirilgan amallar va xatolar

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` umumlashma kodning bir xil turdagi endpointlarni birlashtirib qayta ishlashini taʼminlaydi.

Xatolar amallar boʻyicha farqlanadi: `TrySendErr` da `Full`, `Closed` bor, `SendErr` qabul qiluvchilar toʻliq yopilganini bildiradi, `SendTimeoutErr` da `Timeout`, `Closed` bor, `TryRecvErr` da `Empty`, `Closed` bor, `RecvErr` yuvoruvchilar toʻliq yopilganini bildiradi, `RecvTimeoutErr` da `Timeout`, `Closed` bor. Yuborishda muvaffaqiyatsizlik xatolari barchasi `into_inner` orqali xabarni qaytarib olish mumkin.

## Samaradorlik baholash tafsilotlari

${ ./bench/detail.md }
