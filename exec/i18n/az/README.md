# hio_exec

hio-nun tək çəkrəli planlayıcı nüvəsi. Bir əməliyyat sistemi xətti bir icra çəkrəsini münhasırən saxlayır; tapşırıqlar, hazırlıq növbəsi, zaman təkəri və bloklanma havuzu həmin xəttə məxsusdur. Planlayıcının isti yolunda qəfəs qoyulmur, atomik əmr də verilmir.

O yuxarı qata üç xidmət təqdim edir: vəzifə yaratmaq və oyatmaq, məhdudiyyət vaxtına görə vəzifəni oyatmaq, bloklanmış çağırışları nüvə xarici iş parçacığına ötmək. Tamamlanma hadisələri çağıran tərəfin sürücüsü tərəfindən göndərilir, ona görə də eyni kernel həm həqiqi platforma sürücüləri üzərində, həm də saf yaddaşda deterministik test arx planında işləyə bilər.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Yerdəllənmiş istinad sayğacı: 56 bayt vəzifə başlığı malik iş parçacığında adi sayğacdan istifadə edir; yalnız nüvələr arası klonlanmış oyatıcılar uzaq sayğacdan keçir, lokal oyatma, klonlama və azad etmə adi oxuma-yazmadır.
- Səhifəli tapşırıq yuvası: 128-dən 2048 bayta qədər beş dərəcəli ölçü sinfləri 16 bayt hizalama ilə 16 KiB səhifələrindən kəsilir, hər çəkrə üçün boş blokların keşi saxlanılır; törəmə və tamamlanma isti yolunda atomik əmr verilmir, ünvan tapşırığın ömür müddətində dəyişmir; səhifə blokları tamamilə qaytarıldıqda səhifə birbaşa global təyinatçıya verilir, ardıcıl bir 1 Hz tempi istifadə olunmayan ölçü sinfinin keş blokları da səhifəyə geri yazılır, beləliklə boş çəkrələr yaddaşı uzun müddət tutmur. Hizalama tələbi 16 baytdan böyük olan future müstəqil yığın təyinatına geriyə dönüş edir.
- Sıfır atomik kök oyanış: `block_on` kök future-unun oyanıdıcısı istinad sayacını və oyanış bayrağını malik xəttin adətə vahidinə qoyur; lokal oyanış, klonlama və azad etmə heç atomik əmr vermir. Yalnız başqa xəttə klonlanmış oyanıdıcı güclü istinada yüksəldilir və atomik sahə vasitəsilə dövrə siqnal göndərilir. Çəkrələr arası oyanış qəfəsiz qancıq yuvası vasitəsilə göndərilir, hər oyanış üçün qəfəs artıq qoyulmur; bağlanma siqnalı zamanı əvvəlcə getirməkdə olan çəkrələr arası siqnalın bitməsi gözlənilir, sonra hələ mövcud olan lokal istinadlar güclü istinad sayacına çevrilir, geciken oyanıdıcı onu sonuncu azad edən xətt tərəfindən yığılır.
- Tək keçid dövrü: icraçı hər növbədə cəmi bir dəfə kontekstə girir; oyanış biletləri, zaman irəliçatması və tapşırıq sürücüsü eyni giriş vəziyyətindən istifadə edir. Zamanlayıcısız növbə 64 növbə tempi ilə tənbəl nümunə alaraq saati geri qaytarır; boşda və ya tam lokal dövr artıq hər növbədə saatı çağırmır.
- Uzaq oyanışa uyğunlaşan fırlanma: yalnız həqiqətən çəkrələr arası axan biletlər və ya kök future-un uzaq oyanış müşahidə etdiyi hallarda dayanma büdcəsi `SHORT_SPIN_CNT`-ə sıfırlanır; hər fırlanma iş gözləməzsə yarısı qədər azalır. Tam tək çəkrə I/O dövrü buna görə kernel gözləməsindən əvvəl sıfır fırlanma edir; uzaq istehsalçı partlaması zamanı isə dərhal ardınca növbəti oyanışı tutur.
- Tapşırıq istinad saxlamır: çəkrə konteksti vasitəsilə törədilən tapşırıq yalnız kontekst nömrəsini, giriş qutusu göstəricisini və nəsil işarəsini qeydə alır; yaradılış və azad etmə hər birində bir istinad sayacı azalır. Çəkrələr arası bilet birbaşa həmin giriş qutusuna düşür, global qeydiyyat artıq skanlanmır. Giriş qutusu nəsil üzrə yenidən istifadə olunur, qadcılmış biletlər göndərənlərə qaytarılır, buna görə geciken oyanıdıcı yeni kontekstə yazılmır.
- Sıfır ayırmalı hazırlıq növbəsi: 2 KB sabit halqa birincili yaddaşda daimi saxlanılır; əlavə olaraq son oyatma yeri və vəzifə başlığı sahələrini təkrar istifadə edən invaziv taşma zənciri var, zirvə keçdikdən sonra növbə sabit işğala qayıtır.
- Sabit vaxtlı zamanlama: dörd səviyyəli, 64 yuvalı bit xəritəli zaman çarxı cəmi 4 KB yer tutur; növbəti bitiş vaxtı bit xəritəsinin fırladılması və axırdakı sıfırların sayılması ilə bir dəfə hesablanır, boş yuvaların hamısı keçilir; ayrıca yerində yenidən quraşdırıla və ləğv edilə bilən müstəqil `TimerSlot` da təqdim olunur. `with_tick_ns` zaman qədəmini 250 µs və ya 500 µs-ə dəyişə bilər; dörd səviyyəli 64 yuvalı quruluş və 4 KB tutum dəyişməz qalır, tam dövrün ifadə edə biləcəyi müddət isə qədəmə uyğun qısaldılır. Alt qədəm bitiş vaxtları dəqiq nanosekund sürətli yolundan keçir; müddəti bitməyibsə siyahı dəyişməz saxlanılır, səviyyələr arası keçid zamanı isə bitmiş bütün siyahı toplu şəkildə yenidən paylanır və eyni yuvadakı elementlərin FIFO sırası qorunur. Toplu ləğv yalnız cari ən kiçik element çıxarıldıqdan sonra bir dəfə yenidən hesablama aparır, hər birini ayrıca yenidən yoxlama ehtiyacını aradan qaldırır.
- Gecikdirilmiş divar saatı və oyandırmadan sonrakı qarmaqlar: `now_ns` / `now_ms` hər dövr ərzində icraçının keşlədiyi monoton saatı oxuyur; `wall_clock_us` / `wall_clock_ms` isə yüksək tezlikli `clock_gettime` sistem çağırışlarından qaçmaq üçün gecikdirilmiş kalibrləmədən istifadə edir; `register_wake_hook` əlaqələndirici havuzlarının və ya vəziyyət maşınlarının nəsillər üzrə nüvədən oyandırmadan qayıtdıqdan sonra aşağı xərcli geri çağırışlar qeydiyyatdan keçirməsinə imkan verir.
- Çəkili qruplaşdırılmış planlaşdırma: köməkçi planlaşdırma qrupları ən kiçik miqyaslandırılmış virtual icra vaxtına görə seçim edir; payların çevrilməsi əvvəlcədən hesablanmış sabit nöqtəli tərs qiymətlərdən istifadə etməklə həyata keçirilir və hesablama üçün yalnız bir vurma-toplama əməliyyatı ilə bir sağa sürüşdürmə kifayətdir, tam ədəd bölməsinə ehtiyac qalmır; hər sorğuda divar saatı fərqinə görə hesablama aparılır, tək hesablamanın yuxarı həddi isə əməkdaşlıq dilimlənməsidir; nüvə treddinin əməliyyat sistemi tərəfindən ələ keçirildiyi vaxt ələ keçirilmiş qrupa daxil edilmir; `poll` daxilindəki real bloklaşma da yalnız bir dilim kimi hesablanır, çünki belə halda nüvə tamamilə tək istifadə olunur və bloklaşmış tapşırıqlar bloklaşma havuzuna verilməlidir; köməkçi qruplardan heç vaxt istifadə etməyən nüvələr boşalma sıfırlamalarını tamamilə keçir.
- Boş yaddaşın geri qaytarılması: 1 Hz geri qaytarma qancığı dövr irəliçatması ilə gedir; yuva cədvəli, bufer havuzu və ya sürücü bu vasitə ilə boş fiziki yaddaşı qaytara bilər, ixtisaslaşmış zaman tapşırığı tələb olunmur. Qancıq nəsil işarəli sıx yuva cədvəlində saxlanılır; ləğv və canlılıq yoxlaması sabit müddətdə olur, tempi sürətli şəkli eyni buferdən istifadə edir, sabit iş rejimində artıq təyin olunmur. Tapşırıq yuvası cədvəlindəki boş ölçü sinfi də bu tempiyə asılıdır və yalnız həqiqətən keş blokları olduqda növbəti geri qaytarma vaxtı dayanma həddinə daxil edilir.
- Tənbəl başlanğıc bloklanma havuzu: cəmi ilk bloklanma tapşırığı iş xətini yaradır; boşda möhut keçdikdə xətt öz-özünə çıxır, bloklanma qabiliyyətindən istifadə etməyən çəkrə xətt qatı qalmır. Nəticə qəfəsiz tək qiymət kanalı vasitəsilə qaytarılır; gözləyən sorğu zamanı qəfəs qoyulmur, ləğv və havuzun bağlanması aydın xətaya çevrilir.
- Sıralı bağlanma: icracı əvvəlcə kök oyatmanı bağlayır, sonra aktiv vəzifələri ləğv edir, zaman təkərini təmizləyir, iş iş parçacıklarını birləşdirir, sonda isə sürücünü azad edir; gecikmiş oyatmalar yalnız bağlanmış siqnalı hədəfləyir.
- `no_std` + `alloc` ikili yolu: standart `std` xüsusiyyəti sistem saati, bloklanma xətt havuzu və standart kitabxana xəta çevrilməsini təmin edir; standart xüsusiyyət bağlandıqda planlayıcı nüvə, zaman təkəri və bilet giriş qutusu tam kompilyasiya olunur, lokal vəziyyət bir bənzər yuva interfeysi ilə daşınır; səkkiz platformada `register_bare_tls_hook` vasitəsilə "cari çəkrə nömrəsi + hər çəkrə üçün yuva göstəricisi" geri çağırışı qeydə ala bilər, qeydə alınmadıqda çəkrə 0-in daxili statik yuvasına geriyə dönüş edilir.

## Fayl düzülüşü

- `src/lib.rs`: paket səviyyəli ümumi baxış və açıq interfeyslərin ixracı.
- `src/task/`: tapşırıq başlıqları, ofsetli istinad sayı, vəziyyət maşınları və ilkin tapşırıq tutacaqları.
- `src/slab.rs`: nüvə başına ölçü sinfi üzrə tapşırıq yuvaları keşi, 16 KiB səhifə blokları və səhifə səviyyəli geri qaytarma.
- `src/tls.rs`: nüvəyəməxsus vəziyyətlər üçün vahid yuvalar, ev sahibi treddlərinə məxsus yuvalar və çılpaq maşın yuvaları üçün geri çağırışlar.
- `src/cold_mutex.rs`: soyuq yollar üçün qarşılıqlı istisna: ev sahibi `Mutex` və ya çılpaq maşın üçün bir baytlıq öz-özünə fırlanma kilidi.
- `src/portable.rs`: panikanın yığılması, istinad sayının daşması zamanı dayandırma və geri çəkilmə.
- `src/waker.rs`: iki yollu oyandırma cədvəli, ödünclənmiş oyandırıcılar və nüvələrarası biletlər üçün qəbuletmə qutuları.
- `src/queue/`: hazır dairəvi sıra, daşma siyahıları, əməkdaşlıq büdcəsi və nüvə kontekstləri.
- `src/sched/`: zaman dilimləri əsasında əməkdaşlıq, qəsdən fasiləvermə və çəkili ədalətli gözləmə növbələri (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: zaman çarxı, yuxu və vaxt bitimi primitivləri, dövri zamanlayıcı, yerində yenidən quraşdırıla bilən `TimerSlot`, 1 Hz geriçatdırma qarmağı (`ReclaimSlot`) və oyandıqdan sonra işə salınan qarmaq.
- `src/blocking.rs`: tələb üzrə yaradılan və boşaldıqda bağlanan bloklaşdırılmış tredd havuzu (yalnız `std`).
- `src/blocking_job.rs`: bloklayan tapşırıqların tip silinmə vahidi, nəticə üçün bir dəyər yuvası və `BlockingHandle` (yalnız `std`).
- `src/stack.rs`: iş axını yığmasının alt həddinin hesablanması (`worker_stack_byte`, yalnız `std`).
- `src/exec/`: icraçılar dövrü, sistem saatı və bağlanma ardıcıllığı.
- `src/step.rs`: ev sahibi hadisələr dövrünə yönəlmiş bloklayıcı olmayan addım sürücüsü körpüsü (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: üç vəziyyətli nüvə yuxusu üçün kənar qapılamalı `CoreState` və sıfır atomik birbaşa oyandırma tutacağı `TaskWakeRef`.
- `src/ui_wake.rs`: axınlararası kənar birləşdirməli ev sahibi UI oyandırma körpüsü `UiWakeBridge`.
- `src/join.rs`: tapşırıq birləşdirmə tutacaqları və nəticələrin genişləndirilməsi.
- `src/comb.rs`: sıfır ayırma ilə `join`, `try_join`, `select` və `Either`.
- `src/error.rs`: tapşırıq uğursuzluğunun səbəbləri.
- `examples/exec_loop.rs`: tam nümunə: törəmə tapşırıqlar, geri çəkilmə, zamanlama, bloklaşdırma və bağlanma zamanı təmizləmə.

## İstifadə və interfeys

```rust
//! Deterministik mock arxa tərəfdə bir `Executor`-u idarəetmə: tapşırıq törətmə,
//! koordinasiya ilə imtina, sleep, interval və timeout gözləmə, bloklanma qapanması yükləmə,
//! 1 Hz geri qaytarma qancığı asılma və icracının parçalanması zamanı
//! fon tapşırıq ləğv olunduğunun nümunəsi.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Alınan geri qaytarma tempi sayını say.
struct TickHook {
  /// Alınan tempi sayı.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Onu saxlayan future atıldıqda bir bayrağı qoy.
struct DropProbe {
  /// Əsas xətt ilə ortaq bayraq.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nümayiş etdirilən yığılan qiymət.
struct Summary {
  /// Törənilmiş tapşırığın çıxışı, `JoinResultExt` ilə oxunur.
  joined: u32,
  /// Sərbəst girişdən törəndiyi tapşırığın çıxışı.
  nested: u32,
  /// Yüklənmiş bloklanma qapanmasının çıxışı.
  offloaded: u32,
  /// Kök future yuxu müddətində alınan geri qaytarma tempi sayı.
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
    // Törənilmiş tapşırıq qiymət çıxarmadan əvvəl üç dəfə imtina edir.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Sərbəst giriş bu xəttin girdiyi kontekstə işarə edir.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloklanma qapanması çəkrə xaricində icra olunur, nəticəni dövr vasitəsilə qaytarar.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Hər dövrdə bir tempi, eyni 4 KB zaman təkəri tərəfindən təmin olunur.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Daxili sleep son addım vaxtını keçdiyi üçün yarışıq əvvəlcə möhut olur.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Ləğv olunmuş tapşırıq qiymət deyil, ləğvi məlumat verir.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulyasiya saati bir aralığı keçdikdə 1 Hz qancığı tetiklənir.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fon tapşırığı burada dayanır; icraçı atılsa onu ləğv edər.
    // Probe future tərəfindən tutulur, buna görə sorğulanmamış tapşırıq onu yenə də atar.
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

Tam nümayiş üçün `examples/exec_loop.rs` faylına baxın, deterministik test arx planında işlədir.

## Interfeys

### İcraçı

`Executor<D, C = SystemClock>` `std` altında sistem saatına standart olaraq bağlanır və bir nüvə kontekstini bir sürücü ilə birləşdirir; qabıqsız `not(feature = "std")` halında sistem saatı olmadığından `Executor<D, C>` üçün saat tipi mütləq açıq göstərilməlidir. Bir ümumi reallaşdırma hər iki quruluşu eyni anda dəstəkləyir, dövr və bağlanma ardıcıllığı isə yalnız bir dəfə yazılır.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: müvafiq olaraq sistem saatı (standart və ya göstərilən dövr ölçüsü), sürücünün öz saatı və ya istənilən saat əsasında konstruksiyalar; `new` və `with_tick_ns` yalnız `std` altında mövcuddur.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: sürücünü, nüvə kontekstini, dövr oyandırma tutacağını əldə etmək, kontekstə daxil olmaq və ya həmin nüvənin `CoreState` yuxu kənarı qapılamasını əldə etmək.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: standart qrupda və ya göstərilən `SchedGroup` daxilində tapşırıq törətmək, eləcə də planlaşdırma qrupunun payını təyin etmək və ya oxumaq.
- `spawn_blocking`, `set_blocking_cfg`: bloklayan qapanmanı göndərmək və hovuz yaradılmamışdan əvvəl onun konfiqurasiyasını təyin etmək; hər ikisi yalnız `std` altında mövcuddur.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: sorğu büdcəsini quraşdırmaq və ya oxumaq; `PollBudget` əməkdaşlıq tapşırığı büdcəsi və istifadəçi rejimi məşğul sorğu büdcəsinə bölünür. `from_mode` `PollMode::BusyPoll` rejimini `MAX_BUSY_POLL_US` (50 µs) həddini aşmayan fırlanma pəncərəsinə çevirir, qalan gözləmə strategiyaları isə kəsilmə büdcəsini qoruyur; `set_backoff_from_profile` aparat profilləşdirməsindən alınan fırlanma və növbə vermə dərinliyini ümumi geriçəkilmə konfiqurasiyasına yazır.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: 1 Hz geriçatdırma qarmağını və ya bloklayan gözləmə bitdikdən sonra işə salınan oyandırma geri çağırmasını əlavə etmək və ya silmək.
- `set_ui_wake`, `clear_ui_wake`: `UiWakeBridge` quraşdırmaq və ya sökmək; uzaqdan oyandırma zamanı ev sahibi UI hadisələr dövrünü işə salmaq və hər `poll_step` başlayanda kənar kilidlərini avtomatik yenidən quraşdırmaq.
- `block_on`: kök future-u idarəetmə. Hər növbədə əvvəlcə çəkrələr arası biletlər təmizlənir, zaman təkəri və geri qaytarma tempi irəliçatdırılır, bir koordinasiya büdcəsi icra olunur; tək çəkrə sürətli yolunda lokal növbədə, emal gözləyən biletlərdə və ya kök oyanışda hələ iş olduqda birbaşa növbəti növbəyə keçilir, yalnız üçü də boş olduqda gözləmə edilir. Zamanlamasız və sürücünün `has_dirty_reclaim()` yalandır halda `None` ötürülüb sonsuz bloklanma edilir, əks halda ən yaxın son addım vaxtı ilə məhdud gözləmə edilir. Lokal boş növbə yoxlaması yalnız uzunluq sayacını oxuyur, hazırlıq halqasını skanlamır. Zaman təkərində son addım yox, geri qaytarma qancığı yox və sürücü çirkli deyilsə növbə saatı oxumağı atlayır; oxunma son irəliçatma mövqeyində dayanır. Bundan sonra asılmış nisbi son addım vaxtları və dövr tempi əvvəlcə saatla həmin oxunmanı yeniləyir, sonra mütləq vaxta təhlil edir. Öz sürücüləndiyi future daxilində yenidən giriş birbaşa xəta verir.
- `poll_step`: yerli büdcə çərçivəsində bir dövrü bloklayıcı olmadan irəlilətmək; I/O-nu toplamaq üçün mütləq `Duration::ZERO` istifadə olunur və çağırış axını bloklanmır. Nəticə kimi `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` qaytarılır ki, ev sahibi UI hadisələr dövrü növbəti planlaşdırmaya hazırlaşsın.
- `Clock` və `LocalSpawn` tədbiq olunur; məhv etmə sabit ardıcıllıqla siqnalı bağlayır, vəzifələri ləğv edir, iş iş parçacıklarını birləşdirir və sürücünü azad edir.

`SystemClock` `Instant`-ı orijin kimi götürür; oxunma monoton nanosekunddur, sistem yuxu müddəti istisna olunur; yalnız `std` altında təklif olunur. Səkkizdə çağıran tərəf `with_clock` vasitəsilə öz `Clock`-unu ötürür.

### Nüvə konteksti və vəzifələr

`CoreContext` hazırlıq növbəsini, aktiv vəzifə cədvəlini, zaman təkərini, nüvələr arası bilet poçt qutusunu və bloklama hövüzünü saxlayır.

- `new`, `with_now_ns`: sıfırdan və ya verilmiş oxunmadan yaratmaq.
- `enter`: `CoreGuard` destruktora qədər kontekstə daxil olmaq; `spawn` və `spawn_in` standart qrupda və ya göstərilən qrupda tapşırıq törədir; `set_group_share` və `group_share` qrup payını oxuyub yazır.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir əməkdaşlıq büdcəsi icra etmək, boş qədər işlətmək və ya yalnız uzaq biletləri emal etmək.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: zaman xəttini irəlilətmək və sorğulamaq; `next_deadline_ns` hər qoşma, ləğv və irəliləmə zamanı yenilənən önbellek dəyərini oxuyur, özü isə zaman çarxından istifadə etmir.
- `next_slab_reclaim_ns`: tapşırıq yuvalarının boşaldılması zamanı növbəti 1 Hz dövrü; yalnız önbellek blokları mövcud olduqda qaytarılır. Dəyər `u64::MAX` həddinə çatdıqdan sonra bir dövr əlavə edildikdə daşma baş verir və `None` qaytarılır.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` yalnız `std` altında mövcuddur.

Hazır gözləmə sırası `CoreContext::drive_budget` və `has_queued` tərəfindən idarə olunur; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` və `clear` kret daxilindəki yerləşdirmə təfərrüatlarıdır. `drive_budget` `DriveStat { polled, has_more }` qaytarır. `COOP_BUDGET` açıq əməkdaşlıq büdcəsidir; dairəvi tutum, LIFO ardıcıl çıxarma həddi və sabit formalı parametrlər kret daxilindəki yerləşdirmə sabitləridir və xaricdən adlandırılmır.

- azad giriş nöqtələri: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` — hazırda daxil olunan kontekst üzrə tapşırıq göndərmək, eləcə də qrup çəkisini sorğulamaq və ya dəyişdirmək üçün.
- Əməkdaşlıq əsasında növbə vermə və qabağa keçmə: `yield_now` `YieldNow` qaytararaq bir dəfə növbə verir və yenidən sıralamayı FIFO tərəfinə həvalə edir; `maybe_yield` `MaybeYield` qaytararaq yalnız zaman dilimi tükəndikdə növbə verir; `need_preempt`, `preempt_slice_ns` və `set_preempt_slice_ns` hər nüvə üçün əməkdaşlıq zaman dilimini oxuyur və konfiqurasiya edir (varsayılan `DEFAULT_PREEMPT_SLICE_NS`).
- Çəkiləndirilmiş planlaşdırma qrupu: `SchedGroup` (`DEFAULT`, `from_raw`, `as_u8` və `index` üzvləri ilə) qrup nömrəsini göstərir; maksimum dəyər `MAX_SCHED_GROUP`-dur, varsayılan çəki isə `DEFAULT_SHARE`-dir.
- Sıfır ayırma kombinatorları: `join`, `try_join`, `select` və `Either` çağırışçı yığında sabit əməliyyat sayı ilə paralel sorğu və ya yarışı həyata keçirir.
- Tapşırıq tutacaqları: `RawTask` tapşırıq səviyyəsində planlaşdırma, ləğv, oyanıtma və əlaqələndirmə imkanı təmin edir; `TaskSched` tapşırığın daşıdığı planlaşdırıcı müqaviləsidir; `TaskHdr` sabit 56 baytlıq tapşırıq başlığıdır; `current_owner_id` cari axının sahib identifikatorunu qaytarır.

`JoinHandle<T>` gözləyən birləşmə tapşırığı tamamlanma siqnalına görə son oyanış yuvasına deyil, FIFO tərəfə qoyulur: təzə tamamlanmış tapşırığın həmkarları adətən eyni növbədə bitəcək, birləşməni əvvəlcə icra etmək onu yenidən bloklamağa gətirib çıxarar. `JoinHandle<T>` `Future<Output = ExecResult<T>>` implementasiya edir; `std` altında bu alias `io::Result<T>`-dur, səkkizdə isə təyinatsız `hio_trait::IoResult<T>`-dur; `is_finished`, `cancel`, `detach` və `abort` təqdim olunur. `JoinResultExt` nəticə üzərində `exec_error`, `is_cancelled`, `is_panicked` və `unwrap_or_cancel` təqdim edir, beləliklə ləğv və panikanı fərqləndirməklə işlənir.

### Zamanlama

`TimerWheel` dörd səviyyəli bit xəritəli zaman çarxıdır; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` qoşma, ləğv etmə, irəlilətmə və sorğu funksiyalarını əhatə edir; `SLOT_CNT` və `WHEEL_SPAN` kret daxilindəki yerləşdirmə sabitləridir; `NS_PER_TICK` açıq standart zaman qədəmidir, `NS_PER_TICK_NZ` isə onun qədəm konstruktoru üçün istifadə olunan `NonZeroU64` formasıdır; `tick_ns` və `span_ns` iş zamanının qədəmini və ifadə edilə bilən ən uzun müddəti bildirir. `WHEEL_SPAN` həmişə zaman qədəmləri ilə sayılır (2²⁴ dövr), buna görə də `span_ns = WHEEL_SPAN × tick_ns`: standart 1 ms təxminən 4.7 saat, 250 µs təxminən 70 dəqiqə, 125 µs isə təxminən 35 dəqiqəyə uyğun gəlir.

`sleep` və `sleep_until` yaddaş ayırmadan yerləşdirilmiş `TimerNode`-lu `Sleep` qaytarır; düyün ilk sorğuda yerində ilkinləşdirilir, buna görə də daxili future artıq hazırdır. Heç vaxt sorğu aparılmayan `Timeout` yalnız bitmə vaxtını təsvir edən məlumatı yazır və düyün yaratmır; `node` ilk sorğudan əvvəl `None` qaytarır. `timeout` və `timeout_at` `Timeout<F>` qaytarır və zaman aşımı zamanı `Elapsed` hesabatı verir; `interval` `Interval` qaytarır, `tick` isə dövrlərlə irəliləyərək yığılmış zərbələri atlayır. `Deadline` `Instant` (yalnız `std`) və ya nanosaniyə ölçüsünü qəbul edir. `TimerSlot` yerində dəfələrlə `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` və `poll_elapsed` edilə bilən, yenidən istifadə oluna bilən zamanlayıcı yuvasıdır; eyni bitmə vaxtına yenidən quraşdırılması heç bir əməliyyat etmir.

`now_ns`, `now_ms`, `try_now_ns` və `try_now_ms` kontekstə daxilolma anındakı monoton saatı oxuyur; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` və `try_set_wall_clock_us` (yalnız `std`) gecikməli şəkildə kalibrlənmiş Unix divar saatını oxuyur və yazır.

`register_reclaim`, `try_register_reclaim` və `unregister_reclaim` kontekstə daxilolma zamanı işə salınan 1 Hz geri-alma qarmaqlarını idarə edir; dövr `RECLAIM_INTERVAL_NS`-dir. `TimerStat { fired, reclaimed }` bir irəliləyiş zamanı işə salınan düyünlərin və icra olunan qarmaqların sayını hesabat verir. `ReclaimId` sahib konteksti və nəsilləşdirilmiş yuva açarını qeyd edir və `!Send`-dir; `ReclaimSlot` ana strukturdakı RAII vasitəsilə idempotent qeydiyyatı və destruktiv ləğvi idarə edir. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` və `WakeHookId` nüvənin bloklanmadan qayıtdıqdan dərhal sonra icra olunan aşağı yükü olan geri çağırışları idarə edir.

`WeakReclaim<T>`, `Rc<T>`-ni zəif referansa endirdikdən sonra qeydiyyatdan keçir; geri qaytarma addımı sahibin ömrünü uzatmır: hər addımda yalnız bir dəfə yüksəldməyə cəhd göstərilir, sahib azad edildikdə bu, boş əməliyyata çevrilir, `is_alive` və `has_reclaim` hər ikisi `false` qaytarır, boş döngü buna əsasən sərhədsiz dayanır. `new` sahibini qəfəsə alır, `is_alive` birbaşa canlılığa baxır.

Saat `u64::MAX`-a çatdıqdan sonra növbəti zərbə mövcud deyil: geri-alma bitmə vaxtı sorğusu `None` qaytarır, işə salınma da bitmə vaxtı olmayan hal kimi emal olunur; dövr sıfır zaman aşımı ilə boş gəzmir, qarmaqlar da hər turda təkrar icra edilmir.

### Bloklama hövüzü

Bloklanma havuzu tamamilə `std` xüsusiyyəti altındadır. `BlockingPool` ilk `spawn` zamanı cəmi ilk iş xətini yaradır; `idle_timeout`-dan çox boşda qalan xətt öz-özünə çıxır.

- `new(cfg)`, `with_wake(cfg, wake)`: konfiqurasiyaya əsasən hovuz yaradır, ikincisi dövrü oyaq mənbəyini əlavə edir.
- `spawn`: fənləri təqdim edib `BlockingHandle<R>` qaytarmaq.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sayğı müşahidə etmək və ya hövüzü bağlamaq.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: varsayılan maksimum `DEFAULT_MAX_THREAD`, varsayılan boşdayanma müddəti isə `DEFAULT_IDLE_TIMEOUT`-dur. `WorkerInit` hər işçi axınının ilk tapşırığından əvvəl bir dəfə icra olunan qarmaqdır; varsayılan olaraq heç bir əməliyyat etmir, lakin platforma ondan enerji səmərəli nüvələrin bağlanması və ya arxa plan QoS-i təyin etmək üçün istifadə edə bilər.
- `BlockingHandle` `Future<Output = io::Result<R>>` tədbiq edir; `is_finished`, `cancel` və `abort` təqdim edir; sap atıldıqda vəzifə ləğv olunur.
- `spawn_blocking`, `try_spawn_blocking` və `worker_stack_byte`: cari kontekstə lambda göndərir və ya işçi axınının yığın alt həddini hesablayır (ən azı 8 MiB, `RUST_MIN_STACK`-a uyğun).

### Nüvələr arası oyatma və xətalar

- `WakeDrainQueue` və `WakeReturn`: `WakeDrainQueue` sahib axın tərəfindəki bilet qəbul qutusu, `set_remote_wake` isə dövrəvi oyanıtma mənbəyini quraşdırır; `WakeReturn` uzaq axına təqdim edilən istehsalçı tutacağıdır. Nüvələrarası biletlər heç bir reyestrdən keçmədən və kilidlənmədən birbaşa tapşırığın qeydindəki qəbul qutusu göstəricisinə düşür; qəbul qutusu nəsillər üzrə yenidən istifadə olunur, nəsli uyğun gəlməyən biletlər göndərən tərəfə olduğu kimi qaytarılır, kontekst məhv edildikdə isə prosesdaxili yenidən istifadə ehtiyatına qaytarılır.
- `CoreState` və `TaskWakeRef`: `CoreState` axınlararası yuxu kənarlarının keçid qapılarını birləşdirir və `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` və `CORE_PENDING` olmaqla dörd vəziyyət sabitini təqdim edir; `TaskWakeRef` 8 baytlıq, atomik əməliyyat tələb etməyən birbaşa oyanıtma tutacağıdır, sahib axında yaradılır, oyanıtma ilə sərbəst buraxılma zamanı atomik əməliyyatlar həyata keçirilmir.
- `UiWakeBridge`: platformanın `UiWakeAdapter`-i ətrafında axınlararası oyanıtma siqnallarını birləşdirir və `new`, `adapter`, `is_armed` və `rearm_latch` metodlarını təqdim edir.
- `BareCoreTlsSlot` və `register_bare_tls_hook`: yalnız `not(feature = "std")` halında təqdim olunur və yalın aparat platformalarında hər nüvə üçün statik yuvaların və geri çağırışların yayımlanması üçün istifadə olunur.
- `ExecError`：tapşırığın ləğvini, tapşırığın panikasını, icraçının olmamasını və icraçının artıq bağlanmasını bir-birindən ayırır; `std` altında `std::io::Error`-a, çılpaq aparatda isə `hio_trait::IoError`-a çevrilir və konkret səbəb ilkin sistem kodu sahəsində kodlaşdırılır, buna görə də `JoinResultExt` hələ də ləğvi panikadan ayıra bilir. `TaskWakeRef` 8 baytlıq sıfır atomik tutucunu, `TaskHdr` isə 56 baytı qoruyur; hər ikisi kompilyasiya zamanı `assert_size!` ilə sabitlənir.

## Performans qiymətləndirməsi detalları

${ ./bench/detail.md }
