# hio_chan

Канална библиотека hio: исто језгро беззакључног јечника истовремено пружа блокирајуће и асинхроне крајеве.

Статички тип се одређује при креирању канала; крајеви се могу преусмерити без копије. Чекачки чворови за суспензију и буђење фиксирани су у future-у или оквиру позивајућег стака; уобичајено слање и примање не алоцирају меморију из стуба.

## Перформанси

${ ./bench.md }

## Кључне карактеристике

- Чекачки чворови фиксирани на стубу: `SingleWait` је инлајном уграђен у језгро канала, `WaitNode` директно постоји као поље `RecvFut` и `SendFut`; асинхрона и блокирајућа суспензија деле исти автомат са стањима, пут чекања не користи боксовање.
- Статички тип: `spsc`, `mpsc`, `mpmc` одређују реализацију јечника, кардиналност продукције и консумације и регистар чекања у време компајлирања; ознаке `Single` и `Multi` показују да ли се ручица може клонирати и делити преко нити.
- Блокирајући и асинхрони крајеви су интероперабилни: четири конструктивне комбинације покривају блокирајуће слање/примање, асинхроне слање/примање и хибридно слање/примање; `into_async` и `into_blocking` директно преносе власништво језгра, без копирања података.
- Једнократни канал са једним атомарним читање-промена: `oneshot` користи ознаке одласка слањег и примача за одређивање припадности језгра; завршена операција не извршава атомарну акцију на страни примача; `OneshotPool` поново користи језгра да избегне понављајуће алоцирање.
- Билат затварања: `NullQueue` не преноси поруке, само објављује да су сви слањеги затворени; `CloseHandle` се може клонирати, када се последња ручица ослободи или се изврши експлицитно `close`, примац се буди.
- Компактна група чекања: `WaitGroup` пакује битове чекања, број чуварa и бројач власника у један 64-битни атомарни регистар; `guard` и деконструкција чува извршавају по једну атомарну ажурирање; `InlineWaitGroup` се може директно уградити.
- Primitivi za usmeravanje: `Select` koristi bitmape za registrovanje događaja dolaska na najviše 64 kanala; nakon prekoračenja granice, po potrebi se priključuju reči preliivanja, podržava blokiranje i asinhrono čekanje; kada su aktivni sloti homogeni, celokupna skena se izvršava unutar funkcije jednog stanja. `TypedSelect` u potpisu fiksira tip primajuće strane, a u toku rada koristi isti krug usmeravanja kao `Select`, pri čemu se tip parametri koriste isključivo da bi u fazi kompajliranja odbijala heterogene primajuće strane; `Multiplex` prazni izomorfne kanale prema težini po kanalu.
- Канал у истој нити: `*_local_async` враћа `!Send` крајеве, компајлер гарантује да оба краја остану у истој нити, језгро зато искључује све међуждревне баријере за буђење.
- Изабирате протокол буђења у зависности од платформе и капацитета: при конструисању међунитнских крајњих тачака, протокол се одређује према `barrier::light_barrier_free()` и капацитету; Linux региструје убрзани `membarrier`; на Windows-у велики капацитети и неограничене крајње тачке користе асиметрични протокол „топ пута нула хардверских ограда + једно процесно освежавање са заустављене стране“, док мали капацитети (`cap <= ASYNC_SC_MAX_BOUND`, 256) и остале платформе задржавају симетрични SC; погледајте `shared::async_sc_bounded`.
- Опционална интеграција рунтајма: након укључивања `rt`, буђење у истој језгри улази у LIFO ред са нулом атомика, временски истек поново користи 4KB временски циклус, а хук од 1Hz повлачи слободне блокове сегментног јечника.

## Контрола карактеристика

- Подразумевана изградња (без функција): канали, блокирајуће и асинхроне крајње тачке, избор путање, групе чекања, једнократни канали и објаве затварања
- `rt` (није подразумевано): уводи [hio_exec](https://docs.rs/hio_exec); додаје `send_timeout` и `recv_timeout` за асинхроне крајње тачке, као и `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` и UI врата за буђење
- `spin-stats` (није подразумевано): локални нумератори бирача по нити (`spin_stat::Stats`, `take` и `record_*`) уз прослеђивање `hio_queue/spin-stats`; бирач путање бележи број проба детектовања слотова по нити; када је искључено, трошак бројања је нула

Modul `rt` sam po sebi jeste `pub(crate)` i ne izlaže se spolja; nakon uključivanja, izlaže se samo preko korena krejta `TrimSpare`, a vrata za buđenje UI izlažu se preko modula `ui_wake` i `ChanUiGate`.

Асинхрони крајеви не зависе од `rt`: `send` и `recv` генеришу future без боксовања, `send_with_timer` и `recv_with_timer` прихватају било који future са временом.

## Распоред фајлова

- `src/lib.rs`: декларације модулa, преизвоз крајева и типова грешака, као и јединствени trait-ови `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: типови грешака за операције са каналима и временски истек.
- `src/block_tx.rs`: блокирајући слајући крајеви `Tx`, `MTx` и `WeakTx`.
- `src/block_rx.rs`: блокирајући примајући крајеви `Rx`, `MRx`, `WeakRx` и итератор прикази.
- `src/async_tx.rs`: асинхрони слајући крајеви `AsyncTx`, `MAsyncTx` и слајући future без боксовања `SendFut`.
- `src/async_rx.rs`: асинхрони примајући крајеви `AsyncRx`, `MAsyncRx` и примајући future без боксовања `RecvFut`.
- `src/local.rs`: крајеви у истој нити `LocalTx`, `LocalRx` и `!Send` future-и `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: конструктори за СПСЦ, као и алијаси типова `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: конструктори за више произвођача и једног потрошача, као и алијаси за врсте `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: конструктори за више произвођача и више потрошача, као и алијаси за врсте `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: дефиниције статичких типова `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: језгро `ChanShared`, са изолацијом јечника и хладног бројача референци на 128-бајтном кеш реду.
- `src/wait/`: registracija čekanja `WaitReg`, blokirajući čvor `BlockNode`, asinhroni čvor koji se može fiksirati u budućnosti `WaitNode` i ugrađeni `SingleWait`.
- `src/wait_multi.rs`: регистар више чекача `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` i `SelectRx`, uključuje asinhroni ulaz i implementaciju slota.
- `src/typed.rs`: `TypedSelect` kao ljuska homogenog tipa za `Select` i `TypedToken`, koriste tipove parametre da bi u fazi kompajliranja fiksirali primajuću stranu.
- `src/sel_state.rs`: беззакључна битмапа доласка и стање чекања које деле `Select` и `Multiplex`.
- `src/mux.rs`: `Multiplex` и `Mux` за ишцрпљавање у пакетима са тежином, као и `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: једнократни канали `OneshotTx`, `OneshotRx` и базен језара `OneshotPool`.
- `src/null.rs`: јечник за билат затварања без мења `NullQueue` и `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` и `WaitGuard`.
- `src/stream.rs`: помоћни за временско такмичење и поново кориски стање полицања за `AsyncStream` и `AsyncSink`.
- `src/rt.rs`: privatni modul pod karakteristikom `rt`, pruža `TrimSpare` i hook za oporavak praznih blokova; izlaže se samo preko korena krejta `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate` — prag buđenja UI sa jednim invertom u okviru osobine `rt`, ponovo koristi `SleepGate` iz [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs). |
- `src/spin_stat.rs`: модул за локално бројање бирача по нити у оквиру функције `spin-stats` (`Stats`, `take` и `record_*`).
- `examples/basic.rs`: комплетан приказ блокирајућег избора и претварања блокирајућег у асинхрони.
- `examples/typed_select.rs`: приказ блокирајућег избора за `TypedSelect` на исто-типаним каналима.
- `examples/mem_audit.rs`: мерење сталне меморије слободних канала, пријављивање алокационих догађаја по три категорије: након конструкције, након једног слања и након ишцрпљавања.

## Коришћење и интерфејс

Следећи комплетан пример одговара `examples/basic.rs`:

```rust
//! Приказ хибридног hio_chan са блокирајућим и асинхроним, избором Select и rt истек.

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
  // 1. Блокирајући МПСЦ и мулти-каналски Select преко ОС нити.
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

  // 2. Блокирајући продуцент -> асинхрони hio_exec примајући крај, са 4KB временским циклусом за истек.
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

Приказ исписује две линије: `blocking select received: ["alpha", "beta"]` (редослед зависи од редоследa два продуцентска нита) и `hybrid async value: 42`. Други део захтева укључену карактеристику `rt`.

### Конструктори

Svaki od `hio_chan::spsc`, `mpsc` i `mpmc` izvozi sledeće funkcije:

- `bounded_block(cap)`: ограничени прстен, блокирајући слајући и блокирајући примајући крај.
- `bounded_async(cap)`: ограничени прстен, асинхрони слајући и асинхрони примајући крај.
- `bounded_block_async(cap)`: ограничени прстен, блокирајући слајући и асинхрони примајући крај.
- `bounded_async_block(cap)`: ограничени прстен, асинхрони слајући и блокирајући примајући крај.
- `one_block()`, `one_async()`: јечник за преношење са капацитетом 1.
- `unbounded_block()`, `unbounded_async()`: неограничени сегментни јечник.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: FIFO варијанта неограниченог сегментног јечника (`SegFifo`), који према бројевима тикета гарантује редослед примања преко свих продуцената, као и након померања ручице у другу нит, под ценом да више продуцената деле исти ред тикета. Доступно и у `mpmc` и `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: канали у истој нити за `spsc` и `mpsc`, враћају `LocalTx` и `LocalRx`.
- `mpsc` и `mpmc` имају и `null_block()`, `null_async()`: канали за билат затварања, враћају `CloseHandle` и примајући крај.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` i `new::<F, S, R>()`: konstruišu krajnjice iz prilagođene `Flavor`; `build_sc` nameće protokol buđenja na obe krajnjice.

Konstruktori vraćaju alijase parova krajnjica: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` i `AsyncBlockPair<F>`; `spsc` i `mpsc` dodatno imaju `LocalPair<F>` za isti niti.

`Seg` за `mpsc::unbounded_block()`, `mpsc::unbounded_async()` и `mpsc::unbounded_local_async()` је неограничени јечник подељен у лане по нити продуцента: слање унутар исте нити продуцента је стриктно FIFO, док нема гаранције редоследа између различитих продуцената. Раздвајање се заснива на нити, а не на слајућој ручици, па након померања `MTx` или `MAsyncTx` ручице у другу нит, поруке које та ручица раније послала могу бити примљене касније од порука које нова нит пошаље. Ако је неопходно очување редоследа једне ручице након померања преко нити, требало би да та ручица слаже само из једне нити, или да се слање синхронизује самостално.

Када је потребан глобални редослед, користите `mpsc::unbounded_block_fifo()` или `mpsc::unbounded_async_fifo()` (`SegFifo`): задржава јединствени ланац тикета, примајући крај види поруке свих продуцената у редоследу слања, померање ручице преко нити не узрокује претварање; цена је да више продуцената за сваку поруку конкурирају за исти кеш ред тикета, а пропусна способност опада са бројем продуцената. Ако је пропусна способност први приоритет и ослањате се само на редослед у једној нити, користите подrazumevani `Seg`.

`Seg` za `mpmc::unbounded_block()` i `mpmc::unbounded_async()` takođe se deli po nitu proizvođača: 16 nezavisnih `MpmcSeg` traka, svaka obraduje više proizvođača i više potrošača, a potrošači rotiraju skeniranje između traka. Unutar istog nita proizvođača važi redosled FIFO, a između različitih proizvođača nema redosleda; uticaj pomeranja ručke između nitova je isti kao kod `mpsc`. Kada je potreban redosled jedne ručke između nitova ili globalni redosled karata, koristi se `mpmc::unbounded_block_fifo()` i `mpmc::unbounded_async_fifo()` (`SegFifo`), što se vraća na jedan `tail`/`head` lanac, po cenu da svi nitovi konkurišu za istu liniju karata.

16 лана по подразумеваним `Seg` се инсталирају по потреби, сваки чува 1 / 2 резервна блока; празан канал константно заузима око 1.2 KB (МПСЦ) и 0.9 KB (МПМСЦ), јединствени ланац `SegFifo` око 2.0 KB и 1.4 KB (терет `u64`). Некористене лане не алоцирају блокове порука; сваки ланац продуцента инсталира љуштуру и алоцира први блок тек при првом слању (за `u64` љуштура 512 бајта, блок 2072 / 1024 бајта); консумери скенирају према `used` битмапи, један продуцент у високобројаној лане прогледа само једну. Када има много канала а мало слајућих нити, преферирајте `Ring` или `SegFifo`.

### Блокирајући крајеви

`Tx`, `MTx` nude `try_send`, `send`, `send_timeout`, `send_batch` i `send_batch_vec`; `Rx`, `MRx` nude `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Оба краја имају упите стања: `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` претвара у асинхрони крај. `downgrade` на `MTx` и `MRx` даје `WeakTx` и `WeakRx`; слабе ручице не продужавају живот канала.

### Асинхрони крајеви

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` nude `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, kao i `send_with_timer`, `recv_with_timer`. Nakon uključivanja `rt`, dodatno nude `send_timeout`, `recv_timeout`, `bind_ui_wake` i `register_reclaim`. `downgrade` od `MAsyncTx` i `MAsyncRx` daje `WeakAsyncTx` i `WeakAsyncRx`; slabe reference ne produžavaju životni vek kanala.

`AsyncTx` i `AsyncRx` koriste registar sa jednim slotom čekanja; `send`, `recv` i njihove merene varijante ekskluzivno posuđuju `&mut self`, pa istom kraju može biti dodeljeno samo jedno zadržano future; `MAsyncTx` i `MAsyncRx` koriste registar sa više čekalaca i i dalje posuđuju `&self`, omogućavajući paralelno čekanje. |

`AsyncStream` i `AsyncSink` pri kreiranju ekskluzivno posuđuju odgovarajuće `AsyncRx` i `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), čuvajući stanje futurea između opsijanja, da bi select petlja ponovo opsjivala slanje i primanje. |

### Канали у истој нити

Када се оба краја користе у истој нити, баријере протокола буђења представљају само додатни трошак. Конструктори попут `spsc::bounded_local_async`, `mpsc::bounded_local_async` враћају `LocalTx` и `LocalRx`; њихова `PhantomData<Rc<()>>` чини да крајеви и future-и из `send` и `recv` буду `!Send`, компајлер одбија померање преко нити, а језгро према томе прескаče `sc_fence`, `light_barrier` и баријере на рубу суспензије.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// У истој нити се директно врши неблокирајуће слање и примање; наизменицима се никад не суспендује.
tx.try_send(1).expect("постоји слободно место");
assert_eq!(rx.try_recv().expect("уписано у јечник"), 1);

// Када је прстен пун, send future региструје буђење, чекајући супротног краја у истој нити да извуче.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` нуди `try_send`, `send`, `try_send_batch` и упите стања; `LocalRx` нуди `try_recv`, `recv`, `try_recv_batch` и упите стања. `LocalTx` из `mpsc` може се клонирати у истој нити, док се `spsc` верзија не може клонирати.

Крајеви у истој нити не нуде блокирајуће слање/примање, `into_blocking`, слабе ручице, регистрацију у `Select` и `register_reclaim`: ови интерфејси препуштају језгро другој нити или уводе међунитске границе, што је у супротности са претпоставком без баријера.

### Протокол буђења

Za krajeve između tokova postoje dva puta zatvaranja Dekkerove ivice; pri kreiranju bira se jedan od dva na osnovu platforme i kapaciteta (`shared::async_sc` / `shared::async_sc_bounded`; blokirajući i asinhroni krajevi prate isto pravilo, samo mešovita konstrukcija fiksira blokirajući kraj na asimetričnu varijantu): |

- Асиметрични: на топлим путу продуцент извршава само `light_barrier`; када је Linux регистровао `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (или на Windows), то је `compiler_fence`, односно нула хардверских баријера по поруци; страна суспензије подноси једно процесно-ниво `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Симетрични SC: оба краја извршавају по једну `fence(SeqCst)` између објаве и детекције, око 7.5 ns по поруци, али суспензија не захтева процесно-ниво ажурирање.

Asimetrijski protokol uštedi dve barjere po poruci, a cena se plaća samo prilikom stvarnog parkovanja. Kada je stopa parkovanja niska, on je brži (scenariji propusne moći: −25% do −44%), ali kada je parkovanje gusto, gubi 1,5–1,6× (ping-pong oblik sa kapacitetom 1). Zato je podrazumevana vrednost za ograničene krajnje tačke: `cap <= ASYNC_SC_MAX_BOUND` (256) koristi SC, `cap > 256` i neograničene krajnje tačke koriste podrazumevani asimetrijski protokol platforme; `Multiplex` za svaki tok bira stranu prema sopstvenom kapacitetu. `chan/rt_*_park` scenariji imaju `_asym` uporedne redove, `chan/rt_*_b100` scenariji imaju `_sc` uporedne redove, `./tool/benchGuard.js` koristi njihove medijanske odnose da čuva oba kraja ovog pravila.

### Избор

`Select::new(mode)` kreira selektor; `add` vraća `Result<usize, SelectError>`, uspeh nosi broj slota; `remove` opoziva registraciju, a `active_cnt` broji upisane kanale. Isti primaći kraj može u selektoru zauzeti najviše jedan slot; primaći kraj sa jednim čekaocem (SPSC/MPSC) u istom trenutku može biti vezan za samo jedan selektor; kršenje bilo kog ograničenja vraća `SelectError::AlreadySelected`, a postojeća veza ostaje nepromenjena. Primaći kraj sa više čekalaca (MPMC) mogu biti deljeni između više selektora. Selektor može registrovati najviše `sel_state::SLOT_CAP` slotova; kada se pređe limit, `add` vraća `SelectError::Full`; odbijeni `add` ne menja bitmapu spremnosti, a trošak registracije ne zavisi od broja već registrovanih kanala. |

Блокирајуће чекање користи `try_select`, `select`, `select_timeout`; асинхрона чекања користе `select_async`, `select_with_timer`, `select_timeout_async` поново користи временски циклус под `rt`. `Rr`, `Rand`, `Bias` у `SelectMode` одређују редослед скенирања када су више канала истовремено спремна.

`SelectToken::slot_idx` чита број слота, `recv` узима поруку из одговарајућег примајућег краја; ако се token деиницијализује без потрошње, резервисани слот се ослобађа.

`state` vraća `sel_state::SelState` koji dele selektor i svi kanali; drugi tokovi mogu da ga koriste za posmatranje stanja čekanja (`is_waiting_sc`), jer sam selektor nije između-tokovni. |

Када више примаоца има исти тип, може се користити `TypedSelect`: он у сигнатури фиксира тип примаоца, а у време извршавања представља `Select` који користи `SelectMode::Rr`; слотови, битмап, претрага истог типа и протокол буђења потпуно су исти; параметар типа служи само да на нивоу компајлирања одбије прималаце других типова. Интерфејс је исти као код `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, а уз `rt` постоји и `select_timeout_async`. `TypedToken::slot_idx` даје слот, а `recv(&R)` извлачи поруку.

Следећи приказ одговара `examples/typed_select.rs`:

```rust
//! Demonstracija korišćenja `TypedSelect` sa fiksiranim tipom na kanalima istog razreda. |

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

`Multiplex::new()` креира хомогени мулти-стрим млексер; `bounded_tx` и `bounded_tx_with_weight` повезују слајући крај и враћају `MTx`. Блокирајуће ишцрпљавање користи `try_recv`, `recv`, `recv_timeout`; асинхрно ишцрпљавање користи `recv_async`, `recv_with_timer`; `recv_timeout_async` поново користи временски циклус под `rt`. Сваки канал по циклусу ишцрпљује највише тежину порука; `DEFAULT_WEIGHT` износи 128.

### Једнократни канали

`oneshot::channel()` враћа `(OneshotTx, OneshotRx)`. Саласки `send(self, val)` може се позвати само једном; прималац користи `try_recv`, `recv` и `recv_timeout` за блокирајуће читање, а може се директно користити као `Future` или позвати `recv_with_timer` за асинхрно чекање; када је `rt` омогућен, доступни су `recv_timeout_async` и `bind_ui_wake`.

`OneshotPool::new(cap)` кешира највише `cap` језара; `channel()` узима из кеша и враћа након завршетка, следећи захтеви прво користе кеширана језгра.

### Билат затварања

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` враћају `CloseHandle` и примајући крај.

`CloseHandle` se može klonirati; `tx_cnt` vraća broj preostalih rukoplova, a `close` eksplicitno troši trenutni rukoplov; `is_closed` na rukoplovu slajućeg kraja izveštava da li su svi primaći krajevi prekinuti. Kada se oslobodi poslednji rukoplov, `recv` na primaćem kraju vraća grešku zatvaranja. |

### Групе чекања

`WaitGroup::new`, `with_data` и `with_threshold` креирају групу чекања; `guard` изводи `WaitGuard`, чији деструктор смањује бројач за један; `set_threshold` динамички подешава праг буђења; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` и `wait_async` служе за упит и чекање, а уз `rt` доступан је и `bind_ui_wake`.

`InlineWaitGroup` према константном генеричком параметру задаје праг, нуди `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; може се директно уградити у структуру.

### Мерење меморије

`examples/mem_audit.rs` инсталира бројачевог алоратора и за сваки тип канала исписује три прецизна алокациона догађаја из стуба: након конструкције, након слања једне поруке и резервни блокови који се и даље држе након ишцрпљавања.

```sh
cargo run -p hio_chan --example mem_audit
```

Инлајн део се додатно исписује према `size_of`. Ограничени прстенови и блокови порука првенствено су у стубској меморији, ручице и масиви лана за раздвајање првенствено су инлајн део.

### Јединствене операције и грешке

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` омогућавају генеричком коду да једнолико обрађује крајеве исте врсте.

Грешке се разликују по операцији: `TrySendErr` има `Full` и `Closed`, `SendErr` указује да су сви примајући крајеви затворени, `SendTimeoutErr` има `Timeout` и `Closed`, `TryRecvErr` има `Empty` и `Closed`, `RecvErr` указује да су сви слајући крајеви затворени, `RecvTimeoutErr` има `Timeout` и `Closed`. За сваку грешку неуспесног слања порука се може преузети према `into_inner`.

## Детаљи тестирања перформанси

${ ./bench/detail.md }
