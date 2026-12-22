# hio_chan

La kanala biblioteko de hio: la sama senŝlosa vortuma kerno samtempe provizas blokajn kaj asinkronajn pintojn.

La statika speco de kanalo decidiĝas je kreado; pintoj povas ŝanĝi direkton sen kopaĵo. Atendantaj nodoj por suspendo kaj veko fiksiĝas aŭ en la estonteco aŭ en la stak-kadro de la vokanto; normala sendo-ricevo ne alocas hejmemoraron.

## Rinda takso

${ ./bench.md }

## Ĉefaj trajtoj

- Stakfiksitaj atendaj nodoj: `SingleWait` estas enliniita en la kanala kerno; `WaitNode` estas rekta kampo de `RecvFut` kaj `SendFut`; asinkrona suspendo kaj blokanta suspendo kompartas la saman ŝtatemajon; la atendvojo ne skatoligas.
- Statikaj specoj: `spsc`, `mpsc`, `mpmc` elektas je kompiltempo la vortuman realigon, la produktan kaj konsuman bazon kaj la atendregistron; `Single` kaj `Multi` indikas ĉu pozoj povas esti dupligataj kaj kompartataj tranfadena.
- Interagado de blokaj kaj asinkronaj pintoj: kvar konstruaj kombinoj kovras blokajn, asinkronajn kaj miksitajn send-ricevojn; `into_async` kaj `into_blocking` rekta transdonas la kerno-posedon, ne kopias datumojn.
- Unufoja kanalo per unufoja atoma lega-ŝanĝa: `oneshot` uzas la forlas-ŝirmilojn de sendanto kaj ricevanto por determini la kernon; finita rondo sur la ricevanta flanko enhavas neniun atomon; `OneshotPool` reuzas kernojn por eviti dublan allokadon.
- Fermo-bastono: `NullQueue` ne portas mesaĝojn, ĝi nur bastonas ke ĉiuj sendantoj jam fermiĝis; `CloseHandle` estas dupligata; la eligo de la lasta pozo aŭ eksplicite `close` vekas la ricevantojn.
- Kompakta atendgrupo: `WaitGroup` metas la atendbiton, gardan nombron kaj posedatan nombron en unuopa 64-bitan atomarmon; `guard` kaj garda malkompono ĉiu faras unu atoman ĝustigon; `InlineWaitGroup` povas esti rekta enmetita.
- Vojelectaj primumoj: `Select` uzas bitumajon por registri alven-eventojn de ĝis 64 kanaloj; post transcendo transflua vorto alkroĉiĝas laŭ bezono; subtenas blokajn kaj asinkronajn atendojn; kiam aktivaj fendoj kongruas je tipo, la tuta runda skanado finiĝas ene de monomorfa funkcio. `TypedSelect` fiksas la tipon de la ricevilo en la signaturo; ekzekte ĝi sekvas la saman rotacian vojelecton kiel `Select`, kaj nur per tipecaj parametroj rifuzas malsamtipajn ricevilojn en la kompiltempo; `Multiplex` malplenigas izomorfajn kanalojn laŭ pezo per kanalo.
- Samfadenaj kanaloj: `*_local_async` redonas `!Send` pintojn; la kompililo garantias ke ambaŭ pintoj restas en la sama fadeno; do la kerno fermas ĉiujn tranukleajn vekajn ŝirmilojn.
- Elektu la vekiĝan protokolon laŭ platformo kaj kapacito: dum konstruado de transĝisaj finpunktoj, la protokolo estas decidata laŭ `barrier::light_barrier_free()` kaj la kapacito. Linux registras akcelitan `membarrier`; sur Windows, grandkapacitaj kaj senlimaj finpunktoj sekvas la asimetrian protokolon «varma vojo sen aparata barilo + unu proceznivela refreŝigo ĉe halto en flankvojo», dum malgrandkapacitaj kazoj (`cap <= ASYNC_SC_MAX_BOUND`, 256) kaj aliaj platformoj konservas simetrian SC; vidu `shared::async_sc_bounded`.
- Elektebla runtime-integriĝo: post aktivo de `rt`, samnuklaj vekoj eniras 0-atomajn LIFO-kovojn; tempo-preoj reuzas 4KB-temporandon; kaj 1Hz-ŝnuro rekolas liberajn blokojn de segmentaj vortumo.

## Trajopordego

- Defaŭlta konstruo (sen ecoj): kanaloj, blokaj kaj asinkronaj finpunktoj, vojaĝelekto, atendgrupoj, unufojaj kanaloj kaj ferma diskonigo.
- `rt` (ne defaŭlta): enkondukas [hio_exec](https://docs.rs/hio_exec); aldonas al asinkronaj finpunktoj `send_timeout` kaj `recv_timeout`, kaj ankaŭ `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` kaj UI-vekiĝan pordon.
- `spin-stats` (ne defaŭlta): ĝisĝisaj elektilejaj nombriloj (`spin_stat::Stats`, `take` kaj `record_*`), kiuj antaŭenigas `hio_queue/spin-stats`; la vojaĝelektilo registras la sondadon de fendoj po ĝisio; kiam la eco estas defaŭlte malŝaltita, la kalkula kosto estas nulo.

La modulo `rt` mem estas `pub(crate)` kaj ne eksteren eksponatas; post ŝalto nur per la crate-radiko eksportatas `TrimSpare`, kaj la UI-vekpordon oni eksportas tra la modulo `ui_wake` kaj `ChanUiGate`.

Asinkronaj pintoj ne dependas de `rt`: `send` kaj `recv` produktas nulskatalajn estontecojn; `send_with_timer` kaj `recv_with_timer` akceptas ajnan ŝtelon estontecon.

## Dosier-aranĝo

- `src/lib.rs`: modulkongruoj, reeksporto de pintoj kaj erartipoj, krome la unuigataj traitoj `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: kanaj operaciaj kaj tempo-preaj erartipoj.
- `src/block_tx.rs`: blokaj sendantoj `Tx`, `MTx` kaj `WeakTx`.
- `src/block_rx.rs`: blokaj ricevantoj `Rx`, `MRx`, `WeakRx` kaj iteraj videtoj.
- `src/async_tx.rs`: asinkronaj sendantoj `AsyncTx`, `MAsyncTx` kaj nulskatala sendanta estonteco `SendFut`.
- `src/async_rx.rs`: asinkronaj ricevantoj `AsyncRx`, `MAsyncRx` kaj nulskatala ricevanta estonteco `RecvFut`.
- `src/local.rs`: samfadenaj pintoj `LocalTx`, `LocalRx` kaj `!Send` estonteco `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: unu-produkta unu-konsuma konstruilo, krome `Ring`, `One`, `Seg` specalioj.
- `src/mpsc.rs`: konstruiloj por pluraj produktantoj kaj unu konsumanto, kaj spec-nomoj `Ring`, `One`, `Seg`, `SegFifo` kaj `Null`.
- `src/mpmc.rs`: konstruiloj por pluraj produktantoj kaj pluraj konsumantoj, kaj spec-nomoj `Ring`, `One`, `Seg`, `SegFifo` kaj `Null`.
- `src/flavor.rs`: difinoj de statikaj specoj `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared` kerno, per 128-bajta kasklinio izolas vortumo kaj malvarman citnombron.
- `src/wait/`: atend-registro `WaitReg`, blok-nodo `BlockNode`, asimila nodo `WaitNode`, kiu fiksiĝeblas ene de estonteco, kaj enlinia `SingleWait`.
- `src/wait_multi.rs`: pluatendanta registro `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` kaj `SelectRx`, kun asimila enirejo kaj ĉelrealigo.
- `src/typed.rs`: la samtipa typesko `TypedSelect` kaj `TypedToken` de `Select`, fiksanta la ricevilon en la kompiltempo per tipecaj parametroj.
- `src/sel_state.rs`: senŝlosa alvena bitampo kaj atenda stato kompartata inter `Select` kaj `Multiplex`.
- `src/mux.rs`: peza batch-malplenigo `Multiplex`, `Mux` kaj `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: unufojaj kanaloj `OneshotTx`, `OneshotRx` kaj kerno-poolo `OneshotPool`.
- `src/null.rs`: nulkushiona fermo-bastona vortumo `NullQueue` kaj `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` kaj `WaitGuard`.
- `src/stream.rs`: ŝtelon-rajaj helptaj funkcioj kaj reuzebla `AsyncStream`, `AsyncSink` enket-stato.
- `src/rt.rs`: privata modulo sub la eco `rt`, provizanta `TrimSpare` kaj la rekupernan hakilon por liberaj blokoj; nur per la crate-radiko eksportatas `TrimSpare`.
- `src/ui_wake.rs`: Sub la trajto `rt`, unudirekta UI-vekiga pordo `ChanUiGate`, kiu rep uzas la `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modulo por ĝisĝisaj elektilejaj nombriloj sub la eco `spin-stats` (`Stats`, `take` kaj `record_*`).
- `examples/basic.rs`: plena demonstrado de blokanta routo kaj bloka al asinkrona transiro.
- `examples/typed_select.rs`: blokanta routo-demonstrado per `TypedSelect` por samaj kanaloj.
- `examples/mem_audit.rs`: statigado de daŭra memoro de liberaj kanaloj, raportante allokad-eventojn laŭ tri punktoj: post konstruo, post unufoja sendo, kaj post malplenigo.

## Uzado kaj interfacoj

La sekva kompleta ekzemplo korespondas al `examples/basic.rs`:

```rust
//! Demonstrado de miksitaj blokaj kaj asinkronaj hio_chan, elektado per Select kaj rt-tempolimoj.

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
  // 1. Bloka MPSC kaj multkanala Select trans operacissistemaj fadenoj.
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

  // 2. Blokaj produktantoj -> asinkrona hio_exec ricevantoj, kun 4KB-temporanda tempo-preo.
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

La demonstrado eldonas du liniojn: `blocking select received: ["alpha", "beta"]` (la ordo dependas de la du produktantaj fadenoj) kaj `hybrid async value: 42`. La dua parto postulas aktivan trajton `rt`.

### Konstruiloj

`hio_chan::spsc`, `mpsc`, `mpmc` ĉiu eksportas la sekvajn funkciojn:

- `bounded_block(cap)`: finita ringo, blokaj sendantoj kaj blokaj ricevantoj.
- `bounded_async(cap)`: finita ringo, asinkronaj sendantoj kaj asinkronaj ricevantoj.
- `bounded_block_async(cap)`: finita ringo, blokaj sendantoj kaj asinkronaj ricevantoj.
- `bounded_async_block(cap)`: finita ringo, asinkronaj sendantoj kaj blokaj ricevantoj.
- `one_block()`, `one_async()`: vortumo de kapacito 1 por transdonado.
- `unbounded_block()`, `unbounded_async()`: malfinitaj segmentaj vortumo.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globala FIFO-varianto de malfinitaj segmentaj vortumo (`SegFifo`); garantas per bileto-numeroj ke la ricevordo restas post ĉiuj produktantoj kaj post tranfadena movo de pozoj; la kosto estas ke multaj produktantoj kompartas unu bileto-linion. `mpmc` kaj `mpsc` ambaŭ provizas.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: samfadenaj kanaloj de `spsc` kaj `mpsc`; redonas `LocalTx` kaj `LocalRx`.
- `mpsc` kaj `mpmc` havas ankaŭ `null_block()`, `null_async()`: fermo-bastona kanalo; redonas `CloseHandle` kaj ricevanton.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` kaj `new::<F, S, R>()`: konstru finpunkton el propra `Flavor`; `build_sc` devigas la vek-protokolon de ambaŭ finoj.

La konstruiloj revenas pseŭdonimojn por finpunkta paroj: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` kaj `AsyncBlockPair<F>`; `spsc` kaj `mpsc` havas krome samfadenaran `LocalPair<F>`.

La `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` kaj `mpsc::unbounded_local_async()` estas per-produktanta-fadeno dividita malfinita vortumo: sendoj ene de unu produktanta fadeno estas strikte FIFO, sed inter diversaj produktantoj ne estas ordo-garantio. La divido bazas sur la fadeno ne sur la send-poza, do post movado de `MTx` aŭ `MAsyncTx` pozo al alia fadeno, la propra antaŭa mesaĝo de tiu pozo povas esti ricevita malfrue ol mesaĝoj elsenditaj de la nova fadeno. Se post tranfadena movo oni bezonas konservi la ordo de unu pozo, oni tenu la pozon fiksitan en unu fadeno por sendado, aŭ sin kunsinkronizu la sendojn.

Kiam globala ordo bezonas, uzu `mpsc::unbounded_block_fifo()` aŭ `mpsc::unbounded_async_fifo()` (`SegFifo`): ĝi konservas unu biletaĉeno, kaj la ricevantoj vidas mesaĝojn de ĉiuj produktantoj en send-ordo; tranfadena movo de pozoj ne kaŭzas malordon. La kosto: ĉiu mesaĝo de multaj produktantoj kunktusas la saman bileta kasklinio, kaj la trafikokapacito malplivalas kun la nombro de produktantoj. Se trafikokapacity prioras kaj nur dependas de ordo ene de unu fadeno, uzu la defaŭltan `Seg`.

La `Seg` de `mpmc::unbounded_block()` kaj `mpmc::unbounded_async()` ankaŭ dividatas per produktanta fadeno: 16 sendependentaj `MpmcSeg` vojoj ĉiu traktas multajn produktantojn kaj konsumantojn; konsumantoj rondskanos inter la vojoj. FIFO ene de unu produktanta fadeno, sed sen ordo inter diversaj produktantoj; la efiko de tranfadena movo de pozoj samas kiel ĉe `mpsc`. Kiam bezonas unupoza tranfadena aŭ globala bileta ordo, uzu `mpmc::unbounded_block_fifo()` aŭ `mpmc::unbounded_async_fifo()` (`SegFifo`), kiu revenas al unuopa `tail`/`head` ĉeno; la kosto estas ke ĉiuj fadenoj kunktusas la saman bileta linion.

La 16 vojoj de la du defaŭltaj `Seg` instalas sin laŭ bezono, ĉiu kaskas nur 1/2 rezervblokojn; malplena kanalo okupas ĉirkaŭ 1.2 KB (MPSC) kaj 0.9 KB (MPMC), unuvoja `SegFifo` ĉirkaŭ 2.0 KB kaj 1.4 KB (`u64` ŝarĝo). Neuzataj vojoj ne alocas mesaĝablokojn; ĉiu produktanta vojo instalas la ŝelon kaj alocas la unuan blokon nur je la unua sendado (kun `u64`: ŝelo 512 bajtoj, bloko 2072 / 1024 bajtoj); konsumantoj skanas laŭ la `used` bitampon, kaj unu produktanto en alta-nombra vojo ankaŭ ekzamenas nur unu. Se multaj kanaloj kaj malmultaj sendantaj fadenoj, prefere `Ring` aŭ `SegFifo`.

### Blokaj pintoj

`Tx` kaj `MTx` provizas `try_send`, `send`, `send_timeout`, `send_batch` kaj `send_batch_vec`; `Rx` kaj `MRx` provizas `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` kaj `iter`.

Ambaŭ pintoj havas `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` por stat-kontrolo; `into_async` transformas al asinkrona pinto. `downgrade` de `MTx`, `MRx` redonas `WeakTx`, `WeakRx`; malfortaj pozoj ne longigas la vivdaŭron de kanalo.

### Asinkronaj pintoj

`AsyncTx`, `MAsyncTx`, `AsyncRx` kaj `MAsyncRx` provizas `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, krome `send_with_timer` kaj `recv_with_timer`. Post ŝalto de `rt` aldonas `send_timeout`, `recv_timeout`, `bind_ui_wake` kaj `register_reclaim`. La `downgrade` de `MAsyncTx` kaj `MAsyncRx` donas `WeakAsyncTx` kaj `WeakAsyncRx`; malfortaj pozoj ne etendas la vivdaŭron de la kanalo.

`AsyncTx` kaj `AsyncRx` uzas registron kun unu atendfendo; `send`, `recv` kaj iliaj tempigaj variaĵoj ekskluzive pruntas `&mut self`, do ĉe la sama fino povas troviĝi nur unu suspendita estonteco; `MAsyncTx` kaj `MAsyncRx` uzas registron kun pluraj atendantoj kaj restas `&self`, do permesas konkuran atendadon.

`AsyncStream` kaj `AsyncSink` dum konstruado respektive ekskluzive pruntas `AsyncRx` kaj `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`); ili konservas la estontecan staton trans interpetoj, por ke la select-ciklo povu ripete interpeti sendadon kaj ricevadon.

### Samfadenaj kanaloj

Kiam ambaŭ pintoj uziĝas en la sama fadeno, la ŝirmiloj de la vekprotokolo estas nur kosto. Konstruiloj kiel `spsc::bounded_local_async` kaj `mpsc::bounded_local_async` redonas `LocalTx`, `LocalRx`, kies `PhantomData<Rc<()>>` faras la pintojn kaj la estontecojn de `send`, `recv` ĉiuj `!Send`; la kompililo rifuzas tranfadenan movadon, kaj la kerno laŭ tio superas `sc_fence`, `light_barrier` kaj la parada-flankaj ŝirmiloj.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Samfadena, rekta ne-bloka sendo-ricevo; ĉe alternado neniam suspendos.
tx.try_send(1).expect("loka libera");
assert_eq!(rx.try_recv().expect("jam en la vortumo"), 1);

// Kiam la ringo estas plena, la send-estonteco registras vekon kaj atendos la samfadenan alian pinton por elvorti.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` provizas `try_send`, `send`, `try_send_batch` kaj stat-kontrolojn; `LocalRx` provizas `try_recv`, `recv`, `try_recv_batch` kaj stat-kontrolojn. `LocalTx` de `mpsc` povas esti `clone`-ita samfadena; `LocalTx` de `spsc` ne.

Samfadenaj pintoj ne provizas blokajn send-ricevojn, `into_blocking`, malfortajn pozojn, `Select`-registron aŭ `register_reclaim`: tiuj interfacoj transdonus la kerno al alia fadeno aŭ enkondukus tranfadan limon, konflikte kun la sen-ŝirmila antaŭkondicio.

### Vekprotokoloj

Interfadenaj finoj havas du vojojn por fermaj Dekker-ligoj; dum konstruado oni elektas unu laŭ platformo kaj kapacito (`shared::async_sc` / `shared::async_sc_bounded`; blokaj kaj asinkronaj finoj sekvas la saman regulon, kaj nur miksa konstruado fiksas la blokan finon al la nesimetria flanko):

- Nesimila: sur la varma vojo la produktanto faras nur `light_barrier`; kiam Linux registris `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (aŭ Windows) ĝi estas `compiler_fence`, do nula harvare ŝirmilo per mesaĝo; la parada flanko pagas unu procezon-nivela `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetria SC: ambaŭ flandoj inter publikigo kaj eksplorado faras unufoje `fence(SeqCst)`; ĉirkaŭ 7.5 ns per mesaĝo, sed la parada flanko ne bezonas procezon-nivelan refreŝigon.

La nesimetri-a skemo ŝparas du bariojn por ĉiu mesaĝo, la kosto aperiĝas nur vere parkinte. Je malalta parki-taso ĝi estas pli rapida (trabor-scenaroj: −25% −44%), sed je ofta parkado ĝi perdas 1,5–1,6 foje (pingpunga formo kun kapacio 1). Do la defaŭlto por limhavaj finpunktoj estas: `cap <= ASYNC_SC_MAX_BOUND` (256) iras per SC, `cap > 256` kaj senlimaj finpunktoj iras per la platform-defaŭlta nesimetri-a protokolo; `Multiplex` elektas flankon por ĉiu fluso laŭ sia propra kapacio. `chan/rt_*_park` scenaroj portas `_asym` kontrol-liniojn, `chan/rt_*_b100` scenaroj portas `_sc` kontrol-liniojn, `./tool/benchGuard.js` gardas ambaŭ randojn de tiu regulo per iliaj medianaj raportoj.

### Ruto

`Select::new(mode)` kreas elektanton; `add` redonas `Result<usize, SelectError>`, kaj ĉe sukceso portas la fendenumeron; `remove` nuligas la registradon, kaj `active_cnt` kalkulas la registritajn kanalojn. La sama ricevanto okupas maksimume unu fendon en la elektanto; ricevanto kun unu atendanto (SPSC/MPSC) povas esti ligita al nur unu elektanto samtempe; rompo de iu ajn el tiuj limigoj redonas `SelectError::AlreadySelected`, kaj la antaŭa ligo restas senŝanĝa. Plur-atendantaj ricevantoj (MPMC) povas esti kundividataj de pluraj elektantoj. Elektanto povas registri maksimume `sel_state::SLOT_CAP` fendojn; se la limo superatas, `add` redonas `SelectError::Full`; rifuzita `add` ne ŝanĝas la pretan bitmapon, kaj la kosto de registrado ne dependas de la nombro jam registritaj kanaloj.

Bloka atendo uzas `try_select`, `select`, `select_timeout`; asinkrona atendo uzas `select_async`, `select_with_timer`; `select_timeout_async` sub `rt` reuzas la temporandon. `Rr`, `Rand`, `Bias` de `SelectMode` decidas la skanon-ordon kiam pluraj kanaloj samtempe pretas.

`SelectToken::slot_idx` legas la skatol-numeron; `recv` prenas la mesaĝon el la koresponda ricevanto; se la token malkomponiĝas nekonsumita, ĝi eldonas la rezervitan skatolon.

`state` redonas la `sel_state::SelState` kundividatan inter la elektanto kaj la kanaloj; aliaj fadenaj povas uzi ĝin por observi la atendan staton (`is_waiting_sc`), ĉar la elektanto mem ne transiras fadenajn limojn.

Kiam pluraj ricevantoj havas la saman tipon, oni povas uzi `TypedSelect`: ĝi fiksas la tipon de ricevanto en sia subskribo; dum funkciado ĝi estas simple `Select` kun `SelectMode::Rr`, kaj la fendoj, bitmapo, skanado de samtipaj elementoj kaj vekiĝa protokolo restas tute identaj; la tipa parametro nur malpermesas heterogenajn ricevantojn dum kompilado. La interfaco estas sama kiel ĉe `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; sub `rt` troviĝas ankaŭ `select_timeout_async`. `TypedToken::slot_idx` donas la fendon, kaj `recv(&R)` elprenas la mesaĝon.

La sekva demonstrado korespondas al `examples/typed_select.rs`:

```rust
//! Montras la uzon de tipo-fiksita `TypedSelect` sur kanaloj de la sama klaso.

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

`Multiplex::new()` kreas izomoran mult-fluan multplexer; `bounded_tx` kaj `bounded_tx_with_weight` alĵetas sendantojn kaj redonas `MTx`. Bloka malplenigo uzas `try_recv`, `recv`, `recv_timeout`; asinkrona malplenigo uzas `recv_async`, `recv_with_timer`; `recv_timeout_async` sub `rt` reuzas la temporandon. Ĉiu kanalo ĉiurande malplenigas maksimume tiom da mesaĝoj kiel la pezo; `DEFAULT_WEIGHT` estas 128.

### Unufojaj kanaloj

`oneshot::channel()` redonas `(OneshotTx, OneshotRx)`. La sendanto povas voki `send(self, val)` nur unufoje; la ricevanto bloke legas per `try_recv`, `recv` aŭ `recv_timeout`, aŭ rekte funkcias kiel `Future` aŭ vokas `recv_with_timer` por asinkrona atendo; kiam `rt` estas aktivigita, disponeblas ankaŭ `recv_timeout_async` kaj `bind_ui_wake`.

`OneshotPool::new(cap)` kaskas ĝis `cap` kernojn; `channel()` prenas kaj post fino redonas; sekvaj petoj prefere reuzas la kaskitajn kernojn.

### Fermo-bastono

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` redonas `CloseHandle` kaj ricevanton.

`CloseHandle` estas klonebla; `tx_cnt` redonas la nombron de restantaj teniloj, kaj `close` eksplicite konsumas la nunan tenilon; `is_closed` de sendanta tenilo raportas, ĉu ĉiuj ricevantoj jam forlasis la kanalon. Kiam la lasta tenilo estas liberigita, `recv` ĉe la ricevanto redonas eraron pri fermo.

### Atendgrupoj

`WaitGroup::new`, `with_data` kaj `with_threshold` kreas atendgrupojn; `guard` derivas `WaitGuard`, kiu malpliigas la nombron per unu dum sia malkonstruo; `set_threshold` dinamike ĝustigas la vekiĝan sojlon; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` kaj `wait_async` servas por esplori kaj atendi; kiam `rt` estas aktivigita, disponeblas ankaŭ `bind_ui_wake`.

`InlineWaitGroup` donas limon per konstanta ĝenerala; provizas `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; mem povas esti enmetita en strukturon.

### Memorma surado

`examples/mem_audit.rs` instalas nombran allokatoron kaj por ĉiu kanala speco eldonas tri precizajn hejm-alkokad-eventojn: post konstruo, post unufoja sendo, kaj la rezervblokoj tenataj post malplenigo.

```sh
cargo run -p hio_chan --example mem_audit
```

La enliniitaj partoj eldonatas aparte per `size_of`. Finitaj ringoj kaj mesaĝablokoj estas ĉefe hejmaj; pozoj kaj dividitaj vojoj-aroj estas ĉefe enliniitaj.

### Unuigaj operacioj kaj eraroj

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permesas al ĝeneralaj kodo unue trakti samajn pintojn.

Eraroj distingiĝas laŭ operacio: `TrySendErr` havas `Full`, `Closed`; `SendErr` indikas ke ĉiuj ricevantoj fermiĝis; `SendTimeoutErr` havas `Timeout`, `Closed`; `TryRecvErr` havas `Empty`, `Closed`; `RecvErr` indikas ke ĉiuj sendantoj fermiĝis; `RecvTimeoutErr` havas `Timeout`, `Closed`. Ĉiuj malsukcesaj send-eraroj permesas preni la mesaĝon per `into_inner`.

## Detaloj de rendimentaj pruvoj

${ ./bench/detail.md }
