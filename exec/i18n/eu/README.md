# hio_exec

hio-ren nukleozko zuzketa-nukleoa. OS-hileta batek nuklea bakarrik hartzen du; zeregina, prest-ilara, denbora-errua eta blokeo-pilak hileta horiarenak dira; zuzketa bide-beroetan sukurik ez da erabiltzen eta ordena atomikorik ez da emititzen.

Gailur-geruzari hiru gauza ematen dizkio: zereginak sortu eta piztea, muga-denborarekin zereginak piztea, eta blokeo deiak nukleo kanpoko hodeiari ematea. Betete-ekitaldiak deilearen gidariak bidaltzen ditu; beraz, nukleo berbera plataformaren gidari errealetan zein memorian soilik oinarritutako test-kate deterministikoetan funtziona dezake.

## Prestazio-evaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Kontagarri biesatua: 56 byteko zeregin-goiburua hodei jabeak kontagarri normala erabiltzen du; nukleo arteko kloka pizgarriak baino ez du kanpoko kontagarria erabiltzen; toki-pizteak, klokeak eta askatzeak irakurpen-idazketa normalak dira.
- Zeregina-txoko orrialdekatuak: 128 eta 2048 byte arteko bost tamaina-klase 16 byte-ean lerrokatuak, 16 KiB orrialdeetatik ebakita; nukleoko cacheak hutsblokeak gordetzen ditu, sortze eta osatze bide-beroetan ordena atomikorik ez da emititzen, eta helbidea zeregina bizirik dagoen bitartean ez da aldatzen; orrialde osoko bloke guztiak itzultzen direnean orrialdea zuzenean banatzaile globalari ematen zaio, eta 1 Hz erritmo batez jarraian erabiltzen ez den tamaina-klaseak cacheko blokeak orrialdera itzultzen ditu, hutsen nukleoak ez duela memoria luze gordetzen. 16 byte baino handiagoa lerrokatzea eskatzen duen future banatze independentera bueltatzen da.
- Esnatzera zero-atomikoa: `block_on` raiz-are futurearen esnatzaleak erreferentzia-zenbaketa eta esnatzera-leioa hileta-jabearen solasean gordetzen ditu; lokal-esnatzera, kloka eta askapena ez du ordena atomikorik emititzen; bestelako hiletara klokatutako esnatzaleak erreferentzia handia bilakatzen da eta eremu atomikoaren bidez zikloa jakinarazten du. Nukleoen arteko esnatzera sukurik gabeko hama baten bidez emititzen da; ez da sukurik erabiltzen esnatzera bakoitzeko; itxiera seinalean lehenbizi nukleoen arteko seinaleak bukatzea zain egoten da, eta gero gainerako erreferentzia lokalak erreferentzia handiko zenbatarako bihurtzen dira, berretxiko esnatzaleak azken askatzaileak gordetzen ditu.
- Sarrera bakarreko zikloa: exekutoreak ziklo bakoitzean testuinguru-sarrera bakarra egiten du; esnatzera-tikeak, denbora-aurrerabidea eta zeregina-gobernuak sarrera-egoera bera erabiltzen dute; tenperiadun gabe zikloa 64 ziklorako erritmoan denbora-orria atzeratuta lagintzen du, hutsen edo lokal zikloak ez du ziklo bakoitzean denbora-orria deitzeko.
- Urruti-esnatzera gidatutako biraketa egokigarria: tikeak zuzenean nukleoen artean bueltatzen direnean edo raiz-are futureak urruti-esnatzera detektatzen duenean besterik ez, geldo-presupuestoa `SHORT_SPIN_CNT`-ra berrezarri behar da; biraketa bakoitzak lana itxaron gabe gertatzen bada erdibete bihurtzen da. Nukleozko I/O ziklo puruak kernel itxaron aurretik zero-biraketa egiten du, eta urruti-ehurgailuen ustiapenean hurrengo esnatzera harrapatzen du.
- Zereginak ez du erreferentziarik gordetzen: nukleoko testuinguruz sortutako zereginak testuinguru-zenbakia, posta-ontzi-apuntaldea eta edizioa erregistratzen ditu; sortzean eta askean erreferentzia-zenbaketa bat gutxiago egiten da; nukleoen arteko tikeak zuzenean posta-ontzi horretara erortzen dira, erregistro globala eskaniatu gabe. Posta-ontzia edizioz erabilera berrizten da, adina pasatutako tikeak igileari bueltatzen zaizkio, berretxiko esnatzaleak ezin du testuinguru berrikoan idazti.
- Banatze gabeko prestutasun ilara: 2 KB finkoko erloka lehen mailako cachean iraungarria da; gainera, azken pizte-leankea bat eta zeregin-goiburuko eremuen berrerabileran oinarritutako gainditutako esteka erasokorra daude; gorakada egin ondoren ilara finko erabilerara itzultzen da.
- Denbora konstanteko temporizazioa: lau mailako 64 zaku-irudizko denbora-birak guztira 4 KB hartzen ditu; hurrengo azken data irudia biratzearen eta amaierako zeroak zenbatzearen bidez behin bakarrik kalkulatzen da, eta zaku huts guztiak saltatzen dira; gainera, bere lekuan berrarmatu eta deuseztatu daitekeen `TimerSlot` independentea eskaintzen da. `with_tick_ns`-ek eskala 250 µs-ra edo 500 µs-ra alda dezake; lau mailako 64 zaku-egitura eta 4 KB-ko erabilera aldatu gabe mantentzen dira, eta birak osoan adieraz daitekeen iraupena eskalaren arabera laburtzen da. Azpieskaleko azken datenek nanosegundoen bide azkar zehatza erabiltzen dute; iritsi aurretik, zerrenda lotua aldatu gabe uzten da, eta mailen arteko kateak aktibatzean, iritsitako zerrenda osoa multzoka berrantolatzen da, zaku bereko elementuak FIFO ordenan mantenduz. Deuseztapen multzoak balio minimoa kendu ondoren berrkalkulatu bat baino ez du egiten, banan-banan berriro eskaneatzea saihesteko.
- Harresi-orlo laztea eta esnatze-ondoko karraskailuak: `now_ns` / `now_ms`-ek biraka betetzen den exekutzaileak aldi bakoitzean biltegiratutako orlo monotonikoa irakurtzen dute; `wall_clock_us` / `wall_clock_ms`-ek kalibrazio laztea erabiltzen dute `clock_gettime` sistema-deialdi maizak saihesteko; `register_wake_hook`-ek konexio-pilei edo egoera-makinei aukera ematen die nukleoaren esnatzearen ondoko kargu arinen karraskailuak belaunaldika erregistratzeko.
- Balio-pesoko taldekako programazioa: laguntza-programazio-taldeek eskala txikieneko denbora birtualaren arabera aukeratzen dute; kuota-eraldaketarako aurrekalkulatutako finko-puntu-alderrak erabiltzen dira, eta ordainketa kalkulatzeko biderkadura-gehiketa bat eta eskuineko desplazamendu bat besterik ez dira behar, zenbaki osoen zatiketa egin gabe. Buelta bakoitzean harresi-orloaren aldea erabiliz ordaintzen da; ordainketa bakarraren goi-muga zatikuntza lankidetzazkoa da, eta nukleoaren hariak eragile sistemak irauten duen denbora ez da irauten taldean kontabilizatzen. `poll` barruko benetako blokeoak ere zatikuntza bakarra kontabilizatzen du, nukleo osoa esklusiboki duelako; blokeatutako zereginak blokeo-pilari esleitu behar zaizkio. Inoiz talde laguntzaikorik erabili ez duten nukleoei atsedeneko berrezarpena guztiz saltatzen zaie.
- Hutsen memoria berriztea: 1 Hz berrizte-hamakak zikloarekin aurreratzen da, txoko-taulak, bufferra-pilak edo gidatzaileak hutsen memoria fisikoa itzul dezakete zeregina denbora-orri berezirik gabe; hamakak edizioz dotoretako txoko-taulan gordetzen dira, deskregistroa eta biderketa konstante-denborakoak dira, erritmo-snapshotak buffer bera erabiltzen du, egonkortu den uneetan ez da banaketarik egiten; zeregina-txoko taulako huts tamaina-klaseak erritmo honekin ere lotuta daude, eta cache-blokerik bada besterik ez, hurrengo berritze-denbora geldo-muga gorenean sartzen da.
- Blokeo-pila atzeratutako abioa: lehen zeregina blokeanteak lan-hileta sortzen du, hutsen muga denboran zehar hilabeteak bere buruaz amaitzen da; blokeo-ahalmenik erabiltzen ez duen nukleoak ez du hilabete gerorik gordetzen; emaitza sukurik gabeko balio bakarreko kanalaren bidez bueltatzen da, itxarailuak ez du sukurik erabiltzen; utzketa eta pila itxera akats esplizitzen bihurtzen dira.
- Itxiera ordenukatua: exekuziorak lehen goi-pizlea itxiten du, gero zeregin aktiboak utzita, denbora-errotak garbituta, hodei laneak biltzen, eta azkenik gidaria askatzen; beraz heldutako pizteak itxita dauden seinaleak baino ez du hartzen.
- `no_std` + `alloc` bikoitzeko ibilbidea: lehenetsita `std` ezaugarriak sistema-denbora, blokeo hilabete-pila eta liburutegi estandarraren akats-bihurketa ematen ditu; lehenetsi ezaugarria itxita, zuzketa-nukleoa, denbora-errua eta tike-posta-ontziak osorik konpilatu egiten dira, egoera lokala unificado txoko-azar batek kargatzen du, zutoin plataforma eragileak `register_bare_tls_hook` erabiliz "nukleu gaurkoko zenbakia + nukleo koetako txoko-apuntaldea" deialdia erregistratzen du, erregistratzen ez bada 0 nukleuko statico txoko barnean bueltatzen da.

## Fitxategi-kokapena

- `src/lib.rs`: pakete-mailako ikuspegi orokorra eta interfaze publikoen esportazioa.
- `src/task/`: zereginen buruak, desplazamendudun erreferentzia-kontaketa, egoera-makinak eta zereginen jatorrizko atzaparrak.
- `src/slab.rs`: nukleo bakoitzeko tamaina-klaseetako zeregin-zakuen biltegiratze-kaxa, 16 KiB-ko orri-zatiak eta orri-mailako birziklatzea.
- `src/tls.rs`: nukleo-bakoitzeko egoera lokalerako zaku bateratua, ostalari-hariaren egoera lokala eta makina hutseko zakuetarako karraskailuak.
- `src/cold_mutex.rs`: bide hotzetako elkarrekiko bazterketa: ostalariaren `Mutex` bat edo makina hutseko byte bakarreko biraka-klusorea.
- `src/portable.rs`: panikaren konbergentzia, erreferentzia-kontaketaren gaindizainaren ondoko etenaldia eta baliabideak uzteko atzeraegitea.
- `src/waker.rs`: esnatze-taularen bi bideak, mailegian erabilitako esnatzaileak eta nukleoen arteko txartelen jasotzaileak.
- `src/queue/`: presteko biribila, gaindizaineko zerrenda lotua, lankidetzako aurrekontua eta nukleoaren testuingurua.
- `src/sched/`: Denbataki elkartasuneko harrapatzea eta pisu justuak dituen ilara (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Denbora-errauta, lo eta denbora-muga primarioak, periodikoko ordaindaria, leku berean birerantzeko `TimerSlot`, 1 Hz berreskuramendu-hooka (`ReclaimSlot`) eta piztutako ondoko hooka.
- `src/blocking.rs`: beharren arabera sortzen eta atseden hartzean irteten diren blokeo-hari-pila (`std`-ren pean soilik).
- `src/blocking_job.rs`: Blokeatzen ari den eragiketa mota-ehuraketa unitatea, emaitza balio bakarreko talaia eta `BlockingHandle` (`std`-ren mugan bakarrik).
- `src/stack.rs`: Langile-hilen pila-beharen kalkulua (`worker_stack_byte`, `std`-ren mugan bakarrik).
- `src/exec/`: exekutzailearen zikloa, sistema-orloa eta itxierako ordena.
- `src/step.rs`: Oste-ekitaldi-ziklorako blokeamendu gabeko pauso bakarreko eragile-zubia (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: Hiru-egoerako nukleo-lore ertz-atezko `CoreState` eta atomika gabe zuzeneko pizte-errenkada `TaskWakeRef`.
- `src/ui_wake.rs`: Hilen arteko ertz-elkarteko oste UI pizte-zubia `UiWakeBridge`.
- `src/join.rs`: zereginen lotura-atzaparrak eta emaitzen hedapena.
- `src/comb.rs`: banaketa bakoitzik gabeko `join`, `try_join`, `select` eta `Either`.
- `src/error.rs`: zereginen porrotaren arrazoiak.
- `examples/exec_loop.rs`: erakustaldi osoa: zeregin deribatuen sortzea, baliabideak uztea, temporizazioa, blokeoa eta itxierako garbiketa.

## Erabilera eta interfezeak

```rust
//! Mock atzealde deterministiko baten gainean `Executor` bat gidatzea: zeregina sortzea,
//! elkarlanean utzi, sleep, interval eta timeout itxaroten, blokeo
//! itxura kargatuta, 1 Hz berrizte-hama gehituta, eta exekutorea suntsitzean
//! atze-leroko zereginak utzitako erakusteko.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Jaso den berrizte-erritmonen kopurua zenbatzen du.
struct TickHook {
  /// Jasotako erritmo kopurua.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Bere futurea baztertu denean leioa ezartzen du。
struct DropProbe {
  /// Hileta nagusiarekin partekatutako leioa.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrazioaren bidez bildutako balioa.
struct Summary {
  /// Sortutako zereginaren irteera, `JoinResultExt` bidez irakurria.
  joined: u32,
  /// Sarrera libreak sortutako zereginaren irteera.
  nested: u32,
  /// Kargatutako blokeo itxuraren irteera.
  offloaded: u32,
  /// Raiz-are futurea lo dagoen bitartean jasotako berrizte-erritmonen kopurua.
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
    // Sortutako zereginak balioa eman aurretik hiru aldiz uzten du.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Sarrera librea hileta honen sarrera-testuingurura doaz.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokeo itxurak nukleoaz kanpo exekutatzen da, eta zikloak emaitza bueltatzen du.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ziklo bakoitzean erritmo bat, 4 KB denbora-erru bereak emana.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Barne sleep-a muga-denboraz gainditzen du, beraz lasterketak lehenbizi muga gainditzen du.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Utzitako zereginak utzketa ematen du balio itzultzea baino.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulatu denbora-orriak tarte bat gainditzen duenean, 1 Hz hamak aktibatzen da.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Atze-leroko zereginak hemen gelditzen da; exekutorea baztertzen badu, utziko da.
    // Probak futurek harrapatzen ditu, beraz ez da polatzen zereginak hala ere baztertuko du.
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

Erakustaldia osoa `examples/exec_loop.rs`-ean aurkitzen da, test-kate deterministikoan funtzionatzen duena.

## Interfezeak

### Exekuziorak

`Executor<D, C = SystemClock>` `std`-pean sistemen erloioa lehenetsita lotzen du, nukleo-kontestu bat eta eragile bat batzen dituela; gailu zurrunbizikoa `not(feature = "std")`-n ez dago sistemako erloiorik, beraz `Executor<D, C>`-k erloio-mota esplicituki eman behar du. Generic implementazio bakarrak bi eraikitzaak eramaten ditu, zikloa eta itzaltze-ordena behin bakarrik idatzita.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: sistemen erloioarekin (lehenetsia edo errauta-gradua zehaztuta), eragilearen erloioarekin edo edozein erloioarekin eraikita; `new` eta `with_tick_ns` `std`-pean bakarrik erabilgarriak dira.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: eragilea, nukleo-kontextua, zikloa pizteko errenkada, kontxeruan sartzea, edo nukleo horren `CoreState` lore-ertz-atea lortzeko.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: lehenetsitako taldean edo zehaztutako `SchedGroup`-ean eginbideak eratorri, eta eragiketa-taldaren parteak ezarri edo irakurri.
- `spawn_blocking`, `set_blocking_cfg`: blokeatzen ari den closure-a bidali, eta pool-a sortu aurretik bere konfigurazioa ezarri; biak `std`-pean bakarrik daude.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: polts-presupostua instalatu edo irakurri; `PollBudget` elkartasun-eginbideen eta erabiltzaile-egoerako buru-poltsa-presupostua, `from_mode` `PollMode::BusyPoll` `MAX_BUSY_POLL_US` (50 µs) gainditu gabe euskarri-tartera mapatzen du, bestelako itxaron-estrategiak errenkada-interruptuak gordetzen dituzte; `set_backoff_from_profile` gailu-profila euskarriaren eta utzita-enpera sakonera konfigurazio globalera idazten du.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: 1 Hz berreskuramendu-hookak edo blokeatzen ari den itxaronetik itzuldu ondoren abiarazten den pizte-callbackak gehi edo kendu.
- `set_ui_wake`, `clear_ui_wake`: `UiWakeBridge` instalatu edo kendu, urruneko piztean oste UI ekitaldi-zikloa abiarazteko ertzak elkartu, eta `poll_step` bakoitzaren hasieran ertz-zurruntasuna automatikoki berrezarri.
- `block_on`: raiz-are futurea gidatzen du. Ziklo bakoitzean lehenbizi nukleoen arteko tikeak garbitzen ditu, denbora-errua eta berrizte-erritmoa aurreratzen ditu, eta ziklo baten elkarlanean presupuestoa exekutatzen du; nukleozko bide azkarrak lokal ilaran, prozesatuko tikeetan edo raiz-esnatzeran lana bada zuzenean hurrengo ziklorako sartzen da, hiruak hutsak direnean besterik ez itxaroten du. Tenperiadun gabe eta gidatzaileak `has_dirty_reclaim()` gezka duenean `None` pasatzen da muga gabe blokeatzeko, ez bada hurbilenean muga-denborara mugatutako itxarona egiten da. Lokal ilara hutsa detektatzeko luzera zenbaketa soilik irakurten da, prest-zirrikulua ez da eskaniatzen. Denbora-erruak muga-denborarik ez du, berrizte-hamarik ez du eta gidatzailea zikin ez bada, zikloak denbora orria irakurtzea saltatzen du, irakurketa azken aurrerabidearen posizioan gelditzen da; gero gehitutako muga-denbora erlatiboak eta periodiko erritmoek lehenbizi orria erabiltzen dute irakurketa berrizteko, gero denbora absolututzat deskodetzen dituzte. Bere gidatzailearen future barruan berriro sartzeko akatsa zuzenean ematen da.
- `poll_step`: blokeamendu gabeki lokal-murri baten erritmoa aurreratu, I/O bildu `Duration::ZERO` erabiliz deitu-hila blokeatu gabe, `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` itzuli oste UI ekitaldi-zikloak hurrengo programazioa antzartzeko.
- `Clock` eta `LocalSpawn` inplementatzen ditu; deskonstruktorea ordena finkoan seinaleak itxi, zereginak utzi, hodei laneak bildu eta gidaria askatu.

`SystemClock`-k `Instant` jatorritzat hartzen du, irakurketak nanosegundo monotonoak dira, sistema-lo egonda denbora baztertuta, `std`-pekan bakarrik eskuragarri dago. Zutoin plataformaetan deialdilek `with_clock` bidez beren `Clock` pasatzen dute.

### Nukleo mendekotasuna eta zereginak

`CoreContext` prestutasun ilara, zeregin aktibo taula, denbora-errotua, nukleo arteko sartzailuko tikiak eta blokeo-poola gordetzen ditu.

- `new`, `with_now_ns`: zerotik edo irakurketa emandutik sortu.
- `enter`: kontxeruan sartu `CoreGuard` desegin arte; `spawn` eta `spawn_in` lehenetsitako taldean edo zehaztutako taldean eginbideak eratorri; `set_group_share` eta `group_share` taldaren partea idatzi edo irakurri.
- `drive_budget`, `drive_until_idle`, `drain_remote`: elkarlan aurrekontu bat exekutatu, atzealderoraino aurreratu, edo kanpoko tikiak baino ez prozesatu.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: denbora-lerroa aurreratu eta kontsultatu; `next_deadline_ns` montajean, kendu eta aurreratzean berreskuratutako cache-a irakurten du, kontsultak bera ez du denbora-errautik eusten.
- `next_slab_reclaim_ns`: eginbide-talaien hutsik-berreskuramendurako hurrengo 1 Hz erritmoa, cache-taleak badira bakarrik itzultzen du; irakurketa `u64::MAX`-era iritsi bada, erritmo gehiago gehituz gainditzean `None` itzultzen du.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` `std`-pean bakarrik daude.

Presteko ilara `CoreContext::drive_budget` eta `has_queued`-ek bultzatzen dute; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` eta `clear` crate barruko diseinu-xehetasunak dira. `drive_budget`-ek `DriveStat { polled, has_more }` itzultzen du. `COOP_BUDGET` lankidetzako aurrekontu publikoa da; biribilaren edukiera, LIFO bidez jarraian hartu daitekeen gehieneko kopurua eta forma finkoa crate barruko diseinu-konstanteak dira, eta kanpotik ez dira izendatzen.

- Sarrera libreak: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` kontxeruan sartuta dagoen unean eginbideak banatu eta talde-pisuak kontsultatu edo doitu.
- Elkarlan-zer Cedentzia eta Hartzea: `yield_now`-ek `YieldNow` itzultzen du, behin cedentzia eginez eta birordenatzea FIFO muturrari utziz; `maybe_yield`-ek `MaybeYield` itzultzen du, eta denbora-txanda agortzean cedentzia egiten du soilik; `need_preempt`, `preempt_slice_ns` eta `set_preempt_slice_ns` funtzioek nukleo bakoitzeko elkarlaneko denbora-txanda irakurtzeko eta konfiguratzeko balio dute (lehenetsiz, `DEFAULT_PREEMPT_SLICE_NS`).
- Pisudun programazio-taldeak: `SchedGroup`-ek (`DEFAULT`, `from_raw`, `as_u8` eta `index` barne) talde-zenbakia adierazten du; gehieneko balioa `MAX_SCHED_GROUP` da, eta pisu lehenetsia `DEFAULT_SHARE` da.
- Esleipenik gabeko konbinatzaileak: `join`, `try_join`, `select` eta `Either` deitzailearen pilan operandu-kopuru finkoarekin proba konkurrenteak edo lasterketak egiten dituzte.
- Zeregin-atzaparrak: `RawTask`-ek zeregin-mailako programazioa, bertan behera uztea, esnatzea eta konektatzea eskaintzen ditu; `TaskSched` zereginak daraman programatzailearen kontratua da; `TaskHdr` 56 byteko zeregin-buru finkoa da, eta `current_owner_id`-ek uneko hariaren jabetza-zenbakia itzultzen du.

`JoinHandle<T>` itxaroteko lotura-zereginak osatze-ekitaldiak FIFO alderari ordenatzen ditu, azken esnatzera-txokoan ez: osatutako zereginaren mailakoak normalean ziklo berean amaitzen dira, lotura aldia lehenbizi exekutatzeak berriro blokeatuko luke. `JoinHandle<T>`-k `Future<Output = ExecResult<T>>` betetzen du, `std`-pekan izendapen hori `io::Result<T>` da, zutoin plataformaetan banaketa independentea den `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` eta `abort` eskaintzen ditu. `JoinResultExt`-k emaitzan `exec_error`, `is_cancelled`, `is_panicked` eta `unwrap_or_cancel` ematen ditu, utzketa eta panika bereiztuz.

### Denboreztatzea

`TimerWheel` lau mailako irudizko denbora-bira da; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` eta `next_deadline_ns` funtzioek muntaketa, deuseztapena, aurrerapena eta kontsulta biltzen dituzte. `SLOT_CNT` eta `WHEEL_SPAN` crate barruko diseinu-konstanteak dira; `NS_PER_TICK` eskala lehenetsi publikoa da, eta `NS_PER_TICK_NZ` eskala-hautatzaileek erabiltzeko `NonZeroU64` bertsioa. `tick_ns` eta `span_ns`-ek erabilera-unean denbora-eskala eta adieraz daitekeen gehieneko iraupena ematen dituzte. `WHEEL_SPAN` beti eskalekin zenbatzen da (2²⁴ txinparta), eta, beraz, `span_ns = WHEEL_SPAN × tick_ns`: lehenetsitako 1 ms-ek gutxi gorabehera 4,7 ordu irauten du; 250 µs-ek, 70 minutu inguru; eta 125 µs-ek, 35 minutu inguru.

`sleep` eta `sleep_until` funtzioek `TimerNode` txertatua duen `Sleep` itzultzen dute, memoria esleitu gabe; nodoa lehen proban bertan hasieratzen da, eta, beraz, barruko futurea prest badago eta inoiz ez bada probatzen, `Timeout`-ek denbora-mugaren deskribapena soilik idazten du, nodoa eraiki gabe; `node`-k `None` itzultzen du lehen proba egin arte. `timeout` eta `timeout_at` funtzioek `Timeout<F>` itzultzen dute, eta denbora-amuarrak `Elapsed` jakinarazten du; `interval`-ek `Interval` itzultzen du, eta `tick`-ek periodikoki aurrera egiten du, pilatutako ukituak saltatuz. `Deadline`-ek `Instant` (`std` soilik) edo nanosegundoko irakurketa onartzen du. `TimerSlot` erabilgarri dagoen denbora-amuarraren zulo berrerabilgarria da, non `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` eta `poll_elapsed` funtzioak behin eta berriz deitu ahal diren; denbora-muga bera berriro ezartzean operazio hutsa egiten du.

`now_ns`, `now_ms`, `try_now_ns` eta `try_now_ms` funtzioek uneko testuingurura sartzean erabiltzen den denbora monotonoa irakurtzen dute; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` eta `try_set_wall_clock_us` (`std` soilik) funtzioek Unix-eko horma-ordutegi kalibratu lazkiaren balioak irakurten eta idazten dituzte.

`register_reclaim`, `try_register_reclaim` eta `unregister_reclaim` funtzioek testuingurura sartzean erregistratzen diren 1 Hz-ko berreskuratze-atalaseak kudeatzen dituzte; periodoa `RECLAIM_INTERVAL_NS` da. `TimerStat { fired, reclaimed }`-ek pauso baten barruan aktibatutako nodoen eta exekututako atalaseen kopurua jakinarazten du. `ReclaimId`-ek jabetza-testuingurua eta belaunaldi-dun zulo-giltza erregistratzen ditu, eta `!Send` da; `ReclaimSlot`-ek ostalari-egituraren barruan RAII bidez erregistro idempotentea eta suntsitzean deserregistratzea kudeatzen ditu. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` eta `WakeHookId`-k nukleoaren blokeotik itzuli ondoren berehala exekutatzen diren karga txikiko itzulera-funtzioak kudeatzen dituzte.

`WeakReclaim<T>` `Rc<T>` ahul-erreferentziara jaitsi eta erregistratzen du; berreskuratze erritmok ez du jabearen bizitza luzatzen: erritmo bakoitzean behin bakarrik saiatzen da igoera egiten, jabea askatuta badago huts-eragiketa bihurtzen da, `is_alive` eta `has_reclaim` biek `false` itzultzen dute, eta atsedin zikloak horrela mugagabe gelditzen da. `new` jabea biltzen du, eta `is_alive` bizitasuna zuzenean egiaztatzen du.

Klokak `u64::MAX` iristen denean ez dago hurrengo unikik: berreskuratze-erroceta-ugako galdaketak `None` itzultzen du, aktibazioak ere erroceta-gabe tratatzen dira; zikloak ez du zero-itxarapeko huts-birik egingo, eta atalaseak ez dira ziklo bakoitzean berriro exekutatuko.

### Blokeo-poola

Blokeo-pila guztiz `std` ezaugarriaren pean dago. `BlockingPool`-k lehen `spawn`-ean lan-hileta lehenengoa sortzen du, `idle_timeout`-a gainditzen duen hileta bere buruaz amaitzen da.

- `new(cfg)` eta `with_wake(cfg, wake)`: konfigurazioaren arabera poloa sortzen dute; bigarrekiko ziklo-egortze iturri bat gehitzen du.
- `spawn`: itxiera bidali eta `BlockingHandle<R>` bueltatu.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: zenbakiak behatu edo poola itxi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: goi-muga lehenetsia `DEFAULT_MAX_THREAD` da, eta atsedenerako muga lehenetsia `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` lan-hari bakoitzak lehen zereginaren aurretik behin exekutatzen duen atalasea da, lehenetsiz ez duz-egiten duena, baina plataformak erabil dezake nukleo energetikoaren lotura edo atzeko-planoko QoS ezartzeko.
- `BlockingHandle` `Future<Output = io::Result<R>>` inplementatzen du, `is_finished`, `cancel` eta `abort` ematen dituena; manipulua baztertzeak zeregin utzitzen du.
- `spawn_blocking`, `try_spawn_blocking` eta `worker_stack_byte`: itxiera bat unean sartzen ari den testuingurura bidaltzen dute, edo lan-hariaren pila-beherainkua kalkulatzen dute (gutxienez 8 MiB, `RUST_MIN_STACK`-ari erantzun dioena).

### Nukleo arteko piztea eta akatsak

- `WakeDrainQueue` eta `WakeReturn`: `WakeDrainQueue` jabetza-hariaren aldetik dagoen txartelen jasotze-kutxa da, eta `set_remote_wake`-k zikliko esnatze-iturria ezartzen du; `WakeReturn` urruneko hariari ematen zaion ekoiztzailearen atzaparra da. Nukleoen arteko txartelak zeregin-enpreskari jasotze-kutxaren aurrezko helbidera zuzenean iristen dira, erregistro-taularik edo blokeorik gabe; jasotze-kutxak belaunaldiz berrerabiltzen dira, eta belaunaldia bat ez datorren txartel bat bidaltzailearengana jatorrizko moduan itzultzen da; testuingurua suntsitzen denean, prozesu-berrikutako berrerabileraren putzura itzultzen dira.
- `CoreState` eta `TaskWakeRef`: `CoreState`-k harien arteko loaren ertz-gailuak biltzen ditu, eta `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` eta `CORE_PENDING` egoera-constant lau esportatzen ditu; `TaskWakeRef` 8 byteko, atomikotasunik gabeko zuzeneko esnatze-atzaparra da, eta jabetza-harian eraikitzea, esnatzea eta askatzea atomikotasunik gabe daude.
- `UiWakeBridge`: plataforma-`UiWakeAdapter`-aren inguruan harien arteko esnatze-seinaleak bateratzen ditu, eta `new`, `adapter`, `is_armed` eta `rearm_latch` eskaintzen ditu.
- `BareCoreTlsSlot` eta `register_bare_tls_hook`: `not(feature = "std")` denean soilik eskaintzen dira, bare-metal plataformetan nukleo bakoitzerako zulo estatikoak eta itzulera-funtzioak argitaratzeko.
- `ExecError`：bereizi eginkizuna bertan behera uztea, eginkizunaren erorketa, exekutatzailearen falta eta exekutatzailea itxi izana; `std`-ren pean `std::io::Error` bihurtzen da, eta makina hutsean `hio_trait::IoError` bihurtzen da, arrazoi zehatza jatorrizko sistema-kodearen atalean kodetuz, eta, horrenbestez, `JoinResultExt`-ek oraindik bereiz ditzake bertan behera uztea eta erorketa. `TaskWakeRef`-ek 8 byteko zero-erreferentzia atomikoa mantentzen du, eta `TaskHdr`-ek 56 byte; biak konpilazio-denborako `assert_size!` bidez finkatuta daude.

## Prestazio-evaluazio xehetasunak

${ ./bench/detail.md }
