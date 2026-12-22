# hio_queue

hio иш вақтидаги қулфсиз навбат ва жараёнлараро улушланган хотира компонентлари. У чекланган ҳалқалар, сиғими 1 бўлган топшириш воситалари, чексиз сегментли навбатлар, шунингдек, улушланган хотира хариталашларидаги ҳалқалар ва саҳифалашланган slab'ларни тақдим этади. Уйғотиш томони уч ҳолатли белгилар, топологияни ҳисобга олувчи кечиктириш, жараён ичидаги манзил кутиши, шунингдек, жараёнлараро futex ва wait-on-address ҳайдовчиларини тақдим этади.

Навбатнинг ўзи фақат атомик операциялардан фойдаланади; тўхташ ва уйғотиш платформанинг тизим чақирувлари орқали амалга оширилади, манзил кутиш примитивлари йўқ тизимларда эса жараён ичидаги шартли ўзгарувчилар хўжайинига қайтилади. Жараён ичидаги ҳалқалар, битта уяли ва сегментли навбатлар бир хил `RawQueue` интерфейси орқали амалга ошади, шунинг учун танловчи ва кутиш мантиғи муайян навбат турини фарқлашга муҳтож эмас.

## Унумдорлик баҳолаши

${ ./bench.md }

## Асосий хусусиятлар

- Кэш сатри изоляцияси: `CachePad` нишон архитектурадаги кэш сатри бўйича мослаштирилади (x86_64, aarch64, arm64ec, powerpc64 учун 128 байт); ишлаб чиқарувчи ва истеъмолчи курсорлари турли сатрларда жойлашиб, сохта улашишнинг олдини олади.
- Чекланган ҳалқа: `SpscRing`, `MpscRing`, `MpmcRing` объектларининг уя массивлари мантиқий сиғимга мувофиқ жойлаштирилади; рақамлар ҳар бир айланмада ишлатилмаган охирги қисмни четлаб ўтади, ишлаб чиқарувчи эса тез йўналишда истеъмолчи курсорини ўқимайди. `SpscRing` ва `LazySpscRing` оммавий киритиш ва чиқаришни қўллаб-қувватлайди, `MpscRing` эса оммавий чиқаришни қўллаб-қувватлайди; `LazySpscRing` биринчи ёзиш амалига қадар уя хотирасини ажратмайди.
- Бир уяли топшириш: `OneSpsc` битта уя ва атомик ҳолат сўзини ишлатади, `OneMpsc`, `OneMpmc` эса иккита уя ва рақамлардан фойдаланади; мантиқий сиғим 1 га доимий, маълумотлар ичкарига жойлаштирилади ва стек хотираси ажратилмайди.
- Сегментли навбат: `SpscSeg`, `MpscSeg`, `MpmcSeg` объектларининг сиғими чексиз, хабарлар блокларга ташкил этилади; ўқиб бўлинган блоклар захира пулига ўтади ва барқарор ҳолатда ажратишчи такроран чақирилмайди.

  Блок ичидаги ҳар бир уя `WRITE`, `READ`, `DESTROY` ҳолатларига эга; бутун блок сўнгги ўқувчи томонидан қайтариб олинади.

  Ишлаб чиқарувчи CAS орқали рақамни ўзлаштиради; блок ичидаги сўнгги эркин уяни ўзлаштирган ишлаб чиқарувчи қийматни ёзишдан олдин кейинги блокни ўрнатади, шунинг учун истеъмолчи кейинги блокни қидирганда аллақачон қайтариб олинган блокдан ўтиб кетмайди.

  `MpscSeg` истеъмолчилари фақат эълон қилинган уяларни ўқийди; `MpmcSeg` истеъмолчилари аввал рақамни ўзлаштиради, сўнг тегишли ишлаб чиқарувчи қийматни ёзишини кутади.

  Чексиз MPMC учун ишлаб чиқарувчи жараёнлари бўйича йўналишларга бўлинган `MpmcShardSeg` ҳам мавжуд: ҳар бир йўналиш мустақил сегментли навбат бўлиб, ўз қайтариб олиш протоколини сақлайди; ишлаб чиқарувчилар ва истеъмолчилар энди бир хил рақам сатри учун рақобатлашмайди, истеъмолчилар эса `used` битмапига қараб фақат ишлатилган йўналишларни сканерлайди.

  Йўналишлар зарурат бўйича ўрнатилади, ҳар бирида оз сондаги захира блоклари кэшланади; ишлатилмаган йўналишларга хабар блоклари ажратилмайди.
- Уйғотиш белгиси: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` уч ҳолатни сақлайди; `mark_notified` нишон аллақачон уйғонган бўлса тўғридан-тўғри қайтади, бошқаларнинг уйғотиши ҳали давом этаётганини аниқласа аввал ўзлаштириш якунланишини кутади, бекор қилинса рақамни қайта ўзлаштириб тизим чақирувини бошлайди; `reset_to_idle` қайтиш ва уйқуга кетиш учун рақобатлашаётган уйғотишни қайтаради, бу эса уйғотишнинг йўқолиб кетишига йўл қўймайди.
- Ягона уйқу дарвозаси: `SleepGate` дарвоза ҳолати, кэш сатрини тўлдириш ҳамда `light_barrier` / `heavy_barrier` жуфтлигини бир жойга жамлаб, танловчи, иш вақти ядроси ва UI цикли томонидан умумий фойдаланилади. Ҳолатлар: `IDLE`, `ARMED`, `PENDING`, `SIGNALED`; ўзлаштирилгандан кейин аввал `PENDING` да тўхтаб қолади, уйғотиш муваффақиятли бўлсагина `SIGNALED` га ўтади, муваффақиятсиз бўлса `ARMED` га қайтади. Шунинг учун давом этаётган ўзлаштиришни кўрган томон уни якунлашини кутади, етказилмаган уйғотишни эса хабардор қилинган деб ҳисобламайди. `AwakeFlag` уйғотиш муваффақиятсиз бўлганда `NOTIFIED` битини бекор қилади, шунинг учун қайта уриниш ўзининг аввалги белгиси туфайли тўсиққа учрамайди.
- Бир марталик топшириш: `oneshot` битта `fetch_or` орқали қийматни эълон қилиб уйғотади; қабул қилувчи уни бир марта ўқиш орқали олиб кета олади; асинхрон waker'лар ичкарига жойлаштирилади, такроран сўров қилишда қайта клонланмайди, асинхрон сўров, тўсиқсиз қабул қилиш, қабул қилувчи томонидан бекор қилиш ва drop асосида ёпишни қўллаб-қувватлайди.
- Кечиктириш ва тўхташ: `Backoff` ва `BackoffCfg` айланиш ва процессор вақтини бошқаларга топшириш даражаси бўйича бюджетни илгари суради; стандарт қийматлар архитектура ва мавжуд CPU сонига қараб танланади, `set_cfg` эса глобал конфигурацияни ўзгартириш имконини беради. `park` модули жараён ичидаги `wait`, `wait_timeout`, `wake_one`, `wake_all` ҳамда жуфт асимметрик барьерга эга `Doorbell`'ни тақдим этади.
- Ибтидоий навбат интерфейси: `RawQueue` киритиш, чиқариш, узунлик ва сиғимни сўрашни бир хил тарзда амалга оширади; `RawSelectQueue` эса `try_select` орқали токен олади, `read_token` орқали элементларни кўчиради, MPMC амаллаштириши эса танлов босқичида уяни эгаллаб туради.
- Улушланган хотира бошлиғининг жойлашув изи маҳаллий FNV-1a орқали ҳисобланади, улушланган ҳалқалар ва slab'лар хэш кутубхонасидан фойдаланмайди; `ihash` фақат Windows'dagi номланган семафорлар кутиш жадвалини кэшлаш учун ишлатилади.
- Жараёнлараро кутиш: `OsSharedPark` [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) даги `SharedPark`'ни амалга оширади; macOS `os_sync_wait_on_address` дан, Linux эса `FUTEX_WAIT_BITSET` ва монотон соат муддати чегарасидан фойдаланади. `ShmParkTable` ва `ShmParkCtx` кутиш саноқ жадвалини улушланган хариталашга жойлаштиради ва хариталаш базавий манзилига кўра силжишни ҳисоблайди.
- Улушланган хотира ҳалқаси ва slab'лари: `ShmSpscRing`, `ShmMpscRing` ички кўрсаткичларни хариталаш базавий манзилига нисбатан байт силжиши сифатида ифодалайди, бу эса турли жараёнларнинг турли виртуал манзилларида уларни бириктириш имконини беради; `ShmPagedSlab` доимий саҳифалар, битмап ва авлодлараро seqlock орқали суратга олиб ўқишни тақдим этади.

## Хусусиятларни бошқариш

- `default`: `std` ва `shm`'ни бир вақтда ёқади.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` ҳамда (фақат Windows нишонлари учун) `ihash`'ни ҳам ёқади. Жараён ичидаги манзил кутиши ва дорбелллар (`park`, `Doorbell`, `OsSharedPark`), `oneshot` бир марталик топшириши, `ShmError`'дан `std::io::Error`'га ўтказиш, шунингдек, CPU сонига қараб кечиктириш конфигурациясини аниқлаш қўшилади; Windows'dagi номланган семафорлар кутиш жадвали `ihash`'дан фойдаланади.
- `shm`: `thiserror` qo'shildi. Yangi `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` hamda `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` kiritildi.
- `spin-stats`: birga `std` ni ham yoqadi. O'ziga xos (thread-local) chetlanish va inflight o'qish hisoblagichlari (`spin_stat::Stats`, `take` va `record_*`) yangi qo'shildi; o'lchov vositalari kutilishni aniq xog'aga bog'lash uchun ishlatiladi; tanlovchi hisoblagichlar `hio_chan::spin_stat` da joylashgan. Standartda o'chiq, yoqilganda har bir chetlanish bosqichida yana bir nechta buyruq bajariladi.

`std` o'chirilganda (`--no-default-features`), butun paket `#![no_std]` + `alloc` asosida kompilyatsiya qilinadi: jarayon ichidagi halqa, yagona yuvali navbat, bo'linadigan navbat, `Backoff`, `AwakeFlag` hamda `ShmParkTable`/`ShmParkCtx` baribir ishlatiladi; chetlanishning navbatni bo'shatish bosqichi `core::hint::spin_loop()` gacha soddalashtiriladi, barier esa sof apparat `fence` orqali o'tadi; `park`, `Doorbell`, `OsSharedPark` va `std::io::Error`ga o'tkazish olib tashlanadi. `shm` ham o'chirilganda ulashilgan xotira halqalari, ulashilgan xotira slab'lari, `ShmError` va `thiserror` bog'liqligi ham olib tashlanadi; bunday holatda bog'liqlik daraxtida `std`, `libc` va `windows-sys` bo'lmaydi.

## Fayl joylashuvi

Faqat tashqaridan yo'l orqali havola qilinadigan implementatsiyalar `pub mod` ni saqlaydi (`backoff`, `barrier`, `park`, `spin_stat`); qolgan modullar xususiy bo'lib, ochiq elementlarning barchasi crate ildizidan yassi tarzda eksport qilinadi.

- `src/lib.rs`: modul deklaratsiyalari, xususiyatlar bilan shartlangan bloklar va ochiq eksportlar.
- `src/raw.rs`: `RawQueue` va `RawSelectQueue` trait'lari.
- `src/pad.rs`: kesh satrini muvofiqlashtiruvchi `CachePad` qadoqlanishi.
- `src/lap.rs`: chegaralangan halqa uchun raqam hisob-kitoblari va yuvalarni tasvirlash.
- `src/heap.rs`: glibc ostida yuguruvchi xotirani qayta tiklashda paket hajmini qisqartirish, har bir bo'shatishda `malloc_trim` ni chaqirishning oldini olish.
- `src/shm_util.rs`: ulashilgan hududni muvofiqlashtirish, joylashuvni hisoblash va chegaralarni tekshirish yordamchilari.
- `src/spsc_ring.rs`: chegaralangan SPSC halqasi va kechiktirilgan ajratish variantlari.
- `src/mpsc_ring.rs`: chegaralangan MPSC halqasi.
- `src/mpmc_ring.rs`: chegaralangan MPMC halqasi.
- `src/turn_ring.rs`: `MpscRing` va `MpmcRing` uchun umumiy raqam halqasi; ichki tur bo'lib, tashqariga eksport qilinmaydi.
- `src/seg_spare.rs`: bo'linadigan navbatning zaxira bloklar jamg'armasi `SparePool` va blok protokoli `SpareBlock`; ichki turlar.
- `src/one.rs`: sig'imi 1 bo'lgan SPSC, MPSC va MPMC navbatlari.
- `src/seg_spsc.rs`: chegarasiz SPSC bo'linadigan navbati.
- `src/seg_mpsc.rs`: chegarasiz MPSC bo'linadigan navbati; bitta raqam zanjiri va ishlab chiqaruvchilar o'rtasida umumiy FIFO.
- `src/seg_shard.rs`: MPSC va MPMC uchun kanallarga bo'lingan navbatlarda umumiy ishlatiladigan kanal mexanizmi: xog'a kanali keshi, kechiktirilgan o'rnatish jadvali, birinchi o'rnatishdagi raqobat, zaxira bloklarni qayta tiklash, bit kartasini skanerlash va yo'q qilish (`std` xususiyati).
- `src/seg_mpsc_shard.rs`: chegarasiz MPSC ning ishlab chiqaruvchi xog'lari bo'yicha kanallarga bo'lingan varianti; har bir kanal uchun alohida `MpscSeg` mavjud, bitta xog'a ichida FIFO, xog'alar o'rtasida tartibsiz (`std` xususiyati).
- `src/seg_mpmc.rs`: chegarasiz MPMC bo'linadigan navbati; bitta raqam zanjiri va ishlab chiqaruvchilar o'rtasida umumiy FIFO.
- `src/seg_mpmc_shard.rs`: chegarasiz MPMC ning ishlab chiqaruvchi xog'lari bo'yicha kanallarga bo'lingan varianti; har bir kanal uchun alohida `MpmcSeg` mavjud, iste'molchilar barcha kanallarni skanerlaydi; bitta xog'a ichida FIFO, xog'alar o'rtasida tartibsiz (`std` xususiyati).
- `src/awake.rs`: uch holatli uyg'otish belgisi.
- `src/sleep_gate.rs`: uyqu darvozasi `SleepGate`, unda bajarilayotgan topshiriqni qabul qilish holati `PENDING` mavjud.
- `src/oneshot.rs`: bir martalik yagona qiymat uzatish vositalari `OneshotTx`, `OneshotRx` va `oneshot` (`std` xususiyati).
- `src/backoff.rs`: aylanish va navbatni bo'shatish asosidagi chetlanish.
- `src/park.rs`: jarayon ichidagi manzilni kutish, uyg'otish va qo'ng'iroq (`std` xususiyati).
- `src/barrier.rs`: uyg'otish chegarasidagi xotira barierlari; to'rt guruhga bo'lingan.
  - Asimmetrik juftlik: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linuxda tezlashtirilgan `membarrier` ro'yxatga olinganda issiq yo'l apparat barierisiz ishlaydi; Windowsda esa `compiler_fence` va sovuq yo'ldagi `FlushProcessWriteBuffers` qo'llanadi; `light_barrier_free` mahalliy yengil yarim barier apparat barierisiz ishlayotganini bildiradi, shu bois chaqiruvchi ikki protokol orasidan birini tanlay oladi.
  - Simmetrik SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW dan keyingi tekshiruvga yordam: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - To'xtash barieri: `park_fence`.
- `src/park_shared.rs`: jarayonlar o'rtasidagi `SharedPark` drayveri (`std` xususiyati) va `std` bo'lmaganda ishlatiladigan ulashilgan kutish jadvali.
- `src/shm_ring.rs`: ulashilgan xotiradagi SPSC va MPSC halqalari (`shm` xususiyati).
- `src/shm_slab.rs`: ulashilgan xotiradagi sahifalangan slab (`shm` xususiyati).
- `src/spin_stat.rs`: o'ziga xos (thread-local) chetlanish va inflight o'qish hisoblagichlari (`spin-stats` xususiyati).
- `src/error.rs`: `ShmError` (`shm` xususiyati).

## Ishlatish va interfeyslar

Protses ichidagi halqa, yagona slotli va bo'laklangan navbatlar barchasi `hio_queue::RawQueue` interfeysini amalga oshiradi. Kirish va chiqish nuqtalari metodlari `unsafe`: chaqiruvchi har bir navbatda faqat ruxsat etilgan ishlab chiqaruvchi va iste'molchilar soni bo'lishini kafolatlashi kerak — SPSC bitta ishlab chiqaruvchi va bitta iste'molchi, MPSC ko'p ishlab chiqaruvchi va bitta iste'molchi, MPMC istalgan son. `len`, `cap`, `is_empty` va `is_full` faqat o'qiladigan kursorlar bo'lib, ularni xavfsiz ulash mumkin. `MultiProducer` va `MultiConsumer` belgilari navbatda ko'p ishlab chiqaruvchi yoki iste'molchiga ruxsat berilganini bildiradi; yuqori darajali kanallar shunga qarab nuqta handle'larini klonlashni cheklaydi. `LazySpscRing` faqat `RawQueue` interfeysini amalga oshiradi; qolgan chegaralangan halqalar, yagona slotli navbatlar va bo'laklangan navbatlar esa `RawSelectQueue` interfeysini ham amalga oshirib, tanlagichga elementlarni ikki bosqichda olish imkonini beradi.

### Chegaralangan halqalar

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// XAVFSIZLIK: Bu misolda yagona ishlab chiqaruvchi va iste'molchi mavjud.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Toliq ishlaydigan versiyani `examples/queue_basic.rs` faylida ko'rish mumkin (unda yagona slotli topshirish va bo'laklangan navbat ham namoyish etiladi).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` va `MpmcRing::new(cap)` mantiqiy sig'imi `cap` bo'lgan navbatlarni yaratadi.

`SpscRing` va `LazySpscRing` `unsafe push_batch` hamda `unsafe pop_batch` metodlarini taqdim etadi; `MpscRing` esa `unsafe pop_batch` metodini taqdim etadi (chaqiruvchi yagona iste'molchi bo'lishi kerak). SPSC dagi `unsafe pop_batch_mapped` xaritalash yopiq ifodasi panic qilgan taqdirda ham iste'molchi kursorini oldinga siljitadi; olingan slotlar qayta o'qilmaydi. Xaritalash yopiq ifodasi bir xil halqaga qayta murojaat qilishi mumkin emas. `LazySpscRing` birinchi yozuv sodir bo'lguncha slotlar massivini ajratmaydi; `is_allocated` usuli bu holatni bildiradi.

`MpscRing` va `MpmcRing` ichki raqamli halqa — `TurnRing` dan umumiy foydalanadi. Ular raqam asosida slotlarni joylashtiradi, `Release` slot markasi orqali elementlarni e'lon qiladi va nosimmetrik to'siqlardan foydalanadi (ishlab chiqaruvchi uchun yengil to'siq, to'xtab turuvchi tomon uchun kuchliroq to'siq). Bu tanlagichning bo'sh navbatni aniqlashi bilan uyg'un ishlaydi; `MpscRing`ning iste'molchi tomoni faqat o'z kesh so'zlarini yozadi va CAS ishlatmaydi.

### Yagona slotli topshirish va bo'laklangan navbatlar

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// XAVFSIZLIK: Bu misolda yagona ishlab chiqaruvchi va iste'molchi mavjud.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` va `OneMpmc::new()` funksiyalari sig'imni qabul qilmaydi; ularning mantiqiy sig'imi 1 ga teng, holat va slotlar esa struktura ichida joylashadi.

`SpscSeg::new()`, `MpscSeg::new()` va `MpmcSeg::new()` funksiyalari cheksiz navbatlarni yaratadi. `push` muvaffaqiyatsizlikni qaytarmaydi, biroq `unsafe` bo'lib, chaqiruvchi yagona ishlab chiqaruvchi bo'lishi kerak; `try_pop` ham yagona iste'molchini talab qiladi. `trim_spare` zaxira massivdagi bloklarni ozod etadi va ular sonini qaytaradi.

### Uyg'otish, chekinish va to'xtab turish

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Yuboruvchi: maqsad allaqachon uyg'on bo'lsa, true qaytaradi va tizim chaqiruvi talab etilmaydi; yo'ldagi uyg'otish hali yakunlanmagan bo'lsa, tizim chaqiruvi o'zi boshlanadi
let already_awake = flag.mark_notified();
// Maqsad sikli: IDLE holatini e'lon qiladi va unga raqobatlashadigan uyg'otish mavjudligini qaytaradi
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Toliq ishlaydigan versiyani `examples/wake_backoff.rs` faylida ko'rish mumkin.

`AwakeFlag`ning `new` usuli `AWAKE` holatini qaytaradi; `set_awake` bajarilishi kutilayotgan bildirishnomalarni tozalaydi, `reset_to_idle` esa uxlatishdan oldin `IDLE` holatini e'lon qiladi. `mark_notified` uyg'otishni qayd etadi va bu safar tizim chaqiruvi kerakligini bildiradi: maqsad uyg'on bo'lsa, true qaytaradi. Faqat `NOTIFIED` biti mavjud bo'lsa, boshqa yuboruvchining chaqiruvi hali ham yo'lda demakdir; avval cheklangan muddatda o'z-o'zini aylantirib, uning yakunlanishini kutadi. Agar maqsad `AWAKE` holatiga o'tsa, bildirishnoma yetkazilgan deb hisoblanadi; agar da'vo qaytarib olingan bo'lsa, da'vo qayta beriladi va false qaytariladi, tizim chaqiruvi esa chaqiruvchi tomonidan boshlanadi.

`BackoffCfg::new(spin_limit, yield_limit)` resurslar chegarasini belgilaydi; `Backoff::new` joriy global konfiguratsiyadan foydalanadi, `with_cfg` ko'rsatilgan konfiguratsiyani, `with_profile` esa `HardwareProfile` asosida aniqlangan o'z-o'zini aylantirish va navbatga yordam berish chuqurligini qo'llaydi, `for_selector_wait` esa tanlagichning to'sib turib kutishi uchun ishlatiladi. `spin`, `snooze` va `yield_now` ketma-ketlikni ilg'oradi, `is_done` resurslar tugaganini bildiradi, `reset` esa jarayonni qayta boshlaydi. `set_cfg` protsess darajasidagi konfiguratsiyani almashtiradi, `active_cfg` esa amaldagi konfiguratsiyani qaytaradi.

`hio_queue::park` modulidagi `wait`, `wait_timeout`, `wake_one` va `wake_all` metodlari `AtomicU32` bilan ishlaydi. `Doorbell` esa `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` va `park_until` metodlarini taqdim etadi.

### Dastlabki navbat interfeysi

`RawQueue` `Item` va `IS_BOUNDED`ni ta'riflaydi hamda quyidagi metodlarni taqdim etadi:

- `unsafe try_push_ptr`: elementni ko'rsatgich bo'yicha ko'chirib, muvaffaqiyatli bo'lsa, egalik huquqini navbatga o'tkazadi.
- `unsafe try_push` va `unsafe try_push_one`: elementni qiymat bo'yicha navbatga qo'shadi; muvaffaqiyatsiz bo'lsa, asl qiymatni qaytaradi. Chaqiruvchi ushbu navbatga ruxsat etilgan ishlab chiqaruvchi bo'lishi kerak. `try_push_one` faqat bir marta tekshiradi: halqa to'la bo'lsa, darhol muvaffaqiyatsizlikni qaytaradi va to'sib turuvchi yuboruvchi uchun to'liq halqa muddatidagi imtiyozli o'z-o'zini aylantirishni ishga solmaydi. Bu asinxron yuborish va `try_send` metodlariga qayta urinish resurslarini o'zlari boshqarish imkonini beradi.
- `unsafe try_pop` va `unsafe try_pop_final`: elementni navbatdan olib tashlaydi. Chaqiruvchi ushbu navbatga ruxsat etilgan iste'molchi bo'lishi kerak; ikkinchi usul kutish va tanlash yo'llarida qayta tekshirish uchun mo'ljalangan.
- `len`, `cap`, `is_empty` va `is_full`: navbat uzunligi va sig'imini tekshiradi. Cheksiz navbatlar uchun `cap` `None`ni qaytaradi.

`RawSelectQueue` `Token` va `CLAIM_ON_SELECT`ni qo'shadi hamda quyidagilarni taqdim etadi:

- `unsafe try_select`: keyingi o'qiladigan elementni tanlashga urinish qiladi va tokenni qaytaradi; `CLAIM_ON_SELECT` true bo'lsa, slot ham egallanadi.
- `unsafe read_token`: token asosida elementni olib tashlaydi.
- `unsafe drop_token`: o'qilmagan slot tokenlarini tashlab yuboradi; `CLAIM_ON_SELECT` qiymati true bo'lganda chaqirish talab etiladi.

`MpmcRing`, `OneMpmc`, `MpmcSeg` va `MpmcShardSeg` implementatsiyalarida `CLAIM_ON_SELECT` qiymati true, qolgan implementatsiyalarda esa false.

`CachePad<T>` qiymatni kash qatori bo'yicha moslashtiradi; `CachePad::new` orqali quriladi, ochiq maydonlari esa ichki qiymatni bevosita o'z ichiga oladi.

### Jarayonlararo kutish

`OsSharedPark` `hio_trait::SharedPark` interfeysining `wait_u32`, `wake_one` va `wake_all` metodlarini amalga oshiradi. macOS `dlsym` orqali `os_sync_wait_on_address` ni tahlil qiladi, Linux esa `FUTEX_WAIT_BITSET` va monoton soatning tugash vaqtidan foydalanadi, Miri jarayon ichki jadvalidan foydalanadi; boshqa tizimlar `Unsupported` qaytaradi. Jarayon ichki jadvali manzillar bo'yicha hashlash orqali kovachlarga bo'linadi, `wake_one` butun kovachni uyg'otadi, kovachdagi boshqa kutayotgan tomonlar o'z qiymatlarini qayta tekshirib yana to'xtaydi; to'qnashuvchi manzillar uyg'otishni yo'qotmaydi.

`ShmParkTable<BUCKET>` — umumiy hudud boshida joylashgan kutish soni jadvali bo'lib, `magic`, `region_hash` va `wait_cnt_li` maydonlarini o'z ichiga oladi; `init_in_place(region_hash)` orqali boshlanadi. Har bir kovach so'zi davrni yuqori 16 bitda, joriy davrdagi kutish sonini esa quyi 16 bitda saqlaydi. Windowsda jarayonlararo kutish `epoch & 15` asosida 16 ta nomlangan semafor orqali navbatma-navbat bajariladi, shu sababli bir kovachdagi turli manzillar bir-birining uyg'otishini egallab olmaydi.

`ShmParkCtx::new(table, base_addr)` kutish jadvalini joriy jarayonning akslantirilgan asosiy manzili bilan bog'laydi; `rel_offset` atomik manzilni akslantirish ichidagi ofsetga aylantiradi. Windowsda bu kontekst jarayonlararo kutish uchun ochilgan nomlangan semafor handlelarini saqlaydi va kontekst yo'q qilinganda ularni `CloseHandle` orqali yopadi; bundan keyin jarayon darajasidagi doimiy kesh mavjud bo'lmaydi.

### Umumiy xotira halqasi va sahifalash tuzilmasi

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

To'liq ishlaydigan versiya `examples/shm_ring.rs` da ko'rsatilgan.

`ShmSpscRing` va `ShmMpscRing` umumiy hududining asosiy manzili kamida 128 baytga moslashtirilgan; `ShmRingHdr`, `ShmProducerLine` va `ShmConsumerLine` mos ravishda 0, 128 va 256 ofsetlarda joylashadi. Ikkala halqaning element turlari `Copy` traitini amalga oshirishi talab etiladi; `ShmPagedSlab` esa `ShmPlain` — ya'ni paddingi, ko'rsatkichi bo'lmagan va har qanday bit naqshida ishlashi mumkin bo'lgan `Copy` turini talab qiladi; skalyarlar va massivlar uchun bu imkoniyat amalga oshirilgan. `usize` va `isize` ikki tomonda bir xil so'z kengligida ishlatiladi; turli arxitekturalar o'rtasida umumiy foydalanishda ularning o'rniga o'zgarmas kenglikdagi turlardan foydalanish kerak.

`#[repr(C)]` bilan belgilangan maxsus strukturalar maydonlari paddingsiz bo'lganda mustaqil ravishda amalga oshirilishi mumkin:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// XAVFSIZLIK: Maydonlar zich joylashgan, padding yo'q; butun sonlarning barcha bit naqshlari haqiqiy.
unsafe impl ShmPlain for Row {}
```

Qurish va ulash:

- `required_byte_len(cap)` aniq bayt sonini qaytaradi.
- `init_in_slice` yoziladigan slice ichida boshlab beradi.
- `unsafe init_raw` dastlabki akslantirilgan ko'rsatkich ustida boshlab beradi.
- `unsafe attach_raw` va `unsafe attach_shm` allaqachon boshlab berilgan akslantirishga ulanadi; `attach_shm` `hio_trait::ShmRegion` ni qabul qiladi.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` va `cap` metodlarini taqdim etadi. `ShmMpscRing` esa `try_push`, `try_pop`, `len`, `is_empty` va `cap` metodlarini taqdim etadi.

SPSC halqasi ishlab chiqaruvchi va iste'molchi holatlarini ajratadi, shu sababli har bir ish jarayoni PIDi uchun bitta halqa ishlatishga mos keladi. MPSC halqasi ishlab chiqaruvchilar bir-biriga ishonadi deb faraz qiladi: ishlab chiqaruvchi `tail`ni egallagandan keyin, ammo `slot.turn`ni e'lon qilishdan oldin qulab qolsa, iste'molchi shu tugallanmagan slotda to'xtab qoladi.

`ShmPagedSlab<T: ShmPlain>` oldindan akslantirilgan o'zgarmas hudud ichida slotlarni ajratadi va `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` hamda `for_each_live` metodlarini taqdim etadi.

`update` metodidagi yopiq funksiya panic qilsa, slot yangilanishdan oldingi `TAG_LIVE` holatiga qaytariladi; yuklama o'zgartirilmaydi va eski handle hamon amal qiladi. Ajratilgan slotlarda kechikkan `free` noto'g'ri tozalab qo'ygan bit kartasi bitlari tiklanadi.

Yozuvchi tomon `alloc` yoki `update` jarayonining o'rtasida qulab qolsa, slot doimiy ravishda yozish holatida qoladi: `free`, `update` va `try_read_snapshot` uning ustida muvaffaqiyatsiz bajariladi, bundan keyin esa bu slotga yangi ma'lumotlar ajratilmaydi. Halqa tomonidagi qulash chegaralari `src/shm_ring.rs` dagi modul hujjatida bayon qilingan, slab tomonidagi chegaralar esa shu bandda tavsiflangan.

Slot holatlari `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` va `TAG_RETIRED` belgilari bilan ifodalanadi; generatsiya `SHM_GEN_MAX` ga yetgach, slot doimiy ravishda nafaqaga chiqariladi. `ShmHandle` sahifa raqami, slot raqami va generatsiyani birlashtiradi; `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` va `from_u64` metodlarini taqdim etadi.

`ShmError` tarkibiga `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` va `SlabFull` kiradi. `ShmSlabHdr` — tashqariga eksport qilingan slab bosh strukturasidir; slot strukturalari esa tashqariga eksport qilinmaydi.

## Unumdorlik baholash tafsilotlari

${ ./bench/detail.md }
