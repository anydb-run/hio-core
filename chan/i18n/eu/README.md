# hio_chan

hio kanal-liburuketa: lokoa gabako ilara-nukle berean blokeante eta asinkrono muturrak ematen ditu aldi berean.

Kanal sortzen denean estatu estatikoak finkatzen dira; muturrak zero-kopia aldatu ditzakete. Geldiarazte eta abiarazte itxaroten nodoak etorkizunean edo deialariaren stack-eremuan finkatzen dira; normalduko bidatzeak eta jasotzeak ez du pila memoriarik eskuratzen.

## Errendimenduaren ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Stack finko itxaroten nodoak: `SingleWait` kanal nuklean inlinituta dago, `WaitNode` zuzenean `RecvFut` eta `SendFut` eremu gisa; asinkrono geldiarazteak eta blokeante geldiarazteak estatu-makina bera partekatzen dute, itxaroten bideak ez du kaxaxirik.
- Mota estatikoak: `spsc`, `mpsc`, `mpmc` konpilazioan ilara-inplementazioa, ekoizpen eta kontsumo kardinalitatea eta itxaroten erregistratzailea aukeratzen dira; `Single` eta `Multi` markak kudeaketak klonatu eta thread artean partekatu daitezkeen esaten du.
- Blokeante eta asinkrono muturren arteko elkarrekintza: lau konbinazio eraikitzeek blokeante bidatze-jasotzea, asinkrono bidatze-jasotzea eta nahasita bidatze-jasotzea estaltzen dituzte; `into_async` eta `into_blocking` nuklearen jabetza zuzenean transferitzen dute, datuak ez du kopiatzen.
- Irakurketa-erriku atomiko bakarreko kanal bakarrekoa: `oneshot` bidaltzailearen eta jasotzailearen irteera-markak nukleoaren jabetza zehazten du, osatutako borondatean jasotzaileak ez du eragiketa atomikorik; `OneshotPool` nukleoa berrerabiltzen du eskuraketa bikoitzak saihesteko.
- Itxita zabalkundea: `NullQueue` mezurik ez du garraiatzen, bidaltzaile guztiak itxi zirela zabaltzen du bakarrik; `CloseHandle` klonagarria da, azken kudeaketa askatzean edo `close` esplizituan jasotzailea abiarazten du.
- Itxaroten talde trinkoa: `WaitGroup` itxaroten bita, gordiak kopurua eta jabeen kontatzailea 64 bit atomiko bakarrean paketean sartzen ditu, `guard` eta gordien desegitea eragiketa atomiko bat bider egiten du; `InlineWaitGroup` zuzenean barruan ezar daiteke.
- Bide-hartze primatibak: `Select`-ek bitmap bidez gehienez 64 kanaleren iristeko gertakariak erregistratzen ditu; muga gainditzean, behar duenean gainezkara-hitzak gehitzen ditu; blokeo- eta asinkrono-itxaroten onartzen ditu; aktibo-hutsleak mota berberak direnean, eskaneatze osokoa funtziore monodiko batean burutzen da. `TypedSelect`-ek sinatuan jaso-lekuaren mota finkatzen du; exekuzio-garaidian `Select`-en biraketa-hartze bera erabiltzen du, mota-argumentuek konpilazio-garaidian mota desberdineko jaso-lekuak ukatzen dituztelarik; `Multiplex`-ek kanal bakoitzaren pisuaren arabera egitura-berdinoko kanalak hutsatzen ditu.
- Thread bereko kanala: `*_local_async` `!Send` muturrak ematen ditu, konpiladoreak bi muturrak thread berean mantentzen dituela ziurtatzen du, nukleak horrela nukleo arteko abiarazte harresi guztiak ixten ditu.
- Hautatu esnatze-protokoloa plataformaren eta kapazitatearen arabera: harian arteko muturrak eraikitzerakoan, protokoloa `barrier::light_barrier_free()`-ren eta kapazitatearen arabera zehazten da; Linuxen `membarrier` azelerazioa erregistratzen da; Windowsen, kapazitate handiko eta mugagabeko muturretarako, «bide hotilean hardware-feksa gabe + geldialdiko alboko prozesu-mailako freskatze bakarra» protokolo asimetrikoa erabiltzen da; kapazitate txikietarako (`cap <= ASYNC_SC_MAX_BOUND`, 256) eta gainerako plataformetarako, SC simetrikoa mantentzen da, ikus `shared::async_sc_bounded`.
- Aukeran denboran integratzea: `rt` gaituta, nukleo bereko abiaraztea 0 atomiko LIFO ilaran sartzen da, denbora-muga 4KB denbora-borondatea berrerabiltzen du, eta 1Hz harrapila ilara segmentatuaren bloke askeak berreskitzen ditu.

## Ezaugarri kontrola

- Berezko eraikuntza (ezaugarririk gabe): kanalak, blokeatu- eta mutur asinkronoak, bide-hautaketa, itxarote-taldeak, behin erabiltzeko kanalak eta itxierako irratiak
- `rt` (ez da berezkoa): [hio_exec](https://docs.rs/hio_exec) sartzen du; mutur asinkronoetarako `send_timeout` eta `recv_timeout` gehitzen ditu, baita `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` eta UIaren esnatze-atariak ere.
- `spin-stats` (ez da berezkoa): haria bakoitzeko hautatzailearen kontagailuak (`spin_stat::Stats`, `take` eta `record_*`) eskaintzen ditu, eta `hio_queue/spin-stats` aurrera bidaltzen du; bide-hautatzaileak haria bakoitzeko zuloen detekzio-kontuak erregistratzen ditu. Berezzita dagoenean, kontabilizazioaren kostua zero da.

`rt` modulua bera `pub(crate)` da, kanpora ez du esportatzen; gaituta soilik crate-aren erro bidez `TrimSpare` esportatzen du, UI esnaren atea `ui_wake` modulua eta `ChanUiGate` bidez esportatzen da.

Asinkrono muturrak ez du `rt`-ren mende: `send` eta `recv` zero-kaxa futureak sortzen dituzte, `send_with_timer` eta `recv_with_timer` edozein denbora future onartzen dute.

## Fitxategi antolaketa

- `src/lib.rs`: modulu deklarrak, mutur eta errore mota berri-ekportazioak, eta `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` trait bateratuak.
- `src/error.rs`: kanal eragiketa eta denbora-muga errore motak.
- `src/block_tx.rs`: blokeante bidaltzale `Tx`, `MTx` eta `WeakTx`.
- `src/block_rx.rs`: blokeante jasotzale `Rx`, `MRx`, `WeakRx` eta iteratzaile ikuspegiak.
- `src/async_tx.rs`: asinkrono bidaltzale `AsyncTx`, `MAsyncTx` eta zero-kaxa bidatze future `SendFut`.
- `src/async_rx.rs`: asinkrono jasotzale `AsyncRx`, `MAsyncRx` eta zero-kaxa jaso future `RecvFut`.
- `src/local.rs`: thread bereko muturrak `LocalTx`, `LocalRx` eta `!Send` futureak `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: ekoizle bakarreko kontsumatze bakarreko eraikitzailea, eta `Ring`, `One`, `Seg` mota aliasak.
- `src/mpsc.rs`: ekoizle anitzeko eta kontsumitzaile bakarreko eraikitzailea, baita `Ring`, `One`, `Seg`, `SegFifo` eta `Null` moten aliasak ere.
- `src/mpmc.rs`: ekoizle anitzeko eta kontsumitzaile anitzeko eraikitzailea, baita `Ring`, `One`, `Seg`, `SegFifo` eta `Null` moten aliasak ere.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` mota estatikoak definitzen.
- `src/shared.rs`: `ChanShared` nuklea, 128 byte cache lerroa ilara eta hotza erreferentzia kontea bereizteko.
- `src/wait/`: itxaronen erregistroa `WaitReg`, blokeo nodoa `BlockNode`, etorkizunean finkatu daitekeen asinkro nodoa `WaitNode` eta barruko `SingleWait`.
- `src/wait_multi.rs`: itxaroten anitzeko erregistratzailea `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` eta `SelectRx`, asinkro sarrera eta slotaren inplementazioa barne.
- `src/typed.rs`: `Select`-en mota-berdineko gorputza `TypedSelect` eta `TypedToken`, mota-argumentuak konpilazio-garaidian jaso-lekuak finkatzeko.
- `src/sel_state.rs`: `Select` eta `Multiplex` partekatzen duten lokoa gabako iritsi bit-mapa eta itxaroten egoera.
- `src/mux.rs`: pisuak duten talde baleatzean `Multiplex`, `Mux` eta `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: kanal bakarreko `OneshotTx`, `OneshotRx` eta nukleo-pila `OneshotPool`.
- `src/null.rs`: zero buffer itxita zabalkundeko ilara `NullQueue` eta `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` eta `WaitGuard`.
- `src/stream.rs`: denbora lasterketa laguntzak eta berrerabili daitezkeen `AsyncStream`, `AsyncSink` polling egoera.
- `src/rt.rs`: `rt` ezaugarriaren azpiko modulu pribatua, `TrimSpare` eta bloke liburu berreskura hook-a eskaintzen ditu, soilik crate-aren erro bidez `TrimSpare` esportatzen du.
- `src/ui_wake.rs`: `rt` ezaugarriaren pean, albe-ertzeko UI esnatze-gatea den `ChanUiGate` da; [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) liburutegiko `SleepGate` berrerabiltzen du.
- `src/spin_stat.rs`: `spin-stats` ezaugarriaren pean, haria bakoitzeko hautatzailearen kontabilizazio-modulua (`Stats`, `take` eta `record_*`).
- `examples/basic.rs`: blokeante bide-hautaketa eta blokeantetik asinkronora biraketaren demo osatua.
- `examples/typed_select.rs`: mota berdin kanaleko `TypedSelect` bide-hautaketa blokeante demoa.
- `examples/mem_audit.rs`: kanale askeen memoria iraunkorra zenbatzen du, eraikuntza, bidatze bakarra eta baleatze ondoko hiru gertaera eskuraketa jakinarazten ditu.

## Erabilerak eta interfaqeak

Honek osatutako adibidea `examples/basic.rs`-ri dagokio:

```rust
//! Blokeante eta asinkrono nahastea, hio_chan kanalak, Select bide-hautaketa eta rt denbora-muga erakusten du.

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
  // 1. Blokeante MPSC eta OS thread arteko kanal anitzeko Select.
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

  // 2. Blokeante ekoizlea -> asinkrono hio_exec jasotzalea, 4KB denbora-borondate denbora-muga.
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

Demok bi lerro ateratzen ditu: `blocking select received: ["alpha", "beta"]` (ordenak bi ekoizle thread-en ordenaren araberakoa da) eta `hybrid async value: 42`. Bigarren zatia `rt` ezaugarria gaitua behar du.

### Eraikitzaileak

`hio_chan::spsc`, `mpsc`, `mpmc` funtzio hauek esportatzen dituzte:

- `bounded_block(cap)`: eremu mugatua, blokeante bidaltzalea eta blokeante jasotzalea.
- `bounded_async(cap)`: eremu mugatua, asinkrono bidaltzalea eta asinkrono jasotzalea.
- `bounded_block_async(cap)`: eremu mugatua, blokeante bidaltzalea eta asinkrono jasotzalea.
- `bounded_async_block(cap)`: eremu mugatua, asinkrono bidaltzalea eta blokeante jasotzalea.
- `one_block()`, `one_async()`: kapasitate 1eko truke-ilara.
- `unbounded_block()`, `unbounded_async()`: mugagabeko segmentu ilarak.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: mugagabeko segmentu ilararen FIFO global bariantea (`SegFifo`) bilketa-zenbakiaren bidez ekoizle guztien arteko jasotze ordena bermatzen du, kudeaketa-kontrolak thread artean mugitu ondoren ere; kostua ekoizle anitzek bilketa-zenbaki lerro berdinak partekatzea da. `mpmc` eta `mpsc` biak eskaintzen dute.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` eta `mpsc` thread bereko kanalak, `LocalTx` eta `LocalRx` ematen ditu.
- `mpsc` eta `mpmc` `null_block()` eta `null_async()` dituzte: itxita zabalkundeko kanala, `CloseHandle` eta jasotzalea ematen ditu.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` eta `new::<F, S, R>()`: `Flavor` pertsonalizatutik endpointak eraikitzen dituzte; `build_sc` bi muturren esnaren protokoloa indartzen du.

Konstruktoreek endpoint-pareen aliasak itzultzen dituzte: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` eta `AsyncBlockPair<F>`; `spsc` eta `mpsc`-k, gainera, hodei bereko `LocalPair<F>` dute.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` eta `mpsc::unbounded_local_async()` ren `Seg` ekoizle threaden arabera bereiztutako mugagabeko ilara da: ekoizle thread berean bidatzeak estoneki FIFO da, ekoizle desberdinak artean ez dago ordena ziurtapenik. Bereizketa threaden araberakoa da, kudeaketa-kontrolaren araberako ez; beraz, `MTx` edo `MAsyncTx` kudeaketa-kontrol bat thread bestera mugitu eta gero, kudeaketa-kontrol horren aurreko mezuek thread berriak bidazitakoak baino beranduago jasotzen dira. Thread artean mugitu ondoren ere kudeaketa-kontrol bakarreko ordena mantendu nahi bada, kudeaketa-kontrolak thread bakarrean finkatuz bidatu, edo bidatzeak bere bere bere bere bere.

Global ordena behar bada, `mpsc::unbounded_block_fifo()` edo `mpsc::unbounded_async_fifo()` (`SegFifo`) erabili: bilketa-zenbaki kate bakarra mantentzen du, jasotzaileak ekoizle guztien mezuek bidatze ordenan ikusten ditu, kudeaketa-kontrolak thread artean mugitzen ez du desordenik; kostua ekoizle anitzek mezua bidaltzean bilketa-zenbaki cache lerro berdinak lehiatzea da, iragazkia ekoizle kopuruarekin behera doan. Abiadarekin lehia eta thread berean ordena bakarrik maiten bada, `Seg` lehenetsia erabili.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` ren `Seg` ekoizle threaden arabera bereiztuta: 16 `MpmcSeg` auto independentek ekoizle eta kontsumatze anitzak kudeatzen dituzte bakoitzean, kontsumatzaileak auto artean borondateko eskaneaketa egiten du. Ekoizle thread berean FIFO, ekoizle desberdinak artean ez ordena; kudeaketa-kontrolak thread artean mugitzeko eragina `mpsc`-koa da. Kudeaketa-kontrol bakarreko ordena thread artean edo global bilketa-zenbaki ordena behar bada, `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) erabili, kate bakarreko `tail`/`head`-ra itzulitzen da, kostua thread guztiak bilketa-zenbaki lerro berdinak lehiatzea da.

`Seg` lehenetsi biak 16 auto beharrezkoak direnean egokitzen dira, bakoitzak 1/2 bloke gordina du, kanale askeek inguru 1.2 KB (MPSC) eta 0.9 KB (MPMC) iraunkorrak dituzte, auto bakarreko `SegFifo` inguru 2.0 KB eta 1.4 KB (`u64` karga). Autoak erabiltzen ez direnek ez dute mezua bloke eskuratzen, ekoizle auto bakoitzak bidatze lehen aldian ezarri eta lehen blokea eskuratzen du (`u64` azpian kateak 512 byte, blokeak 2072/1024 byte); kontsumatzaileak `used` bit-mapa eskaneatzen du, ekoizle bakarra auto altuan dagoenean ere auto bakarra probatzen du. Kanale asko eta bidatze thread gutxi bada, `Ring` edo `SegFifo` lehenetsi.

### Blokeante muturrak

`Tx`, `MTx`-k `try_send`, `send`, `send_timeout`, `send_batch` eta `send_batch_vec` eskaintzen dituzte; `Rx`, `MRx`-k `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` eta `iter` eskaintzen dituzte.

Mutur biak `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` egoera kontsulta dituzte, `into_async` asinkrono muturrera bihurtzen du. `MTx` eta `MRx` ren `downgrade` `WeakTx`, `WeakRx` ematen du, ahul kudeaketa-kontrolek kanalen bizi-epea ez dute luzatzen.

### Asinkrono muturrak

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx`-k `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, gainera `send_with_timer`, `recv_with_timer` eskaintzen dituzte. `rt` gaituta gero, gainera `send_timeout`, `recv_timeout`, `bind_ui_wake` eta `register_reclaim` daude. `MAsyncTx`, `MAsyncRx`-ren `downgrade`-k `WeakAsyncTx`, `WeakAsyncRx` ematen du; maneska ahulak ez dute kanalaren bizitza luzatzen.

`AsyncTx` eta `AsyncRx` itxarote-zulo bakarreko erregistroa erabiltzen dute; `send`, `recv` eta haien denbora-neurritze-barianteek `&mut self` esklusiboki maizten dute, eta, beraz, muturreko bakoitzak zintzilikatu dagoen future bakar izan dezake; `MAsyncTx` eta `MAsyncRx` itxarailan askoko erregistroa erabiltzen dute, oraindik `&self` izanda, eta aldi berean itxaron daitezke.

`AsyncStream` eta `AsyncSink` eraikitzean, `AsyncRx` eta `AsyncTx` esklusiboki maizten dituzte hurrenez hurren (`new(&mut rx)` eta `new(&mut tx)`); azterketa arteko future-egoera gordetzen dute, select zikloak bidalketa eta jasotzea behin eta berriz azter dezan.

### Thread bereko kanala

Mutur biak thread berean erabiltzean, abiarazte protokoletako harresiak kostu bat baino ez dira. `spsc::bounded_local_async`, `mpsc::bounded_local_async` eraikitzaileek `LocalTx`, `LocalRx` ematen dituzte, haien `PhantomData<Rc<()>>` muturrak eta `send`, `recv` sortutako futureak `!Send` direla ziurtatzen du, konpiladoreak thread arteko mugimendua ukatzen du, nukleak horrela `sc_fence`, `light_barrier` eta geldiarazitze-aldeko harresiak saltokatzen ditu.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Thread berean zuzenean blokeatu gabe bidatu eta jaso daiteke, aldizka egiten denean ez da inoiz gelditzen.
tx.try_send(1).expect("lekurik badago");
assert_eq!(rx.try_recv().expect("ilaran sartua"), 1);

// Erema betean send future abiaraztea erregistratzen du, thread bereko kontrako mutura ilara utzi itxaroten du.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` `try_send`, `send`, `try_send_batch` eta egoera kontsulta eskaintzen ditu, `LocalRx` `try_recv`, `recv`, `try_recv_batch` eta egoera kontsulta eskaintzen ditu. `mpsc` ren `LocalTx` thread berean `clone` egin daiteke, `spsc` ren ezin da klonatu.

Thread bereko muturrak ez dute blokeante bidatze-jasotzea, `into_blocking`, ahul kudeaketa-kontrolek, `Select` erregistraketa eta `register_reclaim` eskaintzen: interfaqe hauek nuklea thread besteari ematen diote edo thread arteko mugak sartzen dituzte, harresi gabe lema kontradiktu.

### Abiarazte protokoloa

Hari arteko muturretan bi Dekker-errenbide itxi daude; eraikitzeko unean, plataforma eta kapazitatearen arabera bi aukeren bat hautatzen da (`shared::async_sc` / `shared::async_sc_bounded`); blokeo-muturrek eta muturre asinkronoek arau bera jarraitzen dute, eta eraikuntza mistoetan soilik blokeo-aldea asimetrikoa denaren aldera finkatzen da:

- Ez-simetria: bide hotzean ekoizleak `light_barrier` bakarrik egiten du; Linux-en `MEMBARRIER_CMD_PRIVATE_EXPEDITED` erregistratuta dagoenean (edo Windows-en) `compiler_fence` da, hau da, mezua bakoitzera hardware harresi zerok; geldiarazitze-aldean behin bakarrik prozesu-mailako `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) ordaintzen da.
- Simetria SC: bi muturak argaztatu eta detektatu arte bikoitza `fence(SeqCst)` egiten du, mezu bakoitzera inguru 7.5 ns, baina geldiarazitzeak ez du prozesu-mailako freskatzeko behar.

Asimetria-eskemak mezuei hesi bi aurrezten dizkie; kostua, benetan gelditzen denean baino ez. Parketza-tasa baxu danean azkarragoa da (jario-zenbaketa eszenatokian −25% −44%), baina parketza-dentsitatea handia denean 1,5–1,6 bider galdu egiten du (1eko kapasitateko ping-pong forma). Beraz, muturu mugatuen lehenetsia hauxe da: `cap <= ASYNC_SC_MAX_BOUND` (256) SC bidean, `cap > 256` eta muturu mugagabeak plataformaren lehenetsita dagoen asimetria-protokoloa erabiltzen dute; `Multiplex`-ek erreka bakoitza bere kapazitatearen arabera aldea aukeratzen du. `chan/rt_*_park` eszenatokiek `_asym` konparazio-lerroak dituzte, `chan/rt_*_b100` eszenatokiek `_sc` konparazio-lerroak, eta `./tool/benchGuard.js`-k haien erdiko erlazioak erabiltzen ditu erregel hauko bi muturrak mantentzeko.

### Bide-hautaketa

`Select::new(mode)` funtzioak hautatzaile bat sortzen du; `add` funtzioak `Result<usize, SelectError>` itzultzen du, eta arrakastan zulo-zenbakia dakar; `remove` funtzioak erregistroa baliogabetzen du, eta `active_cnt` funtzioak erregistratutako kanal kopurua zenbatzen du. Jasotze-mutur berean hautatzaile batean gehienez zulo bat izan dezake; itxarailan bakarreko (SPSC/MPSC) jasotze-mutur batek une jakin batean hautatzaile bakar batekin lotu daiteke; baldintza horietako bat urratuz gero, `SelectError::AlreadySelected` itzultzen da, eta lehendik zegoen lotura aldatu gabe geratzen da. Itxarailan anitzeko (MPMC) jasotze-mutur bat hautatzaile askok parteka dezakete. Hautatzaile batek gehienez `sel_state::SLOT_CAP` zulo erregistratu ditzake; muga hori gaindituz gero, `add` funtzioak `SelectError::Full` itzultzen du; uko egindako `add` deiek ez dute prestutasun-bit-map-a aldatzen, eta erregistroaren kostua erregistratutako kanal kopuruarekiko independentea da.

Blokeante itxarotzean `try_select`, `select`, `select_timeout` erabiltzen dira; asinkrono itxarotzean `select_async`, `select_with_timer`, `select_timeout_async` `rt` azpian denbora-borondea berrerabiltzen du. `SelectMode` ren `Rr`, `Rand`, `Bias` kanal anitzak prest badaude eskaneaketa ordena erabakitzen du.

`SelectToken::slot_idx` slot-zenbakia irakurten du, `recv` mutur dagokidanetik mezua ateratzen du; tokia ez bada kontsumituta desegitean aurretik erreserbatutako slot-ak askatzen ditu.

`state` funtzioak hautatzaileak eta kanal bakoitzak partekatzen duten `sel_state::SelState` itzultzen du; beste hariek itxarote-egoera ikus dezakete (`is_waiting_sc`), hautatzailea bera hari artean partekatzen ez delako.

Hartzaile-mota batzuk berdinak direnean, `TypedSelect` erabil daiteke: sinaduran hartzailearen mota finkatzen du, eta exekuzioan `SelectMode::Rr` erabiltzen duen `Select` bat da; zuloak, bit-mapak, mota bereko eskaneatzea eta esnatze-protokoloa guztiz berdinak dira. Motaren parametroak konpilazioan mota desberdineko hartzaileak baztertzeaz baino ez da arduratzen. Interfazea `Select`-en berdina da: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt`-pean `select_timeout_async` ere badago. `TypedToken::slot_idx`-ek zuloaren indizea ematen du, eta `recv(&R)`-ek mezuak ateratzen ditu.

Adibidea honakoa dagokio `examples/typed_select.rs`:

```rust
//! Adibidea da: mota bereko kanal batean mota finkoko `TypedSelect` erabiltzen duena.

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

`Multiplex::new()` isotropia fluxu anitz erabilera sortzen du, `bounded_tx`, `bounded_tx_with_weight` bidaltzaleak gehitzen dira eta `MTx` ematen dute. Blokeante baleatzean `try_recv`, `recv`, `recv_timeout` erabiltzen dira, asinkrono baleatzean `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` azpian denbora-borondea berrerabiltzen du. Kanale bakoitzak borondate bakoitzera pisu baten mezua baliatzen du, `DEFAULT_WEIGHT` 128 da.

### Kanal bakarrekoa

`oneshot::channel()`-ek `(OneshotTx, OneshotRx)` itzultzen du. Bidaltzaileak `send(self, val)` behin bakarrik deitu dezake; hartzaileak `try_recv`, `recv` eta `recv_timeout` bidez blokeatuta irakur dezake, edo zuzenean `Future` gisa erabil dezake, nahiz eta `recv_with_timer` deitu asinkronoki itxaronaz. `rt` aktibatuta dagoenean, `recv_timeout_async` eta `bind_ui_wake` eskaintzen dira.

`OneshotPool::new(cap)` gehienez `cap` nukleo kaxetan gordetzen ditu, `channel()` hartzen du eta osatzean itzultzen du, geroago eskaeren aurrezka kaxetan nukleoa berrerabiltzen du.

### Itxita zabalkundea

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` eta jasotzalea ematen dituzte.

`CloseHandle` klon daiteke; `tx_cnt` funtzioak geratzen diren helduleku kopurua itzultzen du, eta `close` funtzioak helduleku egungoa esklusiboki kontsumitzen du; bidalketa-heldulekuaren `is_closed` funtzioak jasotze-mutur guztiek utzi duten ala ez adierazten du. Azken heldulekua askatzean, jasotze-muturreko `recv` funtzioak itxierako errorea itzultzen du.

### Itxaroten taldeak

`WaitGroup::new`, `with_data` eta `with_threshold`-ek itxarote-taldeak sortzen dituzte; `guard`-ek `WaitGuard` eratzen du, eta zaintzailearen deskonstrukzioan kontagailua bat txikitzen da; `set_threshold`-ek esnatze-atalasea dinamikoki doitu dezake; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` eta `wait_async` bidez kontsultatu eta itxaron daiteke. `rt` aktibatuta dagoenean, `bind_ui_wake` ere badago.

`InlineWaitGroup` malko generikoen muga ematen du, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` eskaintzen ditu, berak egituraren barruan barneratu daiteke.

### Memoria neurtzea

`examples/mem_audit.rs` kontatzaile eskuragailua ezartzen du, kanale bakoitzeko hiru eskuraketa gertaera zehatzak inprimatzen ditu: eraikuntza ondoren, mezua bakarraren bidatze ondoren, eta baleatze ondoren oraindik gordetzen diren bloke gordinak.

```sh
cargo run -p hio_chan --example mem_audit
```

Zati inlinituak `size_of` bereizita inprimatzen dira. Eremu mugatua eta mezu blokeak pilearen zati nagusia dira, kudeaketa-kontrolak eta bereiztutako auto matxinoak inlinitu zati nagusia dira.

### Eragiketa bateratuak eta erroreak

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` kode generikoa mutur mota bera kudeatzeko bateratzen dute.

Erroreak eragiketak araberakoak: `TrySendErr` `Full`, `Closed` ditu, `SendErr` jasotzale guztiak itxita adierazten du, `SendTimeoutErr` `Timeout`, `Closed` ditu, `TryRecvErr` `Empty`, `Closed` ditu, `RecvErr` bidaltzale guztiak itxita adierazten du, `RecvTimeoutErr` `Timeout`, `Closed` ditu. Bidatze hutsaren erroreak guztiak `into_inner` bidez mezua berreskitzen dute.

## Prestakuntza-ebaluaketaren xehetasunak

${ ./bench/detail.md }
