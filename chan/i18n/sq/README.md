# hio_chan

Biblioteka e kanaleve hio: një bërthamë e vetme radhësh pa bllokim ofron njëkohësisht pika bllokuese dhe pika asinkrone.

Lloji statik përcaktohet në krijimin e kanalit; pikat mund të ndryshojnë drejtim me zero-copy. Nyjet e pritjes për parkim dhe zgjim futen fiks te future ose te steka e thirrësit; dërgimi/pranimi i rregullt nuk shpërndan hapësirë në grumbull.

## Vlerësimi i Përfaqësisë

${ ./bench.md }

## Karakteristika kryesore

- Nyje e pritjes e fiksuar në stekë: `SingleWait` vendoset inline në bërthamën e kanalit; `WaitNode` shfaqet direkt si fushë e `RecvFut` dhe `SendFut`; parkimi asinkron dhe parkimi bllokues përdorin të njëjtin automat gjendjesh; rruga e pritjes nuk paketon.
- Llojet statike: `spsc`, `mpsc`, `mpmc` përcaktojnë në kohën e kompilimit zbatimin e radhës, bazën e prodhentëve dhe konsumuesve si dhe regjistron e pritjes; `Single` dhe `Multi` tregojnë nëse dorëza mund të kopjohet dhe të ndahet midis thread-eve.
- Pikat bllokuese dhe asinkrone ndërveprojnë: katër kombinime ndërtimi mbulojnë dërgim/pranim bllokues, asinkron dhe të përzier; `into_async` dhe `into_blocking` transferojnë pronësinë e bërthamës drejtpërdrejt, pa kopjuar të dhënat.
- Kanal i njëherësh i bazuar në lexim-shkrim atomik të vetëm: `oneshot` përdor shenjat e daljes së dërguesit dhe pranuesit për të përcaktuar pronësinë e bërthamës; raundi i përfunduar nuk ka operacion atomik në anën e pranuesit; `OneshotPool` ripërdor bërthamat për të shmangur shpërndarjen e përsëritur.
- Dërgesë mbylljeje: `NullQueue` nuk mbart mesazhe, por thjesht dërgon njoftimin se të gjithë dërguesit mbyllen; `CloseHandle` kopjohet; kur dorëza e fundit çlirohet ose thirret `close` eksplisit, pranuesi zgjohet.
- Grup kompakt pritjeje: `WaitGroup` i mbledh bitet e pritjes, numrin e ruajtësve dhe numëruesin e pronarëve në një fjalë atomike 64-bite; `guard` dhe shkatëllimi i ruajtësit secili kryjnë një përditësim atomik; `InlineWaitGroup` mund të përfshihet direkt brenda strukturës.
- Primitive të rrugëzimit: `Select` regjistron me bitmap ngjarjet e mbërritjes për deri në 64 kanale; përtej këtij, lidh fjalët e derdhjes sipas kërkesës, duke mbështetur pritjen e bllokuar dhe atë asinkrone; kur slotet aktive janë të njëjta, skanimi i plotë i rrotullimit kryhet brenda një funksioni monomorf. `TypedSelect` fikson tipin e pranuesit në nënshkrim; në kohën e ekzekutimit ndjek të njëjtin rrugëzim me rrotullim të `Select`-it dhe përdor parametrin e tipit vetëm për të refuzuar pranues heterogjenë në kohën e kompilimit; `Multiplex` zbraz kanalet izomorfë sipas peshës për kanal.
- Kanale në të njëjtin thread: `*_local_async` kthen pika `!Send`; kompilatori garanton se të dyja anët mbeten në të njëjtin thread; bërthama kështu i mbyll të gjitha gardhat e zgjimit midis bërtheve.
- Zgjidhni protokollin e zgjimit sipas platformës dhe kapacitetit: gjatë ndërtimit të pika fundoreve ndër-fije, protokollin e përcaktojnë `barrier::light_barrier_free()` dhe kapaciteti; Linux regjistron përshpejtimin `membarrier`; në Windows, pika fundore me kapacitet të madh dhe pa kufi përdorin protokollin asimetrik «fence zero-hardware në rrugën e nxehtë + një rifreskim në nivel procesi në anën e ndaluar»; kapacitetet e vogla (`cap <= ASYNC_SC_MAX_BOUND`, 256) dhe platformat e tjera ruajnë SC simetrik, shihni `shared::async_sc_bounded`.
- Integrim opsional me runtime: kur aktivizohet `rt`, zgjimi në të njëjtën bërthamë futet në radhë LIFO me 0 operacione atomike; kohëzgjatjet ripërdojnë rrotën e kohës 4KB; dhe një hook 1Hz rikthen bllokat e lira të radhës segmentore.

## E derës së veçorive

- Ndërtimi parazgjedhor (pa veçori): kanale, pika fundore bllokuese dhe asinkrone, zgjedhja e rrugës, grupet e pritjes, kanalet njëpërdorimëshe dhe transmetimi i mbylljes
- `rt` (jo parazgjedhore): sjell [hio_exec](https://docs.rs/hio_exec); shton `send_timeout`, `recv_timeout` për pikat fundore asinkrone, si dhe `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` dhe portën e zgjimit UI
- `spin-stats` (jo parazgjedhore): numërues lokalë të fijeve për zgjedhësit (`spin_stat::Stats`, `take` dhe `record_*`) dhe përcjell `hio_queue/spin-stats`; zgjedhësi i rrugës regjistron numrin e zbulimeve të pozicioneve sipas fijeve; kur është çaktivizuar parazgjedhurisht, kostoja e numërimit është zero

Vetë moduli `rt` është `pub(crate)` dhe nuk ekspozohet jashtë; pas aktivizimit, eksportohet vetëm `TrimSpare` nga rrënjë e crate, ndërsa porta e zgjimit UI eksportohet përmes modulit `ui_wake` dhe `ChanUiGate`.

Pikat asinkrone nuk varen nga `rt`: `send`, `recv` gjenerojnë futures pa paketim; `send_with_timer`, `recv_with_timer` pranojnë çdo future kohëmatës.

## Struktura e skedarëve

- `src/lib.rs`: shpalljet e moduleve, re-eksporti i tipeve të pikave dhe gabimeve, si dhe traitet e unifikuara `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipet e gabimeve të operacioneve të kanalit dhe kohëzgjatjeve.
- `src/block_tx.rs`: pika bllokuese të dërgimit `Tx`, `MTx` dhe `WeakTx`.
- `src/block_rx.rs`: pika bllokuese të pranimit `Rx`, `MRx`, `WeakRx` dhe pamjet e iterores.
- `src/async_tx.rs`: pika asinkrone të dërgimit `AsyncTx`, `MAsyncTx` dhe future i dërgimit pa paketim `SendFut`.
- `src/async_rx.rs`: pika asinkrone të pranimit `AsyncRx`, `MAsyncRx` dhe future i pranimit pa paketim `RecvFut`.
- `src/local.rs`: pika të njëjta thread `LocalTx`, `LocalRx` dhe futures `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: ndërtues i një prodhent-i një konsumues-i, si dhe aliaset e llojeve `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktorë për shumë prodhues dhe një konsumator, si dhe aliasë për llojet `Ring`, `One`, `Seg`, `SegFifo` dhe `Null`.
- `src/mpmc.rs`: konstruktorë për shumë prodhues dhe shumë konsumatorë, si dhe aliasë për llojet `Ring`, `One`, `Seg`, `SegFifo` dhe `Null`.
- `src/flavor.rs`: përkufizimet e llojeve statike `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: bërthama `ChanShared`, që ndan radhën nga numëruesi i referencave të ftohta me një vijë kashu të 128 byte.
- `src/wait/`: regjistri i pritjes `WaitReg`, nyja e bllokuar `BlockNode`, nyja asinkrone që mund të fiksohet në të ardhmen `WaitNode` dhe `SingleWait` i mbivendosur.
- `src/wait_multi.rs`: regjistri i shumë pritësve `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` dhe `SelectRx`, përfshin hyrjen asinkrone dhe implementimin e slloqeve.
- `src/typed.rs`: qarku i tipit monomorf `TypedSelect` dhe `TypedToken` për `Select`, i cili fikson pranuesin në kohën e kompilimit me parametrin e tipit.
- `src/sel_state.rs`: harta e bitëve e mbërritjes pa bllokim dhe gjendja e pritjes të përbashkëta midis `Select` dhe `Multiplex`.
- `src/mux.rs`: zbrazja e partive e peshuar `Multiplex`, `Mux` dhe `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: kanale të njëherëshe `OneshotTx`, `OneshotRx` dhe grumbull bërthamash `OneshotPool`.
- `src/null.rs`: radha e dërgesës së mbylljes me zero buffer `NullQueue` dhe `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` dhe `WaitGuard`.
- `src/stream.rs`: ndihmësit e garës me koha dhe gjendjet e rrjedhjes së ripërdorshme `AsyncStream`, `AsyncSink` për rrjedhje.
- `src/rt.rs`: moduli privat nën vetinë `rt`, ofron `TrimSpare` dhe kanca rikthimi të blloqeve të lira, eksportohet vetëm `TrimSpare` nga rrënjë e crate.
- `src/ui_wake.rs`: porta e zgjimit të UI me kufi të vetëm anësor `ChanUiGate` nën veçorinë `rt`, ripërdor `SleepGate` nga [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: moduli lokal i fijeve për numërimin e zgjedhësve nën veçorinë `spin-stats` (`Stats`, `take` dhe `record_*`).
- `examples/basic.rs`: demonstrim i plotë i rrugëzimit bllokues dhe kthimit nga bllokuem në asinkron.
- `examples/typed_select.rs`: demonstrim i rrugëzimit bllokues me `TypedSelect` për kanale të njëjta tipi.
- `examples/mem_audit.rs`: numëron memorien e përhershme të kanaleve të lira, raporton ngjarjet e shpërndarjes sipas tre kryesoreve: ndërtim, një dërgim dhe pas zbrazjes.

## Përdorimi dhe ndërfaqja

Shembulli i plotë më poshtë korrespondon me `examples/basic.rs`:

```rust
//! Demonstrim i hio_chan të përzier bllokues dhe asinkron, rrugëzimi Select dhe kohëzgjatjet rt.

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
  // 1. MPSC bllokues dhe Select me shumë kanale midis thread-eve të OS.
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

  // 2. Prodhent bllokues -> ana e pranimit asinkrone hio_exec, me kohëzgjatje rrotë 4KB.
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

Demonstrimi sjell dy rreshta: `blocking select received: ["alpha", "beta"]` (renditja varet nga radha e dy thread-eve prodhuese) dhe `hybrid async value: 42`. Pjesa e dytë kërkon aktivizimin e veçorisë `rt`.

### Ndërtuesit

`hio_chan::spsc`, `mpsc`, `mpmc` eksportojnë secili këto funksione:

- `bounded_block(cap)`: rreth i kufizuar, pika bllokuese të dërgimit dhe të pranimit.
- `bounded_async(cap)`: rreth i kufizuar, pika asinkrone të dërgimit dhe të pranimit.
- `bounded_block_async(cap)`: rreth i kufizuar, pika bllokuese e dërgimit dhe asinkrone e pranimit.
- `bounded_async_block(cap)`: rreth i kufizuar, pika asinkrone e dërgimit dhe bllokuese e pranimit.
- `one_block()`, `one_async()`: radhë dorëzimi me kapacitet 1.
- `unbounded_block()`, `unbounded_async()`: radhë segmentore pa kufizim.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variacioni global FIFO i radhës segmentore pa kufizim (`SegFifo`), që garanton renditjen e pranimit mbi të gjithë prodhentët dhe pas lëvizjes së dorëzës midis thread-eve, me kusht që prodhentët e shumtë të ndajnë të njëjtën vijë biletash. `mpmc` dhe `mpsc` e ofrojnë të dyja.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanale të njëjta thread për `spsc` dhe `mpsc`, kthejnë `LocalTx` dhe `LocalRx`.
- `mpsc` dhe `mpmc` kanë edhe `null_block()`, `null_async()`: kanale dërgese mbylljeje, kthejnë `CloseHandle` dhe anën e pranimit.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` dhe `new::<F, S, R>()`: ndërton pikat nga `Flavor` i personalizuar; `build_sc` detyron protokolli zgjimit në të dya fundit.

Konstruktoret kthejnë alias-e për çiftet e pikave: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` dhe `AsyncBlockPair<F>`; `spsc` dhe `mpsc` kanë edhe `LocalPair<F>` në të njëjtën thread.

`Seg` në `mpsc::unbounded_block()`, `mpsc::unbounded_async()` dhe `mpsc::unbounded_local_async()` është radhë pa kufizim e ndarë sipas thread-it të prodhentit: dërgimet brenda të njëjtit thread prodhent janë rrehatësisht FIFO, ndërsa midis prodhentëve nuk ka garanci renditjeje. Ndarja bëhet sipas thread-it, jo sipas dorëzës së dërgimit, prandaj nëse një dorëzë `MTx` ose `MAsyncTx` lëvizet në thread tjetër, mesazhet e mëparshme të kësaj dorëze mund të priten më vonë se mesazhet e dërguar nga thread-i i ri. Nëse keni nevojë për renditje me dorëzë të vetme pas lëvizjes midis thread-eve, e mbyllni dorëzën në një thread ose sinkronizoni dërgimet vetë.

Për renditje globale përdorni `mpsc::unbounded_block_fifo()` ose `mpsc::unbounded_async_fifo()` (`SegFifo`): mbajnë zinxhirin e vetëm të biletave, ana e pranimit sheh mesazhet e gjithë prodhentëve sipas rendit të dërgimit, lëvizja e dorëzës midis thread-eve nuk e çrregullon renditjen; kushti është që çdo prodhentë dërgon një biletë në të njëjtën vijë kashu, kështu që renditja ulet me numrin e prodhentëve. Për renditje vetëm brenda një thread-i dhe prioritet për renditje, përdorni `Seg` parazgjedhje.

`Seg` në `mpmc::unbounded_block()`, `mpmc::unbounded_async()` është poashtu e ndarë sipas thread-it të prodhentit: 16 vija të pavarura `MpmcSeg` secila trajton prodhentë dhe konsumues të shumtë, konsumuesit rrotullojnë mes vijave. Brenda të njëjtit thread prodhent është FIFO, midis prodhentëve nuk ka renditje; efekti i lëvizjes së dorëzës midis thread-eve është i njëjtë me `mpsc`. Për renditje me dorëzë të vetme midis thread-eve ose renditje globale me biletë, përdorni `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), kthehet te zinxhiri i vetëm `tail`/`head`, kushti është që të gjithë thread-et luftojnë për të njëjtën vijë biletash.

Dy `Seg` parazgjedhje me 16 vija i vendosen sipas kërkesës; secila vijë kashon vetëm 1/2 blloqe rezervë; kanali bosh mban rreth 1.2 KB (MPSC) dhe 0.9 KB (MPMC), vijë e vetme `SegFifo` rreth 2.0 KB dhe 1.4 KB (përmbajtje `u64`). Vijat e papërdorura nuk shpërndajnë blloqe mesazhesh; secila vijë prodhentë vendos kutinë dhe shpërndan bllokun e parë vetëm në dërgimin e parë (nën `u64` kutia 512 byte, blloku 2072/1024 byte); konsumuesi skanon sipas hartës `used`, prodhent i vetëm në vijë me numër të lartë eksploron vetëm njërën. Kanale të shumta dhe thread-e pak dërgimi: prioritet për `Ring` ose `SegFifo`.

### Pikat bllokuese

`Tx` dhe `MTx` ofrojnë `try_send`, `send`, `send_timeout`, `send_batch` dhe `send_batch_vec`; `Rx` dhe `MRx` ofrojnë `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Të dyja anët kanë `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` për pyetje gjendjeje; `into_async` i kthen në pika asinkrone. `downgrade` i `MTx`, `MRx` jep `WeakTx`, `WeakRx`; dorëzat e dobëta nuk e zgjasin jetën e kanalit.

### Pikat asinkrone

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ofrojnë `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, si dhe `send_with_timer`, `recv_with_timer`. Pas aktivizimit të `rt` ka edhe `send_timeout`, `recv_timeout`, `bind_ui_wake` dhe `register_reclaim`. `downgrade` i `MAsyncTx` dhe `MAsyncRx` jep `WeakAsyncTx`, `WeakAsyncRx`; duart e dobëta nuk e zgjatnë jetën e kanalit.

`AsyncTx` dhe `AsyncRx` përdorin regjistër me një slot pritjeje; `send`, `recv` dhe variantet e tyre të kohuara huazojnë ekskluzivisht `&mut self`, prandaj një pikë fundore e njëjtë mund të ketë vetëm një futur të varur; `MAsyncTx` dhe `MAsyncRx` përdorin regjistër me shumë presës, ende `&self`, mund të presin në paralel.

`AsyncStream` dhe `AsyncSink` gjatë ndërtimit huazojnë ekskluzivisht `AsyncRx` dhe `AsyncTx` përkatësisht (`new(&mut rx)`, `new(&mut tx)`), ruajnë gjendjen e futurit që kalon nëpër rrotullime, për të përsëritur rrotullimin e dërgimit dhe marrjes në cirklin select.

### Kanale të njëjta thread

Kur të dyja anët përdoren në të njëjtin thread, gardhat e protokolit të zgjimit janë vetëm kusht. Ndërtuesit si `spsc::bounded_local_async`, `mpsc::bounded_local_async` kthejnë `LocalTx`, `LocalRx`; `PhantomData<Rc<()>>` i bën pikat dhe futures e gjeneruara nga `send`, `recv` të jenë `!Send`; kompilatori e detyron lëvizjen midis thread-eve, bërthama kështu i kalon `sc_fence`, `light_barrier` dhe gardhat e anës së parkimit.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Brenda të njëjtit thread dërgimi/pranimi direkt pa bllokim; kur kryhen në mënyrë alternative, asnjëherë nuk parkohen.
tx.try_send(1).expect("ka vend");
assert_eq!(rx.try_recv().expect("në radhë"), 1);

// Kur rrethi është i plotë, future i dërgimit regjistron zgjim, pret që ana e kundërt në të njëjtin thread të zbrazë.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ofron `try_send`, `send`, `try_send_batch` dhe pyetje gjendjeje; `LocalRx` ofron `try_recv`, `recv`, `try_recv_batch` dhe pyetje gjendjeje. `LocalTx` i `mpsc` kopjohet brenda të njëjtit thread; `LocalTx` i `spsc` nuk kopjohet.

Pikat e njëjta thread nuk ofrojnë dërgim/pranim bllokues, `into_blocking`, dorëza të dobëta, regjistrim `Select` dhe `register_reclaim`: këto ndërfaqe i dorëzojnë bërthamën thread tjetër ose sjellin kufi midis thread-eve, duke u përmbledhur me parakushtin pa gardha.

### Protokolli i zgjimit

Pikat fundore ndër-skedash kanë dy rrugë mbylljeje të kufit Dekker; gjatë ndërtimit zgjidhet një nga dy sipas platformës dhe kapacitetit (`shared::async_sc` / `shared::async_sc_bounded`; pika fundore bllokuese dhe asinkrone ndjekin të njëjtin rregull, vetëm ndërtimi i përzier fik anën bllokuese te kufi i asimetrik):

- Asimetrik: në rrugën e nxehtë prodhentë bëjnë vetëm `light_barrier`; kur në Linux është regjistruar `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ose Windows) është `compiler_fence`, pra zero gardha harduerik për mesazh; ana e parkimit paguan një herë `heavy_barrier` proces-nivellë (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetrik SC: të dyja anët ekzekutojnë një herë `fence(SeqCst)` mes publikimit dhe eksplorimit; rreth 7.5 ns për mesazh, por parkimi nuk kërkon rifreskim proces-nivellë.

Skema asimetrike përfiton dy barriera për çdo mesazh; kostoja materializohet vetëm kur ndodh parkim i vërtetë. Kur frekuenca e parkimit është e ulët, është më e shpejtë (scenat e fluksit −25% −44%), por kur parkimi është i dendur humbet 1.5–1.6 herë (model ping-pong me kapacitet 1). Prandaj, vlera default për skajet e kufizuara është: `cap <= ASYNC_SC_MAX_BOUND` (256) → SC, `cap > 256` dhe skajet e pakufizuara → protokollin asimetrik default të platformës; `Multiplex` zgjedh anën për çdo rrjedhje sipas kapacitetit të vetë. Skenat `chan/rt_*_park` kanë rreshe krahasuese `_asym`, skenat `chan/rt_*_b100` kanë rreshe krahasuese `_sc`, dhe `./tool/benchGuard.js` i mbulon të dyja anët e kësaj rregulle duke përdorur mesataren e raporteve të tyre.

### Rrugëzim

`Select::new(mode)` krijon selectorin; `add` kthen `Result<usize, SelectError>`, me sukses bart numrin e slotit; `remove` anullon regjistrimin, `active_cnt` numëron kanalet e regjistruara. E njëjta anë marrëse zë më së shumti një slot te selectori; ana marrëse me një presës (SPSC/MPSC) mund të lidhet me vetëm një selector në të njëjtën kohë; violimi i çdo kufizimi kthen `SelectError::AlreadySelected`, lidhja origjinale mbetet e paprekur. Anë marrëse me shumë presës (MPMC) mund të ndahet nga shumë selectore. Selectori regjistron më së shumti `sel_state::SLOT_CAP` slot; kur tejkalojë, `add` kthen `SelectError::Full`; `add` e refuzuar s'ndryshon hartën e gatishmërisë, kostoja e regjistrimit është e pavarur nga numri i kanaleve të regjistruara.

Pritja bllokuese përdor `try_select`, `select`, `select_timeout`; pritja asinkrone përdor `select_async`, `select_with_timer`; `select_timeout_async` në `rt` ripërdor rrotën e kohës. `Rr`, `Rand`, `Bias` të `SelectMode` vendosin renditjen e skanimit kur shumë kanale janë gati njëkohësisht.

`SelectToken::slot_idx` lexon numrin e slotit; `recv` nxerr mesazhin nga ana e pranimit korresponduese; token i pakonsumuar që i shkatërron liron slotin e zënë paraprakisht.

`state` kthen `sel_state::SelState` të ndarë mes selectorit dhe secilit kanal; skeda tjetër mund ta përdorë për të vërejtur gjendjen e pritjes (`is_waiting_sc`), pasi selectori vetë nuk kalon ndër skeda.

Kur disa pika fundore marrëse kanë të njëjtin lloj, mund të përdoret `TypedSelect`: ai fikson llojin e pika fundoreve marrëse në nënshkrim; në kohën e ekzekutimit thjesht përdor `Select` me `SelectMode::Rr`, me pozicione, bitmape, skanimi i llojeve të njëjta dhe protokollin e zgjimit plotësisht të njëjtë; parametri i llojit vetëm refuzon në kohën e kompilimit pikat fundore marrëse të llojeve të ndryshme. Interfacci është i njëjtë me `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; nën `rt` ofrohet edhe `select_timeout_async`. `TypedToken::slot_idx` jep pozicionin, ndërsa `recv(&R)` nxjerr mesazhin.

Demonstrimi më poshtë korrespondon me `examples/typed_select.rs`:

```rust
//! Demonstron përdorimin e `TypedSelect` me lloj fiks mbi kanalet e njëjtit lloj.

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

`Multiplex::new()` krijon multiplexer me shumë rryma izomorfë; `bounded_tx` dhe `bounded_tx_with_weight` lidhin anët e dërgimit dhe kthejnë `MTx`. Zbrazja bllokuese përdor `try_recv`, `recv`, `recv_timeout`; zbrazja asinkrone përdor `recv_async`, `recv_with_timer`; `recv_timeout_async` në `rt` ripërdor rrotën e kohës. Çdo kanal çdo raund zbraz deri në peshën e mesazheve; `DEFAULT_WEIGHT` është 128.

### Kanale të njëherëshe

`oneshot::channel()` kthen `(OneshotTx, OneshotRx)`. Pika fundore dërguese `send(self, val)` mund të thirret vetëm një herë; pika fundore marrëse përdor `try_recv`, `recv`, `recv_timeout` për lexim bllokues, ose mund të përdoret drejtpërdrejt si `Future` ose të thërrajë `recv_with_timer` për pritje asinkrone; kur aktivizohet `rt`, ofrohen `recv_timeout_async` dhe `bind_ui_wake`.

`OneshotPool::new(cap)` kashon deri në `cap` bërthama; `channel()` merr dhe i kthen pas përfundimit; kërkesat e mëvonshme ripërdojnë bërthamat e kashuara me prioritet.

### Dërgesë mbylljeje

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` kthejnë `CloseHandle` dhe anën e pranimit.

`CloseHandle` mund të klonohet; `tx_cnt` kthen numrin e mbetur të dritareve, `close` konsumon qartë dritaren aktuale; `is_closed` te dritarja anës dërguese njofton a të gjitha anët marrëse kanë dalë. Kur dritarja e fundme lihet, `recv` te ana marrëse kthen gabim mbylljeje.

### Grupet e pritjes

`WaitGroup::new`, `with_data`, `with_threshold` krijojnë grupe pritjeje; `guard` nxjerr `WaitGuard`, i cili kur shkatërrohet e zvogëlon numërimin me një; `set_threshold` rregullon dinamikisht pragun e zgjimit; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` shërbejnë për të kontrolluar dhe pritur; kur aktivizohet `rt`, ofrohet edhe `bind_ui_wake`.

`InlineWaitGroup` merr pragun si gjeneral konstant; ofron `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; vetë mund të përfshihet brenda strukturës.

### Matja e memorisë

`examples/mem_audit.rs` vendos shpërndarës me numërues; për çdo kanal shtyp tri ngjarje të sakta shpërndarjeje në grumbull: pas ndërtimit, pas dërgimit të një mesazhi dhe bllokat rezervë që mbahen edhe pas zbrazjes.

```sh
cargo run -p hio_chan --example mem_audit
```

Pjesa inline shtypet veçmas me `size_of`. Rrethet e kufizuara dhe bllokat e mesazheve janë kryesisht në grumbull; dorëzat dhe vektorët e vijave të ndara janë kryesisht inline.

### Operacione të unifikuara dhe gabime

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` lejojnë kodin gjeneral të trajtojë pikat e njëjta lloji në mënyrë të unifikuar.

Gabimet dallohen sipas operacionit: `TrySendErr` ka `Full`, `Closed`; `SendErr` tregon se të gjitha anët e pranimit u mbyllën; `SendTimeoutErr` ka `Timeout`, `Closed`; `TryRecvErr` ka `Empty`, `Closed`; `RecvErr` tregon se të gjitha anët e dërgimit u mbyllën; `RecvTimeoutErr` ka `Timeout`, `Closed`. Gabimet e dërgimit të dështuar të gjitha i nxjerrin mesazhin përmes `into_inner`.

## Detajet e Vlerësimit të Performancës

${ ./bench/detail.md }
