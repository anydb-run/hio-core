# hio_chan

hios kanalbibliotek: samma låslösa kökärna tillhandahåller både synkrona och asynkrona ändpunkter.

Den statiska varianten bestäms vid kanalanskapning; ändpunkterna kan byta riktning utan minneskopiering. Väntenoderna för paus och uppväckning fästs i en future eller på anroparens stackram; vanlig sändning och mottagning allokera inget heapminne.

## Prestanda utvärdering

${ ./bench.md }

## Centrala egenskaper

- Stackfastnätade väntenoder: `SingleWait` är inlinad i kanalkärnan; `WaitNode` fungerar direkt som fält i `RecvFut` och `SendFut`; asynkron paus och synkron paus delar samma tillståndsmaskin; väntpågen kräver ingen boxning.
- Statiska varianter: `spsc`, `mpsc`, `mpmc` väljs vid kompileringsfas och bestämmer köimplementation, produktions- och konsumtionsbas samt väntregistrering; `Single` och `Multi` anger om handtag kan klonas och delas mellan trådar.
- Synkrona och asynkrona ändpunkter samspelar: fyra konstruktionskombinationer täcker synkron sänd/mottag, asynkron sänd/mottag och blandad sänd/mottag; `into_async` och `into_blocking` överför kärnans äganderätt direkt utan att kopiera data.
- Engångskanal med enskild atomar läs-skriv: `oneshot` använder sändarens och mottagarens respektive avlusningsflaggor för att bestämma kärnans tillhörighet; en slutförd cykel kräver inga atomara operationer på mottagarsidan; `OneshotPool` återanvänder kärnor för att undvika upprepade allokeringar.
- Stängningsbroadcast: `NullQueue` bär inga meddelanden utan broadcastar att alla sändare stängts; `CloseHandle` kan klonas och den sista handtagets frigivning eller en explicit `close` väcker mottagare.
- Kompakt väntgrupp: `WaitGroup` packar väntbit, vakterantal och ägarantal i ett enskilt 64-bitars atomar ord; `guard` och vakterns destruktör utför var sin atomara uppdatering; `InlineWaitGroup` kan bäddas direkt in.
- Vägvalspriimitiv: `Select` registrerar ankomst händelser för upp till 64 kanaler via bitmapp, kopplar vid behov överflödord när gränsen överskrivs, samt stöder blockering och asynkront väntande; när aktiva slotar har samma typ slutförs hela rundscanningen i en monomorf funktion. `TypedSelect` fixerar mottagartypen i signaturen, kör vid körning samma round-robin-vägval som `Select` och avvisar enbart mottagare av annan typ vid kompileringstid via typparametrar; `Multiplex` töjer kanaler med samma struktur enligt vikt per kanal.
- Samma-tråd-kanaler: `*_local_async` returnerar `!Send`-ändpunkter; kompilatorn garanterar att båda ändarna stannar i samma tråd, varför kärnan stänger alla kärntill-kärnuppväckningsspär.
- Välj väckningsprotokoll efter plattform och kapacitet: vid konstruktion av trådöverskridande ändpunkter bestäms protokollet utifrån `barrier::light_barrier_free()` och kapaciteten. Linux har den accelererade `membarrier` registrerad; på Windows använder ändpunkter med stor kapacitet och obegränsad kapacitet det asymmetriska protokollet "noll hårdvarubarriärer på hot path + en processnivåuppdatering på parkerad sida". För små kapaciteter (`cap <= ASYNC_SC_MAX_BOUND`, 256) och övriga plattformar bibehålls symmetrisk SC, se `shared::async_sc_bounded`.
- Valfri körstidintegration: med `rt` aktiverat, utförs samma-kärnuppväckning med 0 atomara LIFO-inläggning; tidsgräns återanvänder 4KB-tidsronden och en 1 Hz-häck återvinner lediga block i segmenterade köer.

## Funksionsportar

- Standardkonstruktion (inga funktioner): kanaler, blockerande och asynkrona ändpunkter, vägval, väntegrupper, engångskanaler och stängningsbroadcast
- `rt` (ej standard): introducerar [hio_exec](https://docs.rs/hio_exec); lägger till `send_timeout` och `recv_timeout` för asynkrona ändpunkter samt `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` och UI-väckningsgrindar
- `spin-stats` (ej standard): trådlokala väljarräknare (`spin_stat::Stats`, `take` och `record_*`) och vidarebefordrar `hio_queue/spin-stats`; vägväljaren registrerar antalet slottsdetekteringar per tråd. När funktionen är inaktiverad är räkneoverheaden noll

`rt`-modulen är i sig `pub(crate)` och exponeras inte externt; när den är aktiverad exporteras endast `TrimSpare` via crate-roten, medan UI-uppvakningsporten exporteras via `ui_wake`-modulen och `ChanUiGate`.

Asynkrona ändpunkter är oberoende av `rt`: `send` och `recv` genererar boxningsfria futures; `send_with_timer` och `recv_with_timer` accepterar valfri timer-future.

## Filstruktur

- `src/lib.rs`: modulerklaringar, omexport av ändpunkt- och feltyper, samt de unifierade trait:erna `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: feltyper för kanaloperationer och tidsgräns.
- `src/block_tx.rs`: synkrona sändare `Tx`, `MTx` och `WeakTx`.
- `src/block_rx.rs`: synkrona mottagare `Rx`, `MRx`, `WeakRx` och iteratörvyer.
- `src/async_tx.rs`: asynkrona sändare `AsyncTx`, `MAsyncTx` och boxningsfri sändfuture `SendFut`.
- `src/async_rx.rs`: asynkrona mottagare `AsyncRx`, `MAsyncRx` och boxningsfri mottagningsfuture `RecvFut`.
- `src/local.rs`: samma-tråd-ändpunkter `LocalTx`, `LocalRx` samt `!Send`-futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstruktorn för en producerare/en konsument samt variantaliasar `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktorer för flera producenter och en konsument samt typeralias för `Ring`, `One`, `Seg`, `SegFifo` och `Null`.
- `src/mpmc.rs`: konstruktorer för flera producenter och flera konsumenter samt typeralias för `Ring`, `One`, `Seg`, `SegFifo` och `Null`.
- `src/flavor.rs`: definitioner av statiska varianter `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared`-kärnan, med 128-bytes cache line som isolerar kön från kalla referensräknare.
- `src/wait/`: väntregister `WaitReg`, blockernode `BlockNode`, asynkron nod `WaitNode` som kan fästas i en framtida, samt inline-`SingleWait`.
- `src/wait_multi.rs`: väntregistrering för flera väntande `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` och `SelectRx`, med asynkrona ingångspunkter och slottimplementeringar.
- `src/typed.rs`: Enhetliga typskaler för `Select`, `TypedSelect` och `TypedToken`, som fixerar mottagartypen vid kompileringstid med typparametrar.
- `src/sel_state.rs`: låslös ankomstbitmapp och väntstatus delade mellan `Select` och `Multiplex`.
- `src/mux.rs`: viktat satsvis tömmande `Multiplex`, `Mux` och `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: engångskanal `OneshotTx`, `OneshotRx` och kärnpoolen `OneshotPool`.
- `src/null.rs`: buffertfri stängningsbroadckök `NullQueue` och `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` och `WaitGuard`.
- `src/stream.rs`: hjälpare för tidskapplöpning samt återanvändbar pollningsstatus för `AsyncStream` och `AsyncSink`.
- `src/rt.rs`: privat modul under `rt`-funktionen som tillhandahåller `TrimSpare` och återvinningshooks för inaktiva block; endast `TrimSpare` exporteras via crate-roten.
- `src/ui_wake.rs`: `ChanUiGate`, en enkelriktad UI-väckningsgrind under `rt`-egenskapen, återanvänder `SleepGate` från [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul för trådlokala väljarräknare under funktionen `spin-stats` (`Stats`, `take` och `record_*`).
- `examples/basic.rs`: komplett demonstration av synkront urval och övergång från synkron till asynkron.
- `examples/typed_select.rs`: demonstration av synkront urval med `TypedSelect` för homogena kanaler.
- `examples/mem_audit.rs`: mäter permanentminne hos lediga kanaler och rapporterar allokeringstillfällen per konstruktionsfas, enkel sändning och efter tömning.

## Användning och gränssnitt

Följande kompletta exempel motsvarar `examples/basic.rs`:

```rust
//! Demonstrerar hio_chan med blandad synkron/asynkron, Select-urval och rt-tidsgräns.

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
  // 1. Synkron MPSC och flerkanalets Select över OS-trådar.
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

  // 2. Synkron producerare -> asynkron hio_exec-mottagare, med 4KB-tidsronds tidsgräns.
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

Demonstrationen skriver ut två rader: `blocking select received: ["alpha", "beta"]` (ordningen beror på vilken producerartråd som kommer först) och `hybrid async value: 42`. Andra delen kräver att `rt`-egenskapen är aktiverad.

### Konstruktörer

`hio_chan::spsc`, `mpsc`, `mpmc` exporterar respektive följande funktioner:

- `bounded_block(cap)`: begränsad ring, synkron sändare och synkron mottagare.
- `bounded_async(cap)`: begränsad ring, asynkron sändare och asynkron mottagare.
- `bounded_block_async(cap)`: begränsad ring, synkron sändare och asynkron mottagare.
- `bounded_async_block(cap)`: begränsad ring, asynkron sändare och synkron mottagare.
- `one_block()`, `one_async()`: överlämningskö med kapacitet 1.
- `unbounded_block()`, `unbounded_async()`: obegränsad segmenterad kö.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globalt FIFO-variant av obegränsad segmenterad kö (`SegFifo`); sekvensnumrering garanterar mottagningsordning över alla producerare samt efter handtagsövergång mellan trådar, till priset att flera producerare delar en sekvensrad. Både `mpmc` och `mpsc` tillhandahåller denna.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: samma-tråd-kanaler för `spsc` och `mpsc`, returnerar `LocalTx` och `LocalRx`.
- `mpsc` och `mpmc` har även `null_block()`, `null_async()`: stängningsbroadckanal, returnerar `CloseHandle` och mottagare.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` och `new::<F, S, R>()`: konstruerar slutpunkter från anpassad `Flavor`; `build_sc` tvingar på uppvakningsprotokoll för båda ändarna.

Konstruktorerna returnerar aliaser för slutpunktspar: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` och `AsyncBlockPair<F>`; `spsc` och `mpsc` har dessutom `LocalPair<F>` i samma tråd.

`Seg` i `mpsc::unbounded_block()`, `mpsc::unbounded_async()` och `mpsc::unbounded_local_async()` är en obegränsad kö med spår per producerartråd: sändningar inom samma producerartråd är strikt FIFO, men ingen ordning garanteras mellan olika producerare. Spårning baseras på tråd snarare än sändhandtag, så om ett `MTx`- eller `MAsyncTx`-handtag flyttas till en annan tråd kan tidigare meddelanden från det handtag tas emot senare än meddelanden som den nya tråden skickar. För att behålla handtagsordning efter trådövergång, lås handtaget vid en tråd eller synkronisera sändningen själv.

Vill du ha global ordning, använd istället `mpsc::unbounded_block_fifo()` eller `mpsc::unbounded_async_fifo()` (`SegFifo`): den behåller en enda sekvenskedja så mottagaren ser alla producerares meddelanden i sändordning, oavsett handtags övergång mellan trådar; priset är att varje producerare som skickar ett meddelande tävlar om samma sekvens cache line, vilket sänker genomsnittskapaciteten med antalet producerare. För kapacitetsprioritet med bara en-trådordning, använd standard `Seg`.

`Seg` i `mpmc::unbounded_block()` och `mpmc::unbounded_async()` är likaså spårade per producerartråd: 16 oberoende `MpmcSeg`-banor, var och en hanterar flera producerare och konsumenter; konsumenter roterar mellan banorna. Strikt FIFO inom samma producerartråd, ingen ordning mellan olika producerare; handtags övergång mellan trådar har samma effekt som i `mpsc`. För handtagsordning över trådar eller global sekvensordning, använd `mpmc::unbounded_block_fifo()` eller `mpmc::unbounded_async_fifo()` (`SegFifo`), vilket återgår till en enda `tail`/`head`-kedja; priset är att alla trådar tävlar om samma sekvens cache line.

Standard `Seg`-banor (16 st) installeras efter behov med 1–2 reservblock per bana; en tom kanal kräver ca 1,2 KB (MPSC) respektive 0,9 KB (MPMC) permanentminne, medan en `SegFifo`-bana kräver ca 2,0 KB respektive 1,4 KB (med `u64`-last). Oanvända banor allokerar inga meddelandeblock; en producerarbana installeras och får sitt första block först vid den första sändningen (512 bytes skal, 2 072/1 024 bytes block för `u64`). Konsumenten skannar via `used`-bitmapp, och en enskild producerare på en högnumrerad bana kräver bara en skanning. Vid många kanaler med få sändtrådar, föredra `Ring` eller `SegFifo`.

### Synkrona ändpunkter

`Tx` och `MTx` tillhandahåller `try_send`, `send`, `send_timeout`, `send_batch` och `send_batch_vec`; `Rx` och `MRx` tillhandahåller `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` och `iter`.

Båda ändarna har statusfrågor `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` konverterar till asynkron ändpunkt. `downgrade` på `MTx` och `MRx` ger `WeakTx` respektive `WeakRx`; svaga handtag förlänger inte kanalens livslängd.

### Asynkrona ändpunkter

`AsyncTx`, `MAsyncTx`, `AsyncRx` och `MAsyncRx` tillhandahåller `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` samt `send_with_timer` och `recv_with_timer`. När `rt` är aktiverat finns dessutom `send_timeout`, `recv_timeout`, `bind_ui_wake` och `register_reclaim`. `MAsyncTx` respektive `MAsyncRx` `downgrade` ger `WeakAsyncTx` respektive `WeakAsyncRx`; svaga handtag förlänger inte kanalens livslängd.

`AsyncTx` och `AsyncRx` använder ett register med en enda väntplats; `send`, `recv` och deras tidsvarianter lånar exklusivt `&mut self`, vilket innebär att endast ett future kan vara pågående per ände; `MAsyncTx` och `MAsyncRx` använder ett register med flera väntare men använder fortfarande `&self`, vilket tillåter samtidiga väntningar.

`AsyncStream` och `AsyncSink` lånar exklusivt `AsyncRx` respektive `AsyncTx` vid konstruktion (`new(&mut rx)`, `new(&mut tx)`), sparar future-tillståndet över anropsrundor och tillåter select-loopen att upprepade gånger polla för sändning och mottagning.

### Samma-tråd-kanaler

När båda ändarna används i samma tråd är uppväckningsprotokollens spärrar ren kostnad. Konstruktörer som `spsc::bounded_local_async` och `mpsc::bounded_local_async` returnerar `LocalTx` respektive `LocalRx`; deras `PhantomData<Rc<()>>` gör att ändpunktarna och de futures som `send` och `recv` skapar alla är `!Send`, kompilatorn förbjuder trådövergång och kärnan skippar därmed `sc_fence`, `light_barrier` och parkeringssidans spärr.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// I samma tråd kan sändning och mottagning göras icke-blokerande direkt; i vänd tur skickas aldrig paus.
tx.try_send(1).expect("fritt slot");
assert_eq!(rx.try_recv().expect("koad"), 1);

// Vid full ring registreras sänd-future uppväckning; väntar motpart i samma tråd tömmer kön.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` tillhandahåller `try_send`, `send`, `try_send_batch` och statusfrågor; `LocalRx` tillhandahåller `try_recv`, `recv`, `try_recv_batch` och statusfrågor. `LocalTx` i `mpsc` kan `clone`as i samma tråd, medan `spsc`-varianten inte kan klonas.

Samma-tråd-ändpunkter tillhandahåller ingen synkron sänd/mottag, `into_blocking`, svaga handtag, `Select`-registrering eller `register_reclaim`: dessa gränssnitt skulle överlämna kärnan till andra trådar eller införa trådgränser, vilket strider mot förutsättningen att undvika spärrar.

### Uppvakningsprotokoll

Trådövergripande ändar har två vägar för att stänga Dekker-kanten; vid konstruktion väljs en av två baserat på plattform och kapacitet (`shared::async_sc` / `shared::async_sc_bounded`); blockerande ändar och asynkrona ändar följer samma regel, och endast vid blandad konstruktion fixeras den blockerande änden till den asymmetriska kanten:

- Asymmetrisk: i hetvägen utför produceraren bara `light_barrier`; om `MEMBARRIER_CMD_PRIVATE_EXPEDITED` är registrerad på Linux (eller på Windows) är det en `compiler_fence`, dvs noll hårdvaruspär per meddelande; parkeringssidan betalar en processnivå `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrisk SC: båda ändarna utför `fence(SeqCst)` en gång vardera mellan publicering och utforskning, ca 7,5 ns per meddelande, men parkering kräver ingen processnivå uppdatering.

Asymmetriska protokollet sparar två barrärer per meddelande; kostnaden dyrs enbart vid faktisk parkering. Vid låg parkeringsfrekvens är det snabbare (genomsättningsscenarier −25 % −44 %), men vid tät parkering blir det 1,5–1,6 gånger långsammare (ping-pong-form med kapacitet 1). Standardvärdet för begränsade ändpunkter är därför: `cap <= ASYNC_SC_MAX_BOUND` (256) använder SC, `cap > 256` och obegränsade ändpunkter använder plattformens asymmetriska standardprotokoll; `Multiplex` väljer sida per ström utifrån respektive kapacitet. `chan/rt_*_park`-scenarier har `_asym`-jämförelserader, `chan/rt_*_b100`-scenarier har `_sc`-jämförelserader, och `./tool/benchGuard.js` skyddar båda ändar av denna regel med deras mediana förhållande.

### Urval

`Select::new(mode)` skapar en väljare; `add` returnerar `Result<usize, SelectError>` och innehåller platsnumret vid framgång; `remove` avregistrerar posten, medan `active_cnt` räknar de registrerade kanalerna. Samma mottagarände kan uppta högst en plats i väljaren, och en mottagarände med en enda väntare (SPSC/MPSC) kan endast bindas till en väljare åt gången; överträdelse av någon av dessa begränsningar returnerar `SelectError::AlreadySelected`, och den befintliga bindningen förblir oförändrad. Mottagarändar med flera väntare (MPMC) kan delas av flera väljare. Väljaren kan registrera högst `sel_state::SLOT_CAP` platser; om gränsen överskrids returnerar `add` `SelectError::Full`; en avvisad `add` ändrar inte färdighetsbitmönstret, och registreringskostnaden är oberoende av antalet redan registrerade kanaler.

Synkront väntande använder `try_select`, `select`, `select_timeout`; asynkront väntande använder `select_async`, `select_with_timer`; `select_timeout_async` återanvänder tidsronden under `rt`. `SelectMode`-varianterna `Rr`, `Rand`, `Bias` bestämmer skanningsordningen när flera kanaler är redo samtidigt.

`SelectToken::slot_idx` läser ut slotnumret; `recv` hämtar meddelandet från motsvarande mottagare; om token destrueras förbrukat frigörs det reserverade slotet.

`state` returnerar `sel_state::SelState` som väljaren delar med kanalerna; andra trådar kan använda den för att observera väntetillståndet (`is_waiting_sc`), eftersom väljaren i sig inte är trådövergripande.

När flera mottagarändpunkter har samma typ kan `TypedSelect` användas: den fixerar mottagarens typ i signaturen och motsvarar vid körning en `Select` med `SelectMode::Rr` — slott, bitmapp, skanning av enhetliga typer och väckningsprotokoll är helt identiska. Typparametern avser endast att vid kompilering avslå mottagare av annan typ. Gränssnittet är detsamma som `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; med `rt` finns dessutom `select_timeout_async`. `TypedToken::slot_idx` anger slottet, `recv(&R)` hämtar meddelandet.

Följande demonstration motsvarar `examples/typed_select.rs`:

```rust
//! Demonstrerar användning av en typfixerad `TypedSelect` på kanaler av samma typ.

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

`Multiplex::new()` skapar en isomorph flödesmultiplexer; `bounded_tx` och `bounded_tx_with_weight` ansluter sändare och returnerar `MTx`. Synkron tömning använder `try_recv`, `recv`, `recv_timeout`; asynkron tömning använder `recv_async`, `recv_with_timer`; `recv_timeout_async` återanvänder tidsronden under `rt`. Varje kanal töms max viktno meddelanden per runda; `DEFAULT_WEIGHT` är 128.

### Engångskanaler

`oneshot::channel()` returnerar `(OneshotTx, OneshotRx)`. Sändarens `send(self, val)` kan endast anropas en gång; mottagaren läser blockerat med `try_recv`, `recv` och `recv_timeout`, eller kan användas direkt som `Future` samt anropa `recv_with_timer` för asynkron väntan. Med `rt` aktiverat tillhandahålls även `recv_timeout_async` och `bind_ui_wake`.

`OneshotPool::new(cap)` cachar högst `cap` kärnor; `channel()` hämtar en och återger den vid avslut; efterföljande förfrågningar återanvänder preferentiellt cachade kärnor.

### Stängningsbroadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` returnerar `CloseHandle` och mottagare.

`CloseHandle` kan klonas; `tx_cnt` returnerar antalet återstående handtag, och `close` förbrukar explicit det aktuella handtaget; `is_closed` på sändarhandtaget rapporterar om alla mottagarändar har avslutats. När det sista handtaget frigörs returnerar mottagarens `recv` ett stängningsfel.

### Väntgrupper

`WaitGroup::new`, `with_data` och `with_threshold` skapar väntegrupper; `guard` härleder `WaitGuard`, som minskar räknaren vid destruering; `set_threshold` justerar väckningströskeln dynamiskt; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` och `wait_async` används för att fråga status och vänta. Med `rt` aktiverat finns dessutom `bind_ui_wake`.

`InlineWaitGroup` anger tröskel via konstantgeneric, tillhandahåller `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` och kan bäddas in i strukturer.

### Minnesmätning

`examples/mem_audit.rs` installerar en räknande allocator och skriver ut tre exakta heapallokeringstillfällen per kanaltyp: efter konstruktion, efter en meddelandes sändning och reservblock som fortfarande hålls efter tömning.

```sh
cargo run -p hio_chan --example mem_audit
```

Inlinade delar skrivs separat ut via `size_of`. Begränsade ringar och meddelandeblock är främst heapdelar; handtag och spårrader är främst inlinade delar.

### Unifierade operationer och fel

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` möjliggör generisk kod att enhetligt hantera likartade ändpunkter.

Fel skiljs per operation: `TrySendErr` har `Full` och `Closed`; `SendErr` indikerar att alla mottagare stängts; `SendTimeoutErr` har `Timeout` och `Closed`; `TryRecvErr` har `Empty` och `Closed`; `RecvErr` indikerar att alla sändare stängts; `RecvTimeoutErr` har `Timeout` och `Closed`. Sändningsfel kan alltid återhämta meddelandet via `into_inner`.

## Detaljer för prestandaevaluering

${ ./bench/detail.md }
