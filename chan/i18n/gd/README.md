# hio_chan

Leabharlann chanail hio: bidh an aon chridhe ciùba gun-ruis a' toirt seachad ceann bhadhach is ceann asynch aig an aon àm.

Tha an t-seòrsa staitigeach air a dhearbhadh nuair a chruthaichear canal; faodaidh ceanan ath-stiùradh le gluais niallach. Tha nòid fheithidh airson suidhe is àrach air an suidheachadh air aonad àmhadail no fràm-stac an glaochaidh; chan eil gabhail is cur àbhaisteach a' toirt seachad cuimhne-stair.

## Measadh Coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Nòid fheithidh suidhichte air an stac: tha `SingleWait` air a chur a-steach sa chridhe chanail, tha `WaitNode` a' gabhail pàirt gu dìreach mar fhhaidhle air `RecvFut` is `SendFut`; bidh suidhe asynch is suidhe bhadhach a' roinn an aon fhìor-chlàr staid, chan eil slighe fheithidh a' pacadh.
- Seòrsa staitigeach: bidh `spsc`, `mpsc`, `mpmc` a' taghadh carbad ciùba, àireamh cinneasachaidh is cosnaidh, agus clàradh-fheitheamh aig ìre compile; tha `Single` is `Multi` a' comharrachadh am faod clàran a dhèanamh dhachaig is a roinn eadar snàitheanan.
- Ceangal eadar ceann bhadhach is asynch: bidh ceithir cho-chruinneachadh a' còmhdhach gabhail/cur bhadhach, asynch, is measgaichte; bidh `into_async`, `into_blocking` a' gluasad seilbh a' chridhe gu dìreach, gun dàimheachadh dàta.
- Canal aon-ùine le leugh/sgrìobh atomach aon-uair: bidh `oneshot` a' cleachdadh fianais sgaraidh aig an neach-cuir is an neach-ghabhail gus buaidh a' chridhe a dhearbhadh; chan eil obrachadh atomach aig an neach-ghabhail nuair a tha cuairt air a crìochnachadh; bidh `OneshotPool` a' dhaingnadh a' chridhe gus sgaradh atharrais a sheachnadh.
- Leudachadh dàmhachaidh: chan eil `NullQueue` a' glacadh teachdairean, dìreach a' leudachadh gu bheil gach neach-cuir dùinte; faodaidh `CloseHandle` a dhèanamh dhachaig, nuair a bhios an t-seannar mu dheireadh air a leigeil ma sgaoth no `close` soilleir, thèid an neach-ghabhail a dhèanamh beò.
- Buinn fheithidh teann: tha `WaitGroup` a' pacadh bith feithidh, àireamh dìonaidh, is àireamh uidhir a-steach aig aon ghinear atomach 64-bit; bidh `guard` is dísgeulachd an dìona a' cur an gnìomh ùrachadh atomach aon-uair gach aon; faodar `InlineWaitGroup` a chur a-steach gu dìreach.
- Prìomh-dhìrichean roinneil: bidh `Select` a' clàradh tachartasan ruaidhe air suas ri 64 cnàmh le mapa bit, agus, nuair a dh'fhasas e thar sin, a' ceangal faclan-tar-thar mar a dh'fheumar, le taic do fheitheamh blocaichte is asionc; nuair a tha na slotaichean gnìomhaichte aon-seòrsa, thathar a' crìochnachadh sganadh slàn-roilleach ann an gnìomh monomorphaichte. Bidh `TypedSelect` a' cùm seòrsa an ghabhaidair sa chlàr-sgrìobhaidh, a' leantainn an aon roilleachd-rinnte mar `Select` aig àm-rithit, a' dhiùltadh ghabhadairean de sheòrsa eile aig àm-tomhas le pàramadair-seòrsa a-mhàin; bidh `Multiplex` a' falamhachadh cnàmh co-structa le pàradh gach cnàmh.
- Canal san aon snàthain: bidh `*_local_async` a' tilleadh ceann `!Send`, bidh an compileadair a' dèanamh cinnteach gu bheil an dà cheann a' fuireach san aon snàthain, agus mar sin bidh an cridhe a' dèanamh dhùnadh gach reòiteach àrach eadar-chridh.
- Tagh pròtacal dùsgaidh a rèir an àrd-ùrlair is a' chomais: nuair a chuirear deireadh-tionndaidh eadar-threid ris, thathar a' taghadh a' phròtacail a rèir `barrier::light_barrier_free()` agus a' chomais; air Linux, thathar `membarrier` luathachaidh air a chlàradh; air Windows, bidh deireadh-tionndaidh mòr-chomais is gun chrìoch a' leantainn pròtacal neo-chothromach "fàinne sàbhailteachd gèar neoni air an t-slighe theà + aon ùrachadh aig ìre phròiseis air taobh an stad"; cumaidh comas beag (`cap <= ASYNC_SC_MAX_BOUND`, 256) is àrd-ùrlaran eile ri SC co-chothromach, faic `shared::async_sc_bounded`.
- Co-thaobhadh nan-gnìomh roghainneach: às deidh `rt` a chur an gnìomh, bidh àrach aig an aon chridh a' dol a-steach do chiùban LIFO le 0 atomach, bidh ùine-mhàth a' dhaingnadh cùl-fhaireach 4KB, agus bidh croc 1Hz a' cùl-fhaireachadh blocaichean saor de chiùban roinneil.

## Geata feartan

- Togail àbhaisteach (gun fheartan): seanailean, deireadh-tionndaidh bacadh is neo-chothromach, roghnachd, buidhnean feitheamh, seanailean aon-ùine is craoladh dùnaidh
- `rt` (nach eil àbhaisteach): a' toirt a-steach [hio_exec](https://docs.rs/hio_exec); a' cur `send_timeout` is `recv_timeout` ris an deireadh-tionndaidh neo-chothromach, a bharrachd air `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` is geata dùsgaidh UI
- `spin-stats` (nach eil àbhaisteach): cunntairean roghnaiche pearsanta do threid (`spin_stat::Stats`, `take` is `record_*`) a' cur an dàta air adhart gu `hio_queue/spin-stats`; clàraichidh an roghnaiche àireamh de dh'fheuchainnean slotan gach treid; nuair a tha e dùinte mar àbhaist, chan eil cosgais cunntachaidh ann

Tha am module `rt` fhèin `pub(crate)`, chan eil e fosgailte a-muigh; nuair a bhios e air a chur an gnìomh, chan eil ach a' cur a-mach `TrimSpare` tro thùs an crate, is geata cuairt an UI air a chur a-mach tro mheadhan `ui_wake` is `ChanUiGate`.

Chan eil ceann asynch an urra ri `rt`: bidh `send`, `recv` a' cruthachadh future gun phacadh, bidh `send_with_timer`, `recv_with_timer` a' gabhail ri future ùine sam bith.

## Craobhachaidh faidhle

- `src/lib.rs`: dearbhaidhean modull, ath-eesport seòrsaichean ceann is mearachd, cuideachd `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` trait aon-ghnàthach.
- `src/error.rs`: seòrsaichean mearachd obrachadh canal is ùine-mhàth.
- `src/block_tx.rs`: ceann-cuir bhadhach `Tx`, `MTx` is `WeakTx`.
- `src/block_rx.rs`: ceann-ghabhail bhadhach `Rx`, `MRx`, `WeakRx` is sealladh itiraidair.
- `src/async_tx.rs`: ceann-cuir asynch `AsyncTx`, `MAsyncTx` is future cur gun phacadh `SendFut`.
- `src/async_rx.rs`: ceann-ghabhail asynch `AsyncRx`, `MAsyncRx` is future gabhail gun phacadh `RecvFut`.
- `src/local.rs`: ceann san aon snàthain `LocalTx`, `LocalRx` is future `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: cruthadair aon-chinneasach aon-chosnaiche, cuideachd `Ring`, `One`, `Seg` àireamhan seòrsa.
- `src/mpsc.rs`: cruthaiche iomad-solair-aon-tomhais, a bharrachd air ainmean-altair seòrsa airson `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: cruthaiche iomad-solair-iomad-tomhais, a bharrachd air ainmean-altair seòrsa airson `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: mìneachadh seòrsa staitigeach `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: cridhe `ChanShared`, ag ionndrainn ciùban is àireamh iomraidh fuar le loidhne còcaireachd 128-bhite.
- `src/wait/`: clàran a' feitheamh `WaitReg`, nòid bloca `BlockNode`, nòid asynch sgarraichte san àm ri teachd `WaitNode` is `SingleWait` a-staigh.
- `src/wait_multi.rs`: clàradh iomadh-feithiche `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` is `SelectRx`, le a-steach asynch is cur an gnìomh slata.
- `src/typed.rs`: casg-seòrsa aon-seòrsa do `Select`, `TypedSelect` is `TypedToken`, a' stèidheachadh seòrsa an ghabhaidair aig àm-tomhas le pàramadair-seòrsa.
- `src/sel_state.rs`: mapa-bith tighinn gun-ruis is staid fheithidh roinnte eadar `Select` is `Multiplex`.
- `src/mux.rs`: falamhachadh baileagair cuideamach `Multiplex`, `Mux` is `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: canal aon-ùine `OneshotTx`, `OneshotRx` is bàigh chridhe `OneshotPool`.
- `src/null.rs`: ciùban leudachaidh dàmhachaidh gun bhuafair `NullQueue` is `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` is `WaitGuard`.
- `src/stream.rs`: cuideachadh faraise ùine is staid cùl-fhaireach ath-arrangach `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: module prìobhaideach fo buntainneachd `rt`, a' toirt seachad `TrimSpare` is gathan a' cruinneachadh blocaan suaimhneach, chan eil ach a' cur a-mach `TrimSpare` tro thùs an crate.
- `src/ui_wake.rs`: fo fheart `rt`, geata aon-ghluasaid airson dùsgadh bho UI, `ChanUiGate`, a’ ath-chleachdadh `SleepGate` bho [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul cunntachaidh roghnaiche pearsanta do threid fo fheart `spin-stats` (`Stats`, `take` is `record_*`).
- `examples/basic.rs`: sealladh slàn air tagh-slighe bhadhach is tionndadh bho bhhadhach gu asynch.
- `examples/typed_select.rs`: sealladh tagh-slighe bhadhach airson `TypedSelect` dhan aon sheòrsa canal.
- `examples/mem_audit.rs`: a' tomhas cuimhne-stad chanail saor, a' deas-foillseachadh tachartasan sgaraidh ann an trì pàirtean: cruthachadh, aon chur, is às deidh falamhachadh.

## Cleachdadh is eadar-aghaidh

Is e an eisimplear slàn gu h-ìosal a tha a' freagairt ri `examples/basic.rs`:

```rust
//! Sealladh hio_chan measgaichte bhadhach is asynch, tagh-slighe Select is ùine-mhàth rt.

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
  // 1. MPSC bhadhach is Select iomadh-chanal thar snàitheanan siostam obrachaidh.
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

  // 2. Neach-cinneasach bhadhach -> ceann-ghabhail asynch hio_exec, le ùine-mhàth cùl-fhaireach 4KB.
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

Bidh an t-sealladh a' cur a-mach dà loidhne: `blocking select received: ["alpha", "beta"]` (bidh an t-òrd ag atharrachadh a rèir òrdugh snàitheanan an dà neach-cinneasach) is `hybrid async value: 42`. Feumar an dàrna pàirt le feart `rt`.

### Cruthadairean

Bidh `hio_chan::spsc`, `mpsc`, `mpmc` a' toirt a-mach na gnìomhan a leanas:

- `bounded_block(cap)`: cearcall cuingealaichte, ceann-cuir bhadhach is ceann-ghabhail bhadhach.
- `bounded_async(cap)`: cearcall cuingealaichte, ceann-cuir asynch is ceann-ghabhail asynch.
- `bounded_block_async(cap)`: cearcall cuingealaichte, ceann-cuir bhadhach is ceann-ghabhail asynch.
- `bounded_async_block(cap)`: cearcall cuingealaichte, ceann-cuir asynch is ceann-ghabhail bhadhach.
- `one_block()`, `one_async()`: ciùban dàilichte le comas 1.
- `unbounded_block()`, `unbounded_async()`: ciùban roinneil gun chuingealachadh.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: bogsa FIFO buntainneach dhen chiùban roinneil gun chuingealachadh (`SegFifo`), a' dèanamh cinnteach gu bheil òrdugh ghabhail a' cumail thar gach neach-cinneasach, agus às deidh gluasad clàran eadar snàitheanan, aig cosg roinn aon loidhne-tichead le iomadh neach-cinneasach. Bidh `mpmc` is `mpsc` a' toirt seachad.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canail san aon snàthain do `spsc` is `mpsc`, a' tilleadh `LocalTx` is `LocalRx`.
- Tha `mpsc` is `mpmc` a' toirt seachad `null_block()`, `null_async()` eadhon: canal leudachaidh dàmhachaidh, a' tilleadh `CloseHandle` is ceann-ghabhail.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` is `new::<F, S, R>()`: a' togail ceann-puing bho `Flavor` cuspaireach; tha `build_sc` a' cur an gnìomh phròiseas cuairt air gach ceann.

Tha na cosgalaich a' tilleadh àlleanan paidhir ceann-puing: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` is `AsyncBlockPair<F>`; aig `spsc` is `mpsc` còrr, tha `LocalPair<F>` aig aon thread ann.

Tha `Seg` aig `mpsc::unbounded_block()`, `mpsc::unbounded_async()` is `mpsc::unbounded_local_async()` na chiùban gun chuingealachadh air an roinn a rèir snàthain neach-cinneasach: tha cur san aon snàthain neach-cinneasach gu sàsachd FIFO, chan eil gealltainn òrdha eadar cinneasachaidh eile. Tha an roinneadh stèidhichte air an snàthain seach clàr-cuir, mar sin nuair a ghluaisear clàr `MTx`, `MAsyncTx` gu snàthain eile, faodaidh teachdairean a' chlàir sin fhèin roimhe a bhith nas fhaide na teachdairean a chur an snàthain ùr. Ma tha feum agad air òrdugh aon-chlàir a chumail às deidh gluasad eadar-snàthain, cum an clàr suidhichte air aon snàthain airson cur, no co-chomhanaich cur fhèin.

Nuair a tha òrdugh buntainneach air feum, cleachd `mpsc::unbounded_block_fifo()` no `mpsc::unbounded_async_fifo()` (`SegFifo`): bidh e a' cumail aon sèinn-tichead, chìtear an t-seannar-ghabhail teachdairean gach neach-cinneasach ann an òrdugh an cur, gun bhriseadh òrdha le gluasad clàr eadar snàitheanan; 's e a' chosg gach teachdar a chur eadar cinneasachaidh iomadh a bhith a' faraise aig an aon loidhne-chàcaireachd-tichead, a' lughdachadh troimh a rèir àireamh cinneasachaidh. Cleachd `Seg` mar thoisich nuair a tha troimh a' buntainn is gu bheil thu an urra ri òrdugh san aon snàthain a-mhàin.

Tha `Seg` aig `mpmc::unbounded_block()`, `mpmc::unbounded_async()` air a roinn a rèir snàthain neach-cinneasach cuideachd: 16 loidhne `MpmcSeg` neo-eisimeileach a' làimhseachadh iomadh neach-cinneasach is iomadh neach-cosnaiche, bidh neach-cosnaiche a' cuairteachadh eadar na loidhnichean. FIFO san aon snàthain neach-cinneasach, gun òrdugh eadar cinneasachaidh eile; tha buaidh gluasad clàr eadar snàitheanan co-ionann ri `mpsc`. Ma tha feum air òrdugh aon-chlàir eadar snàitheanan no òrdugh-tichead buntainneach, cleachd `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), a' till gu aon sèinn `tail`/`head`, aig cosg faraise gach snàthain air an aon loidhne-tichead.

Bidh na 16 loidhnichean aig an dà `Seg` mar thoisich air an stàladh a rèir feum, tha gach aon a' còcaireachd 1 / 2 bloca cothromach a-mhàin, tha canal falamh a' cumail timcheall air 1.2 KB (MPSC) is 0.9 KB (MPMC), loidhne a-mhàin `SegFifo` timcheall air 2.0 KB is 1.4 KB (bailt `u64`). Chan eil loidhnichean neo-chleachdaichte a' toirt seachad blocaichean teachdaire, nuair a chuirear a' chiad chur air loidhne neach-cinneasach stàlaichear a-muigh is cuiridh a' chiad bhloc (fo `u64` mu 512-bhite, bloc 2072 / 1024-bhite); bidh neach-cosnaiche a' sgrùdadh a rèir mapa-bith `used`, aon neach-cinneasach ann an loidhne àirde a' sgrùdadh aon a-mhàin. Nuair a tha mòran chanail is beag snàitheanan-cuir, thoir prìomhachas do `Ring` no `SegFifo`.

### Ceann bhadhach

Tha `Tx` is `MTx` a' toirt seachad `try_send`, `send`, `send_timeout`, `send_batch` is `send_batch_vec`; tha `Rx` is `MRx` a' toirt seachad `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` is `iter`.

Tha `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` faidhleachd staid aig an dà cheann, bidh `into_async` a' tionndadh gu ceann asynch. Bidh `downgrade` air `MTx`, `MRx` a' toirt seachad `WeakTx`, `WeakRx`, chan eil clàran laigh a' leudachadh beatha chanail.

### Ceann asynch

Tha `AsyncTx`, `MAsyncTx`, `AsyncRx` is `MAsyncRx` a' toirt seachad `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` is `try_recv_batch`, is `send_with_timer` is `recv_with_timer`. Nuair a bhios `rt` air a chur an gnìomh, tha `send_timeout`, `recv_timeout`, `bind_ui_wake` is `register_reclaim` ann cuideachd. Tha `downgrade` aig `MAsyncTx` is `MAsyncRx` a' tilleadh `WeakAsyncTx` is `WeakAsyncRx`, chan eil na cuibhlichean lag a' meudachadh beatha an t-seanail.

A’ cleachdadh `AsyncTx` agus `AsyncRx` clàr le slota feitheamh aon; bidh `send`, `recv` agus na caochlaidhean tiùineachd aca a’ gabhail `&mut self` gu h-eisimeileach, agus mar sin chan eil ach aon future fosgailte aig an dearbh cheann; a’ cleachdadh `MAsyncTx` agus `MAsyncRx` clàr le iomadh neach-feitheamh, `&self` fhathast, agus faodar feitheamh còmhla.

A’ gabhail `AsyncStream` agus `AsyncSink` `AsyncRx` agus `AsyncTx` gu h-eisimeileach aig cruthachadh (`new(&mut rx)`, `new(&mut tx)`), a’ gleidheadh staid future thar phollachaidhean gus am faodar an ath-phollachadh le cuairt `select`.

### Canal san aon snàthain

Nuair a chleachdar an dà cheann san aon snàthain, chan eil reòiteach conarr àrach ach cosg. Bidh cruthadairean mar `spsc::bounded_local_async`, `mpsc::bounded_local_async` a' tilleadh `LocalTx`, `LocalRx`, bidh `PhantomData<Rc<()>>` a' dèanamh gach ceann is future a chruthaichear le `send`, `recv` mar `!Send`, bidh an compileadair a' dhiùltadh gluasad eadar snàitheanan, bidh an cridhe a' leum `sc_fence`, `light_barrier` is reòiteach taobh suidhichte.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// San aon snàthain, faodar cur is ghabhail neo-bhadhach gu dìreach, chan eil suidhe a-riamh nuair a dh'fheuchas gu h-eadailichte.
tx.try_send(1).expect("tha àite saor");
assert_eq!(rx.try_recv().expect("ta air a chur a-steach"), 1);

// Nuair a tha an cearcall làn, clàraichear an future cur airson àrach, a' feitheamh air an taobh eile san aon snàthain a thoirt a-mach.
let send_fut = tx.send(2);
drop(send_fut);
```

Bidh `LocalTx` a' toirt seachad `try_send`, `send`, `try_send_batch` is faidhleachd staid, bidh `LocalRx` a' toirt seachad `try_recv`, `recv`, `try_recv_batch` is faidhleachd staid. Faodaidh `LocalTx` aig `mpsc` a dhèanamh dhachaig san aon snàthain, chan eil `spsc` a' faighinn a dhèanamh dhachaig.

Chan eil ceann san aon snàthain a' toirt cur/gabhadh bhadhach, `into_blocking`, clàran laigh, clàradh `Select` is `register_reclaim`: bheireadh na h-eadar-aghaidhean sin an cridhe ri snàthain eile no bhuineadh crìoch eadar-snàthain a-steach, a' cur aghaidh ris a' phrìomh-mhìneachadh gun reòiteach.

### Conarr àrach

Tha dà shlighe ann airson earrainn-dearbhaidh Dekker a dhùnadh aig ceannan eadar-shnàithleach; aig cruthachadh, thèid fear a thaghadh a rèir àrd-ùrlar agus comas (`shared::async_sc` / `shared::async_sc_bounded`; bidh ceannan blocachaidh agus ceannan asioncronach a’ leantainn an dearbh riaghailt, agus chan eil ach cruthachadh measgaichte a’ suidheachadh a’ cheann blocachaidh mar an taobh neo-cho-chothromach):

- Neo-shimmetric: air an t-slighe the chan eil an neach-cinneasach a' dèanamh ach `light_barrier`; nuair a chlàraichear `MEMBARRIER_CMD_PRIVATE_EXPEDITED` air Linux (no air Windows) bidh e na `compiler_fence`, is e sin gun reòiteach luingearach gach teachdar; bidh an taobh suidhichte a' pàigheadh aon `heavy_barrier` pròis-bùth (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simmetric SC: bidh an dà cheann a' cur an gnìomh `fence(SeqCst)` aon uair eadar fosgladh is sgrùdadh, timcheall air 7.5 ns gach teachdar, ach chan eil feum air ùrachadh pròis-bùth airson suidhe.

Tha an ro-innleachd neo-cho-ionann a' sàbhaladh dà bhall geata gach teachdar; chan eil cosg ach aig seastadh fìor. Tha e nas luaithe nuair a tha ìre seastaidh ìosal (suidheachaidhan sgiuthaidh −25% −44%), ach nuair a tha seastadh dlùth, tha e a' call 1.5–1.6 uair (cruth ping-pong comas-1). Mar sin, is e luach stòr nan deireannan le crìoch: `cap <= ASYNC_SC_MAX_BOUND` (256) a' leantainn SC, `cap > 256` is deireannan gun chrìoch a' leantainn pròtacal neo-cho-ionann àbhaisteach na làimhe; bidh gach sruth `Multiplex` a' taghadh a thaobh a-rèir a chomas fhèin. Tha sgothan `chan/rt_*_park` a' giùlan loidhnichean coimeasach `_asym`, sgothan `chan/rt_*_b100` a' giùlan loidhnichean coimeasach `_sc`, agus bidh `./tool/benchGuard.js` a' cleachdadh an còrr mheadhain aca gus dà cheann na riaghailt seo a dhìon.

### Tagh-slighe

A’ cruthachadh roghnaiche le `Select::new(mode)`; thilleas `add` `Result<usize, SelectError>`, agus ma shoirbhicheas e, bheir e àireamh an t-slota; bidh `remove` a’ toirt air falbh an clàradh, agus bidh `active_cnt` a’ cunntadh nan cainnean clàraichte. Chan urrainn don dearbh cheann-gabhail ach aon slota a ghabhail anns an roghnaiche; chan urrainn do cheann-gabhail le aon neach-feitheamh (SPSC/MPSC) ach aon roghnaiche a cheangal aig an aon àm; ma bhrisear gin de na cumhaichean, thilleas `SelectError::AlreadySelected`, agus fuirichidh an ceangal a bha ann mar a bha e. Faodar ceann-gabhail le iomadh neach-feitheamh (MPMC) a cho-roinn eadar iomadh roghnaiche. Faodar suas ri `sel_state::SLOT_CAP` slota a chlàradh anns an roghnaiche; ma thèid an crìoch a shàrachadh, thilleas `add` `SelectError::Full`; chan atharraich `add` a chaidh a dhiùltadh am map-bhid de dhòighean-deiseil, agus chan eil cosgais an chlàraidh an urra ri àireamh nan cainnean a chaidh a chlàradh mar-thà.

Bidh feith bhadhach a' cleachdadh `try_select`, `select`, `select_timeout`; bidh feith asynch a' cleachdadh `select_async`, `select_with_timer`, bidh `select_timeout_async` a' dhaingnadh cùl-fhaireach fo `rt`. Bidh `Rr`, `Rand`, `Bias` aig `SelectMode` a' mìneachadh òrdugh sgrùdadh nuair a tha mòran canail deiseil aig an aon àm.

Bidh `SelectToken::slot_idx` a' leughadh àireamh slat, bidh `recv` a' toirt teachdar a-mach bhon cheann-ghabhail co-fhreagarrach; nuair a tha token gun chleachdadh a' briseadh, thèid an slat ro-chlàraichte a leigeil ma sgaoth.

Thilleas `state` `sel_state::SelState` a tha air a cho-roinn eadar an roghnaiche agus na cainnean; faodaidh snàithleanan eile e a chleachdadh gus staid feitheamh a sgrùdadh (`is_waiting_sc`), oir chan eil an roghnaiche fhèin a’ dol thar snàithleanan.

Nuair a tha seòrsa nan glacadair co-ionann, faodar `TypedSelect` a chleachdadh: stèidhicheas e seòrsa an ghlacadair san t-soidhneachadh, agus aig àm ruith 's e `Select` a bhios a' leantainn `SelectMode::Rr` a th' ann, le slotan, mapa-bhìteach, sgrùdadh den aon sheòrsa is pròtacal dùsgaidh dìreach mar an ceudna; chan eil pàramadar an t-seòrsa ach a' cur bacadh air glacadair de sheòrsa eadar-dhealaichte aig àm compaileachaidh. Tha an eadar-aghaidh mar an ceudna ri `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; fo `rt`, tha `select_timeout_async` ann cuideachd. Bheir `TypedToken::slot_idx` an t-slot, agus bheir `recv(&R)` a-mach am postas.

Is e an t-sealladh gu h-ìosal a tha a' freagairt ri `examples/typed_select.rs`:

```rust
//! Demo a’ cleachdadh `TypedSelect` le seòrsa stèidhichte air cainnean den aon sheòrsa.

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

Bidh `Multiplex::new()` a' cruthachadh ath-arrangadair iomadh-shruth cho-structaile, bidh `bounded_tx`, `bounded_tx_with_weight` a' ceangal ceann-cuir is a' tilleadh `MTx`. Bidh falamhachadh bhadhach a' cleachdadh `try_recv`, `recv`, `recv_timeout`; bidh falamhachadh asynch a' cleachdadh `recv_async`, `recv_with_timer`, bidh `recv_timeout_async` a' dhaingnadh cùl-fhaireach fo `rt`. Gach canal, gach cuairt, as modh cuideam teachdairean air an fhalamhachadh; 's e 128 a th' ann an `DEFAULT_WEIGHT`.

### Canal aon-ùine

`oneshot::channel()` a' tilleadh `(OneshotTx, OneshotRx)`. Chan fhaodar `send(self, val)` an neach-sgaoilidh a ghairm ach aon turas; bidh an neach-gabhail a' cleachdadh `try_recv`, `recv` no `recv_timeout` airson leughadh bacadh, agus faodar e a chleachdadh dìreach mar `Future` no `recv_with_timer` a ghairm airson feitheamh neo-chothromach; nuair a tha `rt` air a chur air, tha `recv_timeout_async` is `bind_ui_wake` rim faighinn cuideachd.

Bidh `OneshotPool::new(cap)` a' còcaireachd suas gu `cap` cridhe, bidh `channel()` a' gabhail aon is a' tilleadh e nuair a dh'fhuaireas e, bidh iarrtasan nas fhaide a' toirt prìomhachas do chruth aon-neach a chaidh a chòcaireachd.

### Leudachadh dàmhachaidh

Bidh `mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` a' tilleadh `CloseHandle` is ceann-ghabhail.

Faodar `CloseHandle` a chlonadh; thilleas `tx_cnt` an àireamh de làimhseachaidhean a tha air fhàgail, agus thèid an làimhseachadh làithreach a chleachdadh gu soilleir le `close`; thilleas `is_closed` air làimhseachadh an t-sgaoilidh an robh a h-uile ceann-gabhail air falbh. Nuair a thèid an làimhseachadh mu dheireadh a leigeil ma sgaoil, thilleas `recv` air an taobh gabhail le mearachd dùnaidh.

### Buinn fheithidh

`WaitGroup::new`, `with_data` is `with_threshold` a' cruthachadh buidheann feitheamh; bheir `guard` a-mach `WaitGuard`, agus lùghdaichidh e an cunntadh nuair a thèid an sàbhailteachd a sgrios; atharraichidh `set_threshold` crìoch an dùsgaidh gu dinimigeach; bheir `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` is `wait_async` fiosrachadh is comas feitheamh; nuair a tha `rt` air a chur air, tha `bind_ui_wake` ann cuideachd.

Bidh `InlineWaitGroup` a' cur riaghailt gu seòrsa cunbhalach, a' toirt seachad `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, 's e fhèin a ghabhas cur a-steach ann an structa.

### Tomhas cuimhne

Bidh `examples/mem_audit.rs` a' stàladh sgaradair a' cunntadh, a' prìnteadh trì tachartasan sgaraidh-stair mionaideach airson gach seòrsa chanail: às deidh cruthachadh, às deidh aon theachdar a chur, is a' chòcaireachd a chumail fhathast às deidh falamhachadh.

```sh
cargo run -p hio_chan --example mem_audit
```

Bidh a' phàirt a-steach air a prìnteadh gu sònraichte le `size_of`. Bidh cearcallan cuingealaichte is blocaichean teachdaire stèidhichte air a' phàirt-stair; bidh clàran is arraich loidhnichean roinneil stèidhichte air a' phàirt a-steach.

### Obraich is mearachdan aon-ghnàthach

Bidh `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` a' cur code ghineatach ann an comas ceannan dhen aon sheòrsa a làimhseachadh gu aon-ghnàthach.

Tha mearachdan air an sgaradh a rèir obrach: tha `Full` is `Closed` aig `TrySendErr`, tha `SendErr` a' ciallachadh gu bheil gach ceann-ghabhail dùinte, tha `Timeout` is `Closed` aig `SendTimeoutErr`, tha `Empty` is `Closed` aig `TryRecvErr`, tha `RecvErr` a' ciallachadh gu bheil gach ceann-cuir dùinte, tha `Timeout` is `Closed` aig `RecvTimeoutErr`. Faodar an teachdar a tharraing air ais tro `into_inner` bho gach mearachd-cur a dh'fhaillich.

## Mion-fhiosrachadh deuchainn coileannaidh

${ ./bench/detail.md }
