# hio_chan

hio kanālu bibliotēka: viens un tas pats bezslēdžu rindkopu kodols vienlaikus piedāvā bloķējošus un asinhronus galpunktus.

Kanāla izveides laikā tiek noteikts statiskais tips; galpunktus var pārslēgt virzienu bez datu kopēšanas. Apturēšanas un pamodināšanas gaidīšanas mezgli ir nostiprināti nākotnē vai izsauceša kaudzes rāmī; parastā sūtīšana un saņemšana nealokē kopa atmiņu.

## Veiktspējas izvērtēšana

${ ./bench.md }

## Galvenās īpašības

- Kaudzē nostiprināti gaidīšanas mezgli: `SingleWait` ir iekļauts kanāla kodolā, `WaitNode` tieši kalpo par `RecvFut` un `SendFut` lauku; asinhronā un bloķējošā apturēšana lieto vienu un to pašu stāvokļa mašīnu, gaidīšanas ceļš neievieto kastē.
- Statiskie tipi: `spsc`, `mpsc`, `mpmc` kompilācijas laikā izvēlas rindkopas implementāciju, ražošanas un patēriņa skaitli un gaidīšanas reģistru; `Single` un `Multi` norāda, vai rokturus var dublēt un koplietot starp dzīmeslaidēm.
- Bloķējošo un asinhrono galpunktu savstarpējā saderība: četras konstruēšanas kombinācijas aptver bloķējošo, asinhrono un jaukto sūtīšanu/saņemšanu; `into_async`, `into_blocking` tieši pārnēsā kodola īpašuma tiesības, nekopē datos.
- Viencipars kanāls ar vienu atomāru lasīšanas-izmērašanas-uzrakstīšanas darbību: `oneshot` ar sūtītāja un saņēmēja atsevišķām izejas zīmēm nosaka kodola piederību; pabeigtajā ciklā saņēmējpusē nav atomāro operāciju; `OneshotPool` atkārtoti izmanto kodolus, lai izvairītos no atkārtotas alokēšanas.
- Aizvērtā plašsaziņa: `NullQueue` nevalkā ziņas, bet tikai paziņo, ka visi sūtītāji ir aizvērti; `CloseHandle` var dublēt, un pēdējā roktura atbrīvošana vai skaidrs `close` pamodina saņēmēju.
- Kompakta gaidīšanas grupa: `WaitGroup` iepakoj gaidīšanas bitu, sargu skaitu un īpašnieku skaitīšanu vienā 64 bitu atomā vārdā; `guard` un sarga dekonstruēšana katrs veic vienu atomāru atjaunojumu; `InlineWaitGroup` var tieši ielikt struktūrā.
- Maršrutēšanas primitīvs: `Select` ar bitu karti reģistrē maksimāli 64 kanālu ierašanās notikumus; pārsniedzot šo skaitu, pēc nepieciešamības pieslēdz pārpūles vārdus, atbalsta bloķējošu un asinhrono gaidīšanu. Ja aktīvās slotas ir viendabīga tipa, pilns skenēšanas apls tiek pabeigts monomorfā funkcijā. `TypedSelect` parakstā fiksē saņēmēja tipu, izpildē iet pa `Select` to pašu apgrozīto maršrutēšanu, tikai ar tipa parametru kompilācijas laikā noraidot atšķirīgus saņēmējus; `Multiplex` pēc kanāla svara iztukšo izomorfos kanālus.
- Viena dzīmeslaidas kanāli: `*_local_async` atgriež `!Send` galpunktus; kompilators garantē, ka abi gali paliek vienā dzīmeslaidē, un kodols tādējādi izslēdz visas starp-draudu pamodināšanas barjeras.
- Izbirt modināšanas protokolu atkarībā no platformas un ietilpības: veidojot starpdedienu galapunktus, protokolu nosaka `barrier::light_barrier_free()` un ietilpība; Linux reģistrē paātrināto `membarrier`, Windows lielā ietilpība un neierobežotie galapunkti izmanto asimetrisko protokolu „karstajā ceļā nulle aparatūras barjeru + apstāšanās pusē viena procesa līmeņa atsvaidzināšana", bet maza ietilpība (`cap <= ASYNC_SC_MAX_BOUND`, 256) un pārējās platformas saglabā simetrisko SC; skat. `shared::async_sc_bounded`.
- Izvēles runtime integrācija: aktivizējot `rt`, viena drauda pamodināšana notiek ar 0 atomāro LIFO rindas iekļaušanu, laika noilgums atkārtoti izmanto 4 KB laika ritni, un 1 Hz āķis atgūst segmentētās rindkopas brīvos blokus.

## Funkciju vārti

- Noklusējuma būve (tukšas īpašības): kanāli, bloķējošie un asinhronie galapunkti, maršrutēšana, gaidīšanas grupas, vienreizējie kanāli un slēgšanas translācija.
- `rt` (nav noklusējuma): ieviests [hio_exec](https://docs.rs/hio_exec); asinhronajiem galapunktiem pievienoti `send_timeout`, `recv_timeout` kā arī `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` un UI modināšanas vārti.
- `spin-stats` (nav noklusējuma): vītnes lokālie izvēles skaitītāji (`spin_stat::Stats`, `take` un `record_*`) un `hio_queue/spin-stats` pārraide; maršrutētājs reģistrē spraugu izpētes reižu skaitu katram vītnēm; ja nav iespējots, skaitīšanas izmaksas ir nulle.

`rt` modulis pats par sevi ir `pub(crate)` un netiek publiski atklāts; aktivizējot, caur crate sakni eksportē tikai `TrimSpare`, bet UI modinājuma vārta tiek eksportēta caur `ui_wake` moduli un `ChanUiGate`.

Asinhronie galpunkti nav atkarīgi no `rt`: `send`, `recv` ģenerē bez pakojuma future, `send_with_timer`, `recv_with_timer` pieņem jebkuru laika mērīšanas future.

## Failu izkārtojums

- `src/lib.rs`: moduļu deklarācijas, galpunktu un kļūdu tipu pāreksportēšana, kā arī `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` apvienotais trait.
- `src/error.rs`: kanāla operāciju un laika noilguma kļūdu tipi.
- `src/block_tx.rs`: bloķējošie sūtītāji `Tx`, `MTx` un `WeakTx`.
- `src/block_rx.rs`: bloķējošie saņēmēji `Rx`, `MRx`, `WeakRx` un iteratora skati.
- `src/async_tx.rs`: asinhronie sūtītāji `AsyncTx`, `MAsyncTx` un bez pakojuma sūtīšanas future `SendFut`.
- `src/async_rx.rs`: asinhronie saņēmēji `AsyncRx`, `MAsyncRx` un bez pakojuma saņemšanas future `RecvFut`.
- `src/local.rs`: viena dzīmeslaidas galpunkti `LocalTx`, `LocalRx` un `!Send` future `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: viena ražotāja viena patērētāja konstruētājs, kā arī `Ring`, `One`, `Seg` tipu alias.
- `src/mpsc.rs`: vairāku ražotāju un viena patērētāja konstruktori, kā arī veidu `Ring`, `One`, `Seg`, `SegFifo` un `Null` aliasi.
- `src/mpmc.rs`: vairāku ražotāju un vairāku patērētāju konstruktori, kā arī veidu `Ring`, `One`, `Seg`, `SegFifo` un `Null` aliasi.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statisko tipu definīcijas.
- `src/shared.rs`: `ChanShared` kodols, kas ar 128 baitu kešas rindu atdala rindkopu no auklā norāžu skaitītāja.
- `src/wait/`: gaidīšanas reģistrs `WaitReg`, blokējošs mezgls `BlockNode`, asinhronais mezgls `WaitNode`, ko var piefiksēt nākotnē, un iekļautais `SingleWait`.
- `src/wait_multi.rs`: daudzu gaidītāju reģistrs `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` un `SelectRx`, ieskaitot asinhrono ieejas punktu un slotu ievadīšanu.
- `src/typed.rs`: `Select` monomorfsais tipa apvalks `TypedSelect` un `TypedToken`, ar tipa parametru kompilācijas laikā fiksējot saņēmēju.
- `src/sel_state.rs`: `Select` un `Multiplex` kopīgā bezslēdžu ierašanās bitu karte un gaidīšanas stāvoklis.
- `src/mux.rs`: svaru noteikta partijas iztukšošanas `Multiplex`, `Mux` un `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: viencipari kanāli `OneshotTx`, `OneshotRx` un kodolu pulks `OneshotPool`.
- `src/null.rs`: nulles buferēta aizvērtā plašsaziņas rindkopas `NullQueue` un `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` un `WaitGuard`.
- `src/stream.rs`: laika sacīkstes palīgi un atkārtoti izmantojamie `AsyncStream`, `AsyncSink` apkopotie stāvokļi.
- `src/rt.rs`: privāts modulis zem `rt` iespējas, nodrošina `TrimSpare` un tukšo bloku atgriešanas āķi; caur crate sakni eksportē tikai `TrimSpare`.
- `src/ui_wake.rs`: `rt` funkcijas ietvaros vienpusējā malas UI modināšanas vārti `ChanUiGate`, kas atkārtoti izmanto [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) moduļa `SleepGate`.
- `src/spin_stat.rs`: vītnes lokālo izvēles skaitīšanas modulis īpašības `spin-stats` ietvaros (`Stats`, `take` un `record_*`).
- `examples/basic.rs`: pilns bloķējošās maršrutēšanas un pārejas no bloķējošās uz asinhrono demonstrējums.
- `examples/typed_select.rs`: vienāda tipa kanālu `TypedSelect` bloķējošās maršrutēšanas demonstrējums.
- `examples/mem_audit.rs`: brīvu kanālu pastāvīgās atmiņas statistika, kas atskaitās alokēšanas notikumus trijos posmos: pēc konstruēšanas, pēc vienas sūtīšanas un pēc iztukšošanas.

## Lietošana un interfeiss

Nākamais pilnais piemērs atbilst `examples/basic.rs`:

```rust
//! hio_chan bloķējošā un asinhronā jauktā izmantošana, Select maršrutēšana un rt laika noilgums.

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
  // 1. Bloķējošs MPSC un starp OS dzīmeslaidēm vairāku kanālu Select.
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

  // 2. Bloķējošs ražotājs -> asinhrons hio_exec saņēmējs ar 4 KB laika ritnes laika noilgumu.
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

Demonstrējuma izvade satur divas rīkas: `blocking select received: ["alpha", "beta"]` (kārta ir atkarīga no divu ražotāju dzīmeslaidešu secības) un `hybrid async value: 42`. Otrajai daļai ir jāaktivizē `rt` funkcija.

### Konstruētāji

`hio_chan::spsc`, `mpsc`, `mpmc` katrs eksportē šādas funkcijas:

- `bounded_block(cap)`: ierobežots gredzens ar bloķējošu sūtītāju un bloķējošu saņēmēju.
- `bounded_async(cap)`: ierobežots gredzens ar asinhronu sūtītāju un asinhronu saņēmēju.
- `bounded_block_async(cap)`: ierobežots gredzens ar bloķējošu sūtītāju un asinhronu saņēmēju.
- `bounded_async_block(cap)`: ierobežots gredzens ar asinhronu sūtītāju un bloķējošu saņēmēju.
- `one_block()`, `one_async()`: kapacitātes 1 nodošanas rindkopas.
- `unbounded_block()`, `unbounded_async()`: neierobežota segmentēta rindkopas.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: neierobežotas segmentētās rindkopas globālā FIFO versija (`SegFifo`), kas ar biļetes numuru garantē saņemšanas secību visiem ražotājiem un pēc rokturu pārvietošanas starp dzīmeslaidēm; izmaksas par to, ka daudzi ražotāji koplieto vienu biļetes numura rindu. `mpmc` un `mpsc` to abi piedāvā.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` un `mpsc` viena dzīmeslaidas kanāli, kas atgriež `LocalTx` un `LocalRx`.
- `mpsc` un `mpmc` turklāt piedāvā `null_block()`, `null_async()`: aizvērtā plašsaziņas kanāli, kas atgriež `CloseHandle` un saņēmēju.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` un `new::<F, S, R>()`: galapunkta konstruēšana no pielāgotas `Flavor`; `build_sc` piespiedu izmanto modinājuma protokolu abos galos.

Konstruktors atgriež galapunkta pāra pārdēvējumus: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` un `AsyncBlockPair<F>`; `spsc` un `mpsc` papildus piedāvā tajā pašā šķiedrā `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` un `mpsc::unbounded_local_async()` `Seg` ir pēc ražotāja dzīmeslaidēm sadalīta neierobežota rindkopas: viena ražotāja dzīmeslaide iekšienē sūtīšana ir stingri FIFO, starp dažādiem ražotājiem nav secības garantijas. Sadalīšana ir balstīta uz dzīmeslaide, nevis sūtīšanas rokturi, tāpēc, pārvietojot `MTx` vai `MAsyncTx` rokturi uz citu dzīmeslaidi, šī roktura iepriekšējās ziņas var tikt saņeltas vēlāk nekā jaunās dzīmeslaide sūtītās ziņas. Ja pēc dzīmeslaides pārvietošanas jāturpina viena roktura secība, atstājiet šo rokturi fiksēti vienā dzīmeslaidē vai sinhronizējiet sūtīšanu pats.

Ja nepieciešama globālā secība, izmantojiet `mpsc::unbounded_block_fifo()` vai `mpsc::unbounded_async_fifo()` (`SegFifo`): tas saglabā vienu biļetes ķēdi, saņēmējs saņem visus ražotāju ziņas sūtīšanas secībā, un rokturu pārvietošana starp dzīmeslaidēm nerada haosu; izmaksas par to, ka daudzi ražotāji, sūtot katru ziņu, konkurent par to pašu biļetes keša rindu, un caurlaida samazinās, pieaugot ražotāju skaitam. Ja prioritāte ir caurlaida un secība tiek balstīta tikai viena dzīmeslaide iekšienē, izmantojiet noklusēto `Seg`.

`mpmc::unbounded_block()` un `mpmc::unbounded_async()` `Seg` ir līdzīgi pēc ražotāja dzīmeslaidēm sadalīta: 16 neatkarīgas `MpmcSeg` bēgu katras apstrādā vairākus ražotājus un vairākus patērētājus, patērētāji starp bēgiem veic rotācijas skenēšanu. Viens ražotāja dzīmeslaide iekšienē ir FIFO, starp dažādiem ražotājiem nav secības; rokturu pārvietošana starp dzīmeslaidēm ietekmē tāpat kā `mpsc`. Ja vajag viena roktura starp dzīmeslaidēm secību vai globālu biļetes secību, izmantojiet `mpmc::unbounded_block_fifo()` vai `mpmc::unbounded_async_fifo()` (`SegFifo`), kas atgriežas pie viena `tail`/`head` ķēdes, izmaksas par to, ka visas dzīmeslaides konkurent par to pašu biļetes rindu.

Abām noklusētajām `Seg` 16 bēgu tiek uzstādītas pēc vajadzības, katra kešoj tikai 1 / 2 rezerves blokus; tukša kanāla pastāvīgā atmiņa ir aptuveni 1,2 KB (MPSC) un 0,9 KB (MPMC), viena bēga `SegFifo` aptuveni 2,0 KB un 1,4 KB (`u64` slodze). Neizmantotas bēgu neatvelk ziņu blokus; katras ražotāja bēgu pirmreizējā sūtīšana uzstāda apvalku un atvelk pirmo bloku (`u64` gadījumā apvalks 512 B, bloki 2072 / 1024 B); patērētāji skenē pēc `used` bitu kartes, un viens ražotājs augstāk numurētā bēgu izpētī tikai vienu. Ja kanālu ir daudz, bet sūtīšanas dzīmeslaide maz, dodiet priekšroku `Ring` vai `SegFifo`.

### Bloķējošie galpunkti

`Tx` un `MTx` nodrošina `try_send`, `send`, `send_timeout`, `send_batch` un `send_batch_vec`; `Rx` un `MRx` nodrošina `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Abi gali piedāvā `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` stāvokļa vaicājumus; `into_async` pārveido uz asinhrono galpunktu. `MTx`, `MRx` `downgrade` dod `WeakTx`, `WeakRx` – vāji rokturi nepagarina kanāla mūžu.

### Asinhronie galpunkti

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` nodrošina `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, kā arī `send_with_timer`, `recv_with_timer`. Aktivizējot `rt`, papildus pieejami `send_timeout`, `recv_timeout`, `bind_ui_wake` un `register_reclaim`. `MAsyncTx` un `MAsyncRx` metodes `downgrade` dod `WeakAsyncTx` un `WeakAsyncRx`; vājie rokas nepailgina kanāla dzīves ilgumu.

`AsyncTx` un `AsyncRx` izmanto vienas gaidīšanas spraugas reģistru; `send`, `recv` un to laika mērīšanas varianti ekskluzīvi aizņem `&mut self`, tādēļ vienam galapunktam var būt tikai viens apturēts future; `MAsyncTx` un `MAsyncRx` izmanto vairāku gaidītāju reģistru, joprojām `&self`, un var gaidīt paralēli.

`AsyncStream` un `AsyncSink` konstruēšanas laikā attiecīgi ekskluzīvi aizņem `AsyncRx` un `AsyncTx` (`new(&mut rx)` un `new(&mut tx)`), saglabājot starp cikliem pārējā future stāvokli, lai select cikls varētu atkārtoti apsekot pārraidi un saņemšanu.

### Viena dzīmeslaidas kanāli

Ja abi gali tiek izmantoti vienā dzīmeslaidē, pamodināšanas protokola barjeras ir tikai izmaksas. Konstruētāji `spsc::bounded_local_async`, `mpsc::bounded_local_async` utt. atgriež `LocalTx`, `LocalRx`, kuru `PhantomData<Rc<()>>` padara galpunktus un `send`, `recv` ģenerētos future par `!Send`; kompilators atteicas pārvietot starp dzīmeslaidēm, un kodols tāpēc izlaiž `sc_fence`, `light_barrier` un apstāšanās malas barjeras.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Vienā dzīmeslaidē var tieši izmantot nebloķējošu sūtīšanu un saņemšanu, maiņu gājienā nekad nenotiek apturēšana.
tx.try_send(1).expect("ir brīva vieta");
assert_eq!(rx.try_recv().expect("iespērts rindā"), 1);

// Gredzena pilnībā izmantotā gadījumā send future reģistrē pamodināšanu un gaida, līdz viena dzīmeslaides otrs gals izņem no rindas.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` piedāvā `try_send`, `send`, `try_send_batch` un stāvokļa vaicājumus; `LocalRx` piedāvā `try_recv`, `recv`, `try_recv_batch` un stāvokļa vaicājumus. `mpsc` `LocalTx` var dublēt vienā dzīmeslaidē ar `clone`; `spsc` `LocalTx` nav dublējams.

Viena dzīmeslaidas galpunkti nepiedāvā bloķējošu sūtīšanu/saņemšanu, `into_blocking`, vājus rokturus, `Select` reģistrāciju un `register_reclaim`: šie interfeisi nodotu kodolu citai dzīmeslaidei vai ieviestu starp dzīmeslaide robežu, kas pretrunā barieru brīvības nosacījumam.

### Pamodināšanas protokols

Starpšķiedru galapunktiem ir divi Dekker malas aizvēršanas ceļi; konstruēšanas laikā atkarībā no platformas un ietilpības tiek izvēlēts viens no diviem (`shared::async_sc` / `shared::async_sc_bounded`; bloķējošie un asinhronie galapunkti ievēro vienu un to pašu noteikumu, un tikai jauktā konstrukcija fiksē bloķējošo galapunktu par asimetrisko variantu):

- Nesimetrisks: karajā ceļā ražotājs veic tikai `light_barrier`; Linux, reģistrējot `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (vai Windows), tas ir `compiler_fence`, t.i., nulle aparatūras barjeras uz katru ziņu; apstāšanās pusi maksā viena procesa līmeņa `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetrisks SC: abi gali starp publicēšanu un izpēti veic vienu `fence(SeqCst)` katrs, aptuveni 7,5 ns uz katru ziņu, taču apstāšanās neprasa procesa līmeņa atsvaidzināšanu.

Asimetriskais risinājums katrai ziņai ietaupa divus žetus, un izmaksas rodas tikai tad, ja patiešām pieturas. Zema pieturēšanās biežuma gadījumā tas ir ātrāks (caurlaides scenārijos −25 %–−44 %), taču intensīvas pieturēšanās gadījumā zaudē 1,5–1,6 reizes (ping-pong forma ar kapacitāti 1). Tāpēc ierobežoto galapunktu noklusējums ir: `cap <= ASYNC_SC_MAX_BOUND` (256) izmanto SC, `cap > 256` un neierobežoti galapunkti izmanto platformas noklusējuma asimetrisko protokolu; `Multiplex` katrai plūsmai izvēlas pusi atbilstoši tās kapacitātei. `chan/rt_*_park` scenārijiem ir `_asym` salīdzināšanas rindas, `chan/rt_*_b100` scenārijiem ir `_sc` salīdzināšanas rindas, un `./tool/benchGuard.js` to mediānas attiecību izmanto, lai apsargātu šīs noteikuma abus galus.

### Maršrutēšana

`Select::new(mode)` izveido izvēlētāju; `add` atgriež `Result<usize, SelectError>`, veiksmes gadījumā nesot spraugas numuru; `remove` atceļ reģistrāciju, bet `active_cnt` uzskaita reģistrētos kanālus. Viens un tas pats saņēmēja galapunkts izvēlētājā aizņem ne vairāk par vienu spraugu; viena gaidītāja (SPSC/MPSC) saņēmējs vienlaikus var būt piesaistīts tikai vienam izvēlētājam; pārkāpjot kādu no prasībām, tiek atgriezts `SelectError::AlreadySelected`, un iepriekšējā piesaiste paliek nemainīga. Vairāku gaidītāju (MPMC) saņēmēju var koplietot vairāki izvēlētāji. Izvēlētājā var reģistrēt ne vairāk par `sel_state::SLOT_CAP` spraugām; pārsniedzot robežu, `add` atgriež `SelectError::Full`; noraidītais `add` neietekmē gatavības bitu vektoru, un reģistrācijas izmaksas nav atkarīgas no jau reģistrēto kanālu skaita.

Bloķējošā gaidīšana izmanto `try_select`, `select`, `select_timeout`; asinhronā gaidīšana izmanto `select_async`, `select_with_timer`; `select_timeout_async` `rt` režīmā atkārtoti izmanto laika ritni. `SelectMode` `Rr`, `Rand`, `Bias` nosaka skenēšanas secību, ja vairāki kanāli vienlaikus ir gatavi.

`SelectToken::slot_idx` nolasī slotu numuru, `recv` no attiecīgā saņēmēja izņem ziņu; ja tokens tiek dekonstruēts, neiekšauts, tiek atbrīvots rezervētais slots.

`state` atgriež `sel_state::SelState`, ko izvēlētājs koplieto ar katru kanālu; citas šķiedras var izmantot to, lai novērotu gaidīšanas stāvokli (`is_waiting_sc`), jo pats izvēlētājs netiek koplietots starp šķiedrām.

Ja vairākiem saņēmējiem ir viens un tas pats veids, var izmantot `TypedSelect`: tas parakstā fiksē saņēmēja veidu, izpildlaikā darbojas kā `Select` ar `SelectMode::Rr` — spraugas, bitkarte, tāpa veida skenēšana un modināšanas protokols ir pilnīgi identiski; veida parametrs tikai kompilācijas laikā noraidē atšķirīga veida saņēmējus. Saskarne ir tāda pati kā `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` režīmā pieejams arī `select_timeout_async`. `TypedToken::slot_idx` norāda spraugu, `recv(&R)` izvelk ziņojumu.

Nākamais demonstrējums atbilst `examples/typed_select.rs`:

```rust
//! Demonstrē tipa fiksēta `TypedSelect` izmantošanu viena veida kanālos.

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

`Multiplex::new()` izveido izomorfu daudzplūsu multiplexeru; `bounded_tx`, `bounded_tx_with_weight` pievieno sūtītāju un atgriež `MTx`. Bloķējošā iztukšošana izmanto `try_recv`, `recv`, `recv_timeout`; asinhronā iztukšošana izmanto `recv_async`, `recv_with_timer`; `recv_timeout_async` `rt` režīmā atkārtoti izmanto laika ritni. Katrs kanāls katrā kārtā iztukšo ne vairāk kā svara ziņas; `DEFAULT_WEIGHT` ir 128.

### Viencipari kanāli

`oneshot::channel()` atgriež `(OneshotTx, OneshotRx)`. Nosūtītājs `send(self, val)` var tikt izsaukts tikai vienu reizi; saņēmējs bloķējoši lasa, izmantojot `try_recv`, `recv` vai `recv_timeout`, vai arī var tikt izmantots tieši kā `Future` vai izsaukt `recv_with_timer` asinhronai gaidīšanai; iespējojot `rt`, pieejami `recv_timeout_async` un `bind_ui_wake`.

`OneshotPool::new(cap)` kešo līdz `cap` kodoliem; `channel()` paņem un pēdējo atdod, nākamie pieprasījumi prioritāri atjauno kešotā kodoli.

### Aizvērtā plašsaziņa

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` atgriež `CloseHandle` un saņēmēju.

`CloseHandle` var klonēt; `tx_cnt` atgriež atlikušo rokturu skaitu, bet `close` eksplíciti patērē pašreizējo rokturi; pārraides roktura `is_closed` norāda, vai visi saņēmēja galapunkti ir aizvērti. Kad tiek atbrīvots pēdējais rokturis, saņēmēja `recv` atgriež aizvēršanas kļūdu.

### Gaidīšanas grupas

`WaitGroup::new`, `with_data`, `with_threshold` izveido gaidīšanas grupu; `guard` izvada `WaitGuard` — iznīcinot sargu, skaitītājs tiek samazināts par vienu; `set_threshold` dinamiski pielāgo modināšanas slieksni; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` nodrošina vaicājumus un gaidīšanu, bet, aktivizējot `rt`, pieejams arī `bind_ui_wake`.

`InlineWaitGroup` ar konstantes ģeneri nosaka slieksni, piedāvā `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` un pats var tikt ielikts struktūrā.

### Atmiņas mērījumi

`examples/mem_audit.rs` uzstāda skaitītāja alokētāju un katram kanāla tipam attēlo trīs precīzas kopa atmiņas alokēšanas notikums: pēc konstruēšanas, pēc vienas ziņas sūtīšanas un pēc iztukšošanas saglabātie rezerves bloki.

```sh
cargo run -p hio_chan --example mem_audit
```

Iekļautās daļas atsevišķi attēlo ar `size_of`. Ierobežotais gredzens un ziņu bloki galvenokārt ir kopa daļa; rokturi un sadalīto bēgu masīvi galvenokārt ir iekļautā daļa.

### Vienoti darījumi un kļūdas

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ļauj ģeneriskajam kodam vienoti apstrādāt tāda paša tipa galpunktus.

Kļūdas ir sadalītas pēc operācijas: `TrySendErr` satur `Full`, `Closed`; `SendErr` norāda, ka visi saņēmēji ir aizvērti; `SendTimeoutErr` satur `Timeout`, `Closed`; `TryRecvErr` satur `Empty`, `Closed`; `RecvErr` norāda, ka visi sūtītāji ir aizvērti; `RecvTimeoutErr` satur `Timeout`, `Closed`. Neizdozušu sūtīšanas kļūdas var atgūt ziņu ar `into_inner`.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
