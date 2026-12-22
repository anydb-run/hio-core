# hio_exec

hio yadroli yechilishkernel. Bir operatsion tizim treadi bajarish yadrosini eksklyuziv egallaydi; vazifalar, tayyor navbat, vaqt gʻilmini va bloklovchi havuz shu treadga tegishli. Yechilish issik yoʻlida qulf qoʻllanilmaydi, atomariy buyruqlar ham berilmaydi.

U yuqori qatlamga uchta narsani taqdim etadi: vazifalarni yaratish va uyg'otish, vazifalarni belgilangan muddat bo'yicha uyg'otish, bloklovchi chaqiruvlarni yadrodan tashqari iplarga topshirish. Tugash hodisalari chaqiruvchi tomonning drayveri orqali kiritiladi, shuning uchun bir xil yadro ham real platforma drayverlarida, ham butunlay xotiradagi deterministik test backendida ishlay oladi.

## Samaradorlik baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Biaslangan havola hisoblagichi: 56 baytli vazifa sarlavhasi ega ipda oddiy hisobdan foydalanadi, faqat yadrolararo klonlangan uyg'otgich masofaviy hisobga o'tadi; mahalliy uyg'otish, klonlash va bo'shatish oddiy o'qish/yozishdir.
- Sahifalang vazifa sloti: 128 dan 2048 baytgacha beshta oʻlcham sinfi 16 baytga moslashtirib, 16 KiB sahifadan kesiladi. Har bir yadro boʻsh bloklarni keshlaydi; yaratish va yakunlanish issik yoʻllarida atomariy buyruqlar berilmaydi; manzil vazifa hayot davomida oʻzgarmaydi. Butun sahifa bloklari qaytarilganda sahifa toʻgʻridan-toʻgʻri global tayanchchiga topshiriladi; 1 Hz zarb davomida ishlatilmagan oʻlcham sinfi ham kesh blokini sahifaga qaytaradi, shu sababli boʻsh yadrolar xotirani uzoq vaqt ushlab turmaydi. Moslashtirish talabi 16 baytdan oshgan future mustaqil toʻrtli tayanchga qaytariladi.
- Nol atomariy ildiz oʻygʻitish: `block_on` ildiz future oʻygʻituvchisi referent hisoblagichi va oʻygʻitish bitini egalar treadning oddiy birliklarida saqlaydi; mahalliy oʻygʻitish, klonlash va chiqarishda atomariy buyruqlar berilmaydi; faqat boshqa treadga klonlangan oʻygʻituvchilar kuchli referentga koʻtariladi va atomariy maydonlar orqali xabar beradi. Yadro oralari oʻygʻitish qulfisiz qoʻshuvchi sloti orqali beriladi, har bir oʻygʻitish uchun qulf qoʻllanilmaydi; yopish signali yoʻlda boʻlgan yadro oralari signal chiqishini kutadi, qolgan mahalliy referentlarni esa kuchli referent hisoblagichiga aylantiradi; kechikkan oʻygʻituvchini soʻnggi uni chiqargan tread qayta tiklaydi.
- Bir martalik kirish sikli: haydovchi har bir davrda bir marta kontekstga kiradi; oʻygʻitish chekka, vaqt siljitish va vazifa haydovchisi bir xil kirish holatidan foydalanadi; taymersiz davr 64 davrlik zarb bilan soatni katta usulida qayta tiklaydi, boʻsh yoki toʻliq mahalliy sikllar har davrda soatni chaqirmaydi.
- Uzoq oʻygʻitish boshqaruvidagi adaptiv aylanish: chekka yadro orali haqiqatan qaytish yoki ildiz future uzoq oʻygʻitish kuzatilganda, toʻxtash byudjeti `SHORT_SPIN_CNT` ga qayta oʻrnatiladi; har bir ish kutilmagan aylanish yarimiga tushadi. Toʻliq yadroli I/O sikllari shu sababdan yadro kutishidan oldin nol aylanishda boʻladi, uzoq ishlab chiqaruvchi portlashida esa darhol keyingi oʻygʻitishni ushlaydi.
- Vazifalar referent ushlamaydi: yadro konteksti orqali yaratilgan vazifalar faqat kontekst raqami, qabul qutisi kursori va avlodni yozib qoʻyadi; yaratish va chiqarishda referent hisoblagichi bir martadan kamayadi; yadro oralari chekka toʻgʻridan-toʻgʻri shu qabul qutisiga tushadi, global reyest skanirlanmaydi. Qabul qutisi avlod boʻyicha qayta ishlatiladi, muddati oʻtgan chekka yuboruvchiga qaytariladi, shu sababdan kechikkan oʻygʻituvchi yangi kontekstga yozmaydi.
- Allokatsiyasiz tayyor navbat: 2 KB qat'iy halqa birinchi darajali keshda doimiy turadi, yana yaqinda uyg'otilgan uyacha va vazifa sarlavhasi maydonlarini qayta ishlatadigan intruziv to'lib-toshish bog'langan ro'yxati mavjud; cho'qqi so'nggach, navbat qat'iy bandligiga qaytadi.
- Konstali vaqtli taymer: to‘rt darajali 64 uyali bit xaritali vaqt g‘ildiragi jami 4 KB joy egallaydi; keygi muddat bit xaritasini aylantirish va oxirgi nol bitlarni sanash orqali bir martada hisoblanadi, bo‘sh uyalarning barchasi o‘tkazib yuboriladi; bundan tashqari, joyida qayta o‘rnatilishi va bekor qilinishi mumkin bo‘lgan mustaqil `TimerSlot` ham taqdim etiladi. `with_tick_ns` orqali kadrlashni 250 µs yoki 500 µs ga o‘zgartirish mumkin; to‘rt darajali 64 uyalik tuzilma va 4 KB hajmi o‘zgarmaydi, ammo butun davrda ifodalash mumkin bo‘lgan vaqt kadrlashga qarab qisqaradi; subkadrlash muddatlari aniq nanosekundli tezkor yo‘ldan o‘tadi, muddati yetmagan bo‘lsa, ro‘yxat o‘zgartirilmaydi, darajalar o‘rtasida ketma-ketlik yuz bersa muddati tugagan butun ro‘yxat birgalikda qayta taqsimlanadi, bir uyadagi elementlar esa FIFO tartibida saqlanadi. Ommaviy bekor qilish faqat joriy eng kichik qiymat olib tashlanganidan keyin bir marta qayta hisoblashni bajaradi, shu tariqa har birini alohida qayta tekshirishdan qochiladi.
- Inertial devor soati va uyg‘onishdan keyingi ilgaklar: `now_ns` / `now_ms` har bir davrda ijrochilar tomonidan keshlangan monoton soatni o‘qiydi; `wall_clock_us` / `wall_clock_ms` tez-tez `clock_gettime` tizim chaqiruvlaridan qochish uchun inertial kalibrlashdan foydalanadi; `register_wake_hook` ulanishlar to‘plami yoki holatlar mashinasiga yadro uyg‘onishdan qaytganidan keyin kam xarajatli qaytish funksiyasini avlod raqami asosida ro‘yxatdan o‘tkazish imkonini beradi.
- Og‘irlikli guruhli jadallashtirish: yordamchi jadallashtirish guruhlari eng kichik masshtablangan virtual ish vaqtiga ko‘ra tanlanadi; ulushni hisoblash oldindan hisoblangan o‘zgarmas nuqtali teskari qiymatlarga o‘tkazildi, shu sababli hisob-kitob uchun bir marta ko‘paytirish-qo‘shish va bir marta o‘ngga siljitish kifoya, butun sonli bo‘lish endi talab etilmaydi; har bir so‘rov devor soati farqiga ko‘ra hisoblanadi, bir martalik hisob-kitob hamkorlikli bo‘linma bilan cheklanadi, yadro o‘zagi operatsion tizim tomonidan o‘zgartirilgan vaqt esa o‘zgartirilgan guruhga hisoblanmaydi; poll ichidagi haqiqiy to‘sib qo‘yish ham faqat bitta bo‘linma sifatida hisoblanadi, chunki bunday vazifa butun yadroni egallaydi va aslida to‘sib qo‘yishlar to‘plamiga topshirilishi kerak; yordamchi guruhdan hech qachon foydalanmagan yadro bo‘sh vaqtni qayta o‘rnatish bosqichini butunlay o‘tkazib yuboradi.
- Boʻsh xotira qayta tiklash: 1 Hz qayta tiklash qoʻshuvchisi sikl bilan oldinga yuradi; slot jadvallari, bufer havuzlari yoki haydovchilar boʻsh fizik xotirani shu yoʻl bilan qaytarishi mumkin, maxsus taymer vazifasi talab qilinmaydi; qoʻshuvchilar avlodli zich slot jadvalida saqlanadi, roʻxdan chiqarish va jonli tekshirish doimiy vaqtda amalga oshiriladi, zarb snapshoti bir xil buferdan foydalanadi, barqaror ish paytida tayanch berilmaydi; vazifa slot jadvalining boʻsh oʻlcham sinflari ham shu zargan osilgan, faqat haqiqatan kesh blok borida keyingi qayta tiklash vaqti toʻxtash yuqori chegarasiga kiritiladi.
- Katta bloklovchi havuz: birinchi bloklovchi vazifa ishchi treadlarni yaratadi; boʻsh muddat oʻtishidan soʻng treadlar oʻz-oʻzini yakunlaydi; bloklovchi imkoniyatdan foydalanmagan yadrolarda qolgan treadlar boʻlmaydi; natijalar qulfisiz yagona qiymat kanali orqali qaytariladi, kutayotgan tomon qulf ishlamagan holda soʻrov qiladi, bekor qilish va havuz yopilishi aniq xatolarga aylantiriladi.
- Tartibli yopish: ijrochi avval ildiz uyg'otishni yopadi, so'ng faol vazifalarni bekor qiladi, taymer g'ildiragini tozalaydi, ishchi iplarni kutib birlashtiradi va oxirida drayverni bo'shatadi; kechikkan uyg'otishlar faqat yopilgan signalga tushadi.
- `no_std` + `alloc` ikki yoʻnalishli: standart `std` xususiyati tizim soati, bloklovchi tread havuzi va standart kutubxona xato aylantirishini taqdim etadi; standart xususiyatlar oʻchirilganda, yechilishkernel, vaqt gʻilmini va chekka qabul qutisi toʻliq kompilyatsiya qilinadi; mahalliy holat yagona slot interfeysi orqali olib boriladi; yalqin mashina platformalari `register_bare_tls_hook` orqali "joriy yadro raqami + har yadro slot kursori" qaytib chaqiruvchisini roʻyxatga olishi mumkin, roʻyxatga olinmaganda yadro 0 ichki statik slotiga qaytadi.

## Fayl tuzilishi

- `src/lib.rs`: paket darajasidagi umumiy ko‘rib chiqish va oshkor interfeyslarni eksport qilish.
- `src/task/`: vazifa boshlari, og‘ishli havolalar hisobi, holatlar mashinasi va dastlabki vazifa tutilmalari.
- `src/slab.rs`: har bir yadro uchun o‘lcham sinflariga oid vazifa uyalari keshi, 16 KiB hajmdagi sahifalash bo‘laklari va sahifa darajasidagi qayta tiklash.
- `src/tls.rs`: yadroga xos holatlar uchun birlashtirilgan uyalari, mezbon o‘zakka xos holatlar va yalang‘och mashina uyalari uchun qaytish funksiyalari.
- `src/cold_mutex.rs`: sovuq yo‘llar uchun o‘zaro istisno: mezbon `Mutex` yoki yalang‘och mashinadagi bir baytli o‘z-o‘zini to‘sib turadigan qulf.
- `src/portable.rs`: panikani cheklash, havolalar hisobining toshib ketishida ishlashni to‘xtatish va resursdan voz kechib ortga qaytish.
- `src/waker.rs`: ikki yo‘lli uyg‘otish jadvali, qarzga olingan uyg‘otgichlar va yadro o‘rtasidagi chipta qabul qutilari.
- `src/queue/`: tayyorlik halqasi, toshib chiqish ro‘yxati, hamkorlik budjeti va yadro konteksti.
- `src/sched/`: vaqt poralari asosidagi hamkorlik bilan oldindan to'sishtirish va og'irlikli adolatli navbatlar (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: vaqt g'ildiragi, uyqu va muddat o'tish primitivlari, davriy taymerlar, joyida qayta sozlanadigan `TimerSlot`, 1 Hz qaytarib olish iligi (`ReclaimSlot`) va uyg'onganidan keyingi iligi.
- `src/blocking.rs`: ehtiyoj bo‘yicha yaratiladigan va bo‘sh vaqtda yopiladigan to‘sib qo‘yish o‘zaklari to‘plami (faqat `std`).
- `src/blocking_job.rs`: to'sib qoladigan vazifa turlarini yo'q qilish birligi, natija uchun bir qiymatli yutqich va `BlockingHandle` (faqat `std`).
- `src/stack.rs`: ishchi oqim stog'i quyi chegarasini hisoblash (`worker_stack_byte`, faqat `std`).
- `src/exec/`: ijrochi sikli, tizim soati va yopilish tartibi.
- `src/step.rs`: mezbon voqea aylanishiga mo'ljallangan to'sib qolmas bir qadamli boshqaruv ko'prigi (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: uch holatli yadro uyqu chekara boshqaruvi `CoreState` va atomlarisiz bevosita uyg'onish tutqichi `TaskWakeRef`.
- `src/ui_wake.rs`: oqimlararo chekaranlarni birlashtiruvchi mezbon UI uyg'onish ko'prigi `UiWakeBridge`.
- `src/join.rs`: vazifalarni bog‘lash tutilmalari va natijalarni kengaytirish.
- `src/comb.rs`: qo‘shimcha alokatsiyasiz `join`, `try_join`, `select` va `Either`.
- `src/error.rs`: vazifa muvaffaqiyatsizligi sabablari.
- `examples/exec_loop.rs`: to‘liq namoyish: hosila qilingan vazifalar, resursdan voz kechish, timerlar, to‘sib qo‘yish va yopilish paytidagi tozalash.

## Foydalanish va interfeys

```rust
//! Aniqli mock orqa qismda `Executor` haydash: vazifa yaratish,
//! hamkorlikda oʻtkazib yuborish, sleep, interval va timeout kutish, bitta
//! bloklovchi yopish funksiyasini yuklab tashlash, 1 Hz qayta tiklash qoʻshuvchisini oʻrnatish va haydovchi
//! soʻndirilishida fon vazifasining bekor qilinishini namoyish qilish.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Qabul qilingan qayta tiklash zarblari sonini hisoblash.
struct TickHook {
  /// Qabul qilingan zarblar soni.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Uni ushlab turadigan future tashlab yuborilganda bir belgini oʻrnatadi.
struct DropProbe {
  /// Asosiy tread bilan umumiy belgi.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Namoyish uchun yigʻilgan qiymat.
struct Summary {
  /// Yaratilgan vazifa chiqish, `JoinResultExt` orqali oʻqiladi.
  joined: u32,
  /// Erkin kirish nuqtasi orqali yaratilgan vazifa chiqish.
  nested: u32,
  /// Yuklab tashlangan bloklovchi yopish funksiyasi chiqish.
  offloaded: u32,
  /// Ildiz future uxlashi davomida qabul qilingan qayta tiklash zarblari soni.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Yaratilgan vazifa qiymat hosil qilishdan oldin uchi marta oʻtkazib yuboradi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Erkin kirish nuqtasi shu tread kirgan kontekstga ishoratadi.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloklovchi yopish funksiyasi yadro tashqarisida ishlaydi va natijani sikl orqali qaytaradi.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Har bir davr uchun bir zarb, bir xil 4 KB vaqt gʻilmini orqali taqdim etiladi.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Ichki sleep muddatdan oshib ketgani uchun poygada avval timeout boʻladi.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Bekor qilingan vazifa qiymat oʻrniga bekor qilishni hisobot qiladi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Imitatsiya soati bir oraliqdan oshib oʻtgach, 1 Hz qoʻshuvchi faollanadi.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fon vazifasi shu yerda toʻxtaydi; haydovchini tashlab yuborish uni bekor qiladi.
    // Probe future tomonidan ushlangani uchun soʻrov qilinmagan vazifa uni baribir tashlab yuboradi.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

To'liq namoyish `examples/exec_loop.rs` da, deterministik test backendida ishlaydi.

## Interfeys

### Ijrochi

`Executor<D, C = SystemClock>` `std` ostida standart ravishda tizim soatiga bog'lanadi va bitta yadro kontekstini bitta boshqaruvchi bilan birlashtiradi; yalangan apparat `not(feature = "std")` da tizim soati yo'q, shuning uchun `Executor<D, C>` da soat turi aniq ko'rsatilishi shart. Bitta umumlashtirilgan amal ikkala qurilishni ham qo'llab-quvvatlaydi, aylanish va yopish tartibi faqat bir marta yoziladi.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: mos ravishda tizim soati (standart yoki belgilangan g'ildirak qadami), boshqaruvchi o'z soati yoki istalgan soat asosida quriladi; `new` va `with_tick_ns` faqat `std` ostida mavjud.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: boshqaruvchi, yadro konteksti, aylanish uyg'onish tutqichini olish, kontekstga kirish yoki ushbu yadro `CoreState` uyqu chekara boshqaruvi olish.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: standart guruhda yoki belgilangan `SchedGroup` da vazifa hosil qilish hamda navbat guruhining ulushini belgilash yoki o'qish.
- `spawn_blocking`, `set_blocking_cfg`: to'sib qoladigan yopiq funksiya topshirish va pool yaratilishidan oldin uning sozlamasini belgilash; ikkalasi faqat `std` ostida mavjud.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: so'rov budjetini o'rnatish yoki o'qish; `PollBudget` hamkorlik vazifalari budjeti va foydalanuvchi holatidagi band so'rov budjetiga bo'linadi. `from_mode` `PollMode::BusyPoll`ni `MAX_BUSY_POLL_US` (50 µs) dan oshmaydigan aylanish oynasiga aylantiradi, qolgan kutish strategiyalari uzilish budjetini saqlaydi; `set_backoff_from_profile` apparat profildagi aylanish va navbatni bo'shatish chuqurligini global chekinish sozlamasiga yozadi.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: 1 Hz qaytarib olish iligini yoki to'sib qolish kutuvi qaytishidan so'ng ishga tushadigan uyg'onish qayta chaqirishini qo'shish yoki olib tashlash.
- `set_ui_wake`, `clear_ui_wake`: `UiWakeBridge`ni o'rnatish yoki olib tashlash; masofaviy uyg'onishda mezbon UI voqea aylanishini birlashtirib ishga tushirish va har bir `poll_step` boshida chekara qulflarni avtomatik qayta o'rnatish.
- `block_on`: ildiz future haydash. Har davrda avval yadro oralari chekka tozalaydi, vaqt gʻilmini va qayta tiklash zarbini siljitadi, bir martalik hamkorlik byudjetini bajaradi; yadro tezkor yoʻli mahalliy navbat, kutishdagi chekka yoki ildiz oʻygʻitishda ish borligini koʻrib, keyingi davrga toʻgʻridan-toʻgʻri kiradi, uchala boʻsh boʻlsa kutadi. Taymersiz va haydovchi `has_dirty_reclaim()` yolgʻon boʻlsa `None` uzluksiz bloklovchi boʻlib beriladi, aks holda eng yaqin muddatga chegaralanuvchi kutish. Mahalliy boʻsh navbat tekshiruvi faqat uzunlik hisoblagichini oʻqiydi, tayyor halqani skanirlamaydi. Vaqt gʻilmining muddati, qayta tiklash qoʻshuvchisi yoʻq va haydovchi toza boʻlgan davr soat oʻqishdan oʻtadi; oʻqim oxirgi siljitish nuqtasida qoladi; shundan soʻng oʻrnatilgan nisbiy muddat va davr zarblari avval soat oʻqimini yangilaydi, keyin mutlaq vaqtga tahlil qiladi. Oʻz haydovchi future ichida qayta kirish toʻgʻridan-toʻgʻri xato beradi.
- `poll_step`: mahalliy budjet doirasida bir qadamni to'sib qolmas holda ilgari surish; I/O yig'ishda qat'iy `Duration::ZERO` dan foydalanib, chaqiruvchi oqimni to'sib qolmaydi. Mezbon UI voqea aylanishiga keyingi navbatni rejalashtirish uchun `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` qaytaradi.
- `Clock` va `LocalSpawn` ni amalga oshiradi; destruktor qat'iy tartib bilan signallarni yopadi, vazifalarni bekor qiladi, ishchi iplarni kutib birlashtiradi va drayverni bo'shatadi.

`SystemClock` `Instant` ni boshlangʻich nuqta qilib oladi; oʻqimi monoton nanosekund, tizim uxlash vaqtini chiqaradi; faqat `std` ostida mavjud. Yalqin mashinada chaqiruvchi `with_clock` orqali oʻz `Clock` ini oʻtkazadi.

### Yadro konteksti va vazifalar

`CoreContext` tayyor navbatni, faol vazifalar jadvalini, taymer g'ildiragini, yadrolararo chipta kiruvchi qutisini va bloklash hovuzini saqlaydi.

- `new`, `with_now_ns`: noldan yoki berilgan ko'rsatkichdan yaratadi.
- `enter`: `CoreGuard` destruksiya bo'lguncha kontekstda qolish; `spawn` va `spawn_in` standart guruhda yoki belgilangan guruhda vazifa hosil qilish; `set_group_share` va `group_share` guruh ulushini o'qish yoki yozish.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir tur hamkorlik byudjetini bajaradi, bo'sh holatgacha ishlaydi yoki faqat masofaviy chiptalarni qayta ishlaydi.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: vaqt chizig'ini ilgari surish va so'rash; `next_deadline_ns` har bir ulash, bekor qilish va ilgari surishda yangilanadigan keshlangan qiymatni o'qiydi, so'rovning o'zi esa vaqt g'ildiragidan foydalanmaydi.
- `next_slab_reclaim_ns`: vazifa yutqichlari bo'shagach qaytarib olinadigan keyingi 1 Hz zarbasi; faqat keshlangan blok mavjud bo'lgandagina qaytariladi. Qiymat `u64::MAX` ga yetgan va yana bir zarba qo'shilganda toshib ketadigan taqdirda `None` qaytariladi.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` faqat `std` ostida mavjud.

Tayyorlik navbati `CoreContext::drive_budget` va `has_queued` orqali boshqariladi; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` va `clear` crate ichidagi joylashuv tafsilotlaridir. `drive_budget` `DriveStat { polled, has_more }` ni qaytaradi. `COOP_BUDGET` oshkor hamkorlik budjeti; halqa sig‘imi, LIFO orqali ketma-ket olish chegarasi va o‘zgarmas shakl doimiyliklari crate ichidagi joylashuv doimiyliklari bo‘lib, tashqi tomondan nomlanmaydi.

- Erkin kirish nuqtalari: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` hozirgi kirilgan kontekstga vazifalarni yuborish hamda guruh vaznini so'rash yoki sozlash uchun mo'ljallangan.
- Hamkorlik asosida navbatni bo‘shatish va olib qo‘yish: `yield_now` `YieldNow` ni qaytarib, bir marta navbatni bo‘shatadi va qayta tartiblashni FIFO tomoniga topshiradi; `maybe_yield` `MaybeYield` ni qaytarib, faqat vaqt segmenti tugagandagina navbatni bo‘shatadi; `need_preempt`, `preempt_slice_ns` va `set_preempt_slice_ns` har bir yadro uchun hamkorlik asosidagi vaqt segmentini o‘qiydi va sozlaydi (standart qiymat — `DEFAULT_PREEMPT_SLICE_NS`).
- Og‘irlikli jadallash guruhlari: `SchedGroup` (`DEFAULT`, `from_raw`, `as_u8`, `index` maydonlarini o‘z ichiga oladi) guruh raqamini belgilaydi; uning yuqori chegarasi — `MAX_SCHED_GROUP`, standart og‘irligi esa — `DEFAULT_SHARE`.
- Noldan ajratishsiz kombinatorlar: `join`, `try_join`, `select` va `Either` chaqiruvchi dastakida o‘zgarmaydigan sonli operandlar bilan parallel so‘rov yoki poygani amalga oshiradi.
- Vazifa identifikatorlari: `RawTask` vazifa darajasidagi jadallash, bekor qilish, uyg‘otish va ulanish imkonlarini taqdim etadi; `TaskSched` vazifa bilan birga yuritiladigan jadallash shartnomasi, `TaskHdr` esa o‘zgarmaydigan 56 baytli vazifa boshidir; `current_owner_id` joriy o‘zishaning egasi identifikatorini qaytaradi.

`JoinHandle<T>` ni kutayotgan uchrashuv vazifasi yakunlanish xabarnomasi orqali FIFO uchiga, eng yaqin oʻygʻitish slotiga emas joylashtiriladi: yangi yakunlangan bir darajali vazifalar odatda bir xil davrda tugaydi; uchrashuv tomonini avval ishga tushirish uni yana bloklovchi holatga olib keladi. `JoinHandle<T>` `Future<Output = ExecResult<T>>` ni amalga oshiradi; `std` ostida bu alias `io::Result<T>`; yalqin mashinada tayanchga bogʻliq boʻlmagan `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` va `abort` taqdim etiladi. `JoinResultExt` natijalar ustida `exec_error`, `is_cancelled`, `is_panicked` va `unwrap_or_cancel` ni taqdim etadi, bekor qilish va panikani ajratib ishlaydi.

### Taymer

`TimerWheel` to‘rt darajali bit xaritali vaqt g‘ildiragidir; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` va `next_deadline_ns` ulash, bekor qilish, oldinga siljitish va so‘rash funksiyalarini qamrab oladi; `SLOT_CNT` va `WHEEL_SPAN` crate ichidagi joylashuv doimiyliklari, `NS_PER_TICK` esa oshkor standart kadrlash qiymatidir, `NS_PER_TICK_NZ` esa kadrlash konstruktorlari uchun ishlatiladigan uning `NonZeroU64` shaklidir; `tick_ns` va `span_ns` ish vaqtidagi kadrlashni hamda ifodalanishi mumkin bo‘lgan eng uzun vaqtni bildiradi. `WHEEL_SPAN` doimo kadrlar soni bilan hisoblanadi (2²⁴ ta), shuning uchun `span_ns = WHEEL_SPAN × tick_ns`: standart sozlama bo‘yicha 1 ms taxminan 4,7 soat, 250 µs taxminan 70 daqiqa, 125 µs esa taxminan 35 daqiqaga teng.

`sleep` va `sleep_until` xotira ajratmasdan, ichiga `TimerNode` joylashtirilgan `Sleep` ni qaytaradi; tugun birinchi so‘rov paytida joyida tashkil etiladi, shu sababli ichki future tayyor bo‘ladi. Hech qachon so‘rov qilinmaydigan `Timeout` esa faqat muddat oxirini ifodalovchi ma’lumotni yozadi va tugun yaratmaydi; `node` birinchi so‘rovdan oldin `None` ni qaytaradi. `timeout` va `timeout_at` `Timeout<F>` ni qaytarib, muddat o‘tganda `Elapsed` xabarini beradi; `interval` `Interval` ni qaytaradi, `tick` esa davriy ravishda oldinga siljib, ortda qolgan impulslarni o‘tkazib yuboradi. `Deadline` `Instant` (faqat `std`) yoki nanosekunddagi qiymatni qabul qiladi. `TimerSlot` — joyida takroran `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` va `poll_elapsed` orqali boshqariladigan qayta ishlatiladigan timer uyasi; ayni muddat oxiriga qayta o‘rnatilganda hech qanday amalni bajarmaydi.

`now_ns`, `now_ms`, `try_now_ns` va `try_now_ms` kontekstga kirilgan paytdagi monoton soatni o‘qiydi; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` va `try_set_wall_clock_us` (faqat `std`) esa sustkash kalibrlanadigan Unix devor soatini o‘qiydi va yozadi.

`register_reclaim`, `try_register_reclaim` va `unregister_reclaim` kontekstga kirilganda ishga tushiriladigan 1 Hz’li qaytarib olish g‘anchalarini boshqaradi; davri — `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` bir bosqichda ishga tushirilgan tugunlar va bajarilgan g‘anchalar sonini bildiradi. `ReclaimId` egasi kontekstini hamda avlod raqamli uyasi kalitini qayd etadi va `!Send` hisoblanadi; `ReclaimSlot` mezbon tuzilma ichida RAII orqali idempotent ro‘yxatga olish va destruktsiya paytidagi ro‘yxatdan chiqarishni boshqaradi. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` va `WakeHookId` yadroda to‘sib qo‘yish tugagach darhol bajariladigan kam resursli qaytish funksiyalarini boshqaradi.

`WeakReclaim<T>` `Rc<T>` ni zaif havolaga tushirib so'ng ro'yxatdan o'tkazadi, qaytarib olish ritmi egalning umrini uzaytirmaydi: har bir ritmda faqat bir bor kuchli havolaga o'tishga urinadi, egal qo'yib yuborilganda bekor ishga aylanadi, `is_alive` va `has_reclaim` ikkalasi ham `false` qaytaradi, bo'sh sikl shunga asosan cheksiz kutadi. `new` egalni o'raydi, `is_alive` to'g'ridan-to'g'ri jonli holatini tekshiradi.

Soat `u64::MAX` qiymatiga yetgach, keyingi impuls mavjud emas: yechib olish muddati so‘rovi `None` qaytaradi, ishga tushirish ham muddatsiz holatda qayta ishlov beriladi; sikl nol vaqt oralig‘ida aylanib qolmaydi, hook ham har davrda takroran bajarilmaydi.

### Bloklash hovuzi

Bloklovchi havuz butunlay `std` xususiyati ostida joylashgan. `BlockingPool` birinchi `spawn` da birinchi ishchi treadni yaratadi; `idle_timeout` dan ortiq boʻsh holatdagi treadlar oʻz-oʻzini yakunlaydi.

- `new(cfg)`, `with_wake(cfg, wake)`: sozlamasiga ko'ra hovuzni yaratadi, ikkinchisi sikli uyg'onish manbaini o'z ichiga oladi.
- `spawn`: yopiq funksiyani topshiradi va `BlockingHandle<R>` qaytaradi.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hisoblarni kuzatadi yoki hovuzni yopadi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standart yuqori chegarasi `DEFAULT_MAX_THREAD`, standart befaoliyat muddati esa `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` — har bir ishchi o‘zakning birinchi vazifasidan oldin bir marta bajariladigan hooki, standartda hech narsa qilmaydi; platforma undan energiya samarali yadro bog‘lanishini yoki fon QoSini sozlash uchun foydalanishi mumkin.
- `BlockingHandle` `Future<Output = io::Result<R>>` ni amalga oshiradi, `is_finished`, `cancel` va `abort` ni taqdim etadi, tutqichni tashlab yuborish vazifani bekor qiladi.
- `spawn_blocking`, `try_spawn_blocking` va `worker_stack_byte`: yopilishni hozirgi kirilayotgan kontekstga yuboradi yoki ishchi o‘zak dastgohining pastki chegarasini hisoblaydi (kamida 8 MiB, `RUST_MIN_STACK` talabiga javoban).

### Yadrolararo uyg'otish va xatolar

- `WakeDrainQueue` va `WakeReturn`: `WakeDrainQueue` egasi o‘zak tomonidagi chipta qabul qutisi, `set_remote_wake` esa sikllik uyg‘otish manbasini o‘rnatadi; `WakeReturn` — masofadagi o‘zakka topshiriladigan ishlab chiqaruvchi tutqichi. Yadrolararo chiptalar to‘g‘ridan-to‘g‘ri vazifa yozuvining qabul qutisi ko‘rsatkichiga tushadi, hech qanday ro‘yxatdan o‘tmaydi va qulf bilan ta’minlanmaydi; qabul qutisi avlodlar bo‘yicha qayta ishlatiladi, avlodlari mos kelmaydigan chiptalar yuboruvchiga o‘z holatida qaytariladi, kontekst yo‘q qilinganda esa jarayon ichidagi qayta ishlash omboriga qaytadi.
- `CoreState` va `TaskWakeRef`: `CoreState` o‘zaklararo uxlab qolish chegarasidagi darvozani boshqarishni o‘rab oladi hamda `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` va `CORE_PENDING` holat konstantalarini taqdim etadi; `TaskWakeRef` — 8 baytli, atomik bo‘lmagan to‘g‘ridan-to‘g‘ri uyg‘otish tutqichi, egasi o‘zakda tuziladi, uyg‘otish va ozod qilish ham atomik bo‘lmagan holda amalga oshiriladi.
- `UiWakeBridge`: platformaning `UiWakeAdapter` atrofidagi o‘zaklararo uyg‘otish signallarini birlashtiradi, `new`, `adapter`, `is_armed` va `rearm_latch` funksiyalarini taqdim etadi.
- `BareCoreTlsSlot` va `register_bare_tls_hook`: faqat `not(feature = "std")` holatida taqdim etiladi, yalang‘och mashina platformalari uchun har bir yadroga statik slot va qaytish funksiyasini e’lon qilishda ishlatiladi.
- `ExecError`：topshiriq bekor qilinishi, topshiriq panikasi, ijrochi yetishmasligi va ijrochi yopilganini farqlaydi; `std` muhitida `std::io::Error` ga, yalang‘och apparatda esa `hio_trait::IoError` ga o‘giriladi, aniq sabab esa asl tizim kodi maydoniga kodlanadi, shu sababli `JoinResultExt` ham bekor qilinish bilan panikani farqlay oladi. `TaskWakeRef` 8 baytli nol atomik tutqichni, `TaskHdr` esa 56 baytli hajmini saqlab qoladi; ikkalasining hajmi kompilyatsiya vaqtidagi `assert_size!` orqali qat’iy belgilangan.

## Samaradorlik baholash tafsilotlari

${ ./bench/detail.md }
