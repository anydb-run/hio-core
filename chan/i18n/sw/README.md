# hio_chan

Kituo cha mchanganyiko cha hio: kiini kimoja cha mfululizo usio na kufungwa kinatoa tamshi za kublokeshwa na tamshi za asynkroni kwa wakati mmoja.

Aina ya static inatathminiwa wakati mchanganyiko unatengenezwa; tamshi zinaweza kubadilisha mwelekeo bila ukopeshaji. Nodi za kusubiri za kukodishwa na kuwasishwa zimeshikiliwa kwenye future au frimu ya stack ya mkaraba; mzunguko wa kawaida wa kutuma na kupokea hujenga kumbukumbu ya heap.

## Tathmini ya Uendeshaji

${ ./bench.md }

## Sifa za msingi

- Nodi za kusubiri zilizoshikiliwa kwenye stack: `SingleWait` inawekwa ndani ya kiini cha mchanganyiko, `WaitNode` inatumika moja kwa moja kama field ya `RecvFut` na `SendFut`, kukodishwa kwa asynkroni na kwa kublokeshwa zinashiriki mashine ya hali moja, njia ya kusubiri haitumii boxing.
- Aina ya static: `spsc`, `mpsc`, `mpmc` zichagulia utezi wa mfululizo, kiwango cha uzalishaji na matumizi, na rejista ya kusubiri wakati wa kugusanya; `Single` na `Multi` huashiria kama kifungo kinaweza kurepeshwa na kushiriki kati ya nyanda tofauti.
- Utaalamu kati ya tamshi za kublokeshwa na za asynkroni: michanganiko minne ya uundaji inagusa kutuma na kupokea kwa kublokeshwa, kwa asynkroni, na mchanganyiko; `into_async`, `into_blocking` huhamisha umiliki wa kiini moja kwa moja, bila kukopa data.
- Mchanganyiko wa mara moja wa kujisomea na kubadilisha kwa atomiki: `oneshot` inatumia alama za kuondoka za mtumaji na mpokeaji kufafanua mwenyewe wa kiini; mzungiko uliopasitwa huna hatua ya atomiki upande wa mpokeaji; `OneshotPool` inarudi kutumia kiini ili kuepuka kutoa mfululizo.
- Uwasilishaji wa kufungwa: `NullQueue` huti maelezo, inawasilisha tu kwamba mikutuma yote imefungwa; `CloseHandle` inaweza kurepeshwa, kifungo kimoja kwa kimoja kinapokwepa au `close` inapofanywa wazi, mpokeaji anaawashwa.
- Kikundi cha kusubiri chenye uwekani: `WaitGroup` hupakisha biti za kusubiri, idadi ya wlinzi, na hesabu ya mwenyewe ndani ya neno moja la atomiki la bit 64; `guard` na ukandamizaji wa wlinzi kila kimoja inafanya atomiki update mara moja; `InlineWaitGroup` inaweza kuingizwa moja kwa moja.
- Kizungu cha kuteleza: `Select` hutumia ramani ya biti kumburi tukio la kuja kwa njia hadi 64; pale inapozidiwa, inajiunga na namba za mwilivu kulingana na mahitaji, ikiruhusu kusubiri kwa kuzuisha na kisasa; wakati nafu zilizofanya kazi ni sawa, mzunguko wote wa kutafuta unakamilika ndani ya kazi ya hali-moja. `TypedSelect` inathibitisha aina ya mpokeaji kwenye imeli, wakati wa uendeshaji inatumia njia sawa ya mzunguko wa `Select`, ikitumia tu vigezo vya aina kukataa mpokeaji wa aina tofauti kwenye awamu ya kufunga; `Multiplex` inatoa njia sawa kulingana na uzito wa kila njia.
- Mchanganyiko wa ganda moja: `*_local_async` inarudisha tamshi za `!Send`, mshakiki huleta masharti ya nchi mbili zikabaki kwenye ganda moja, kiini kwa hivyo hufunga vizuizi vyote vya kuwasisha kati ya vitu vya nucleus.
- Chagua protokoli ya kuamsha kulingana na jukwaa na uwezo: wakati wa kuunda viunganishi vya kuvuka thread, protokoli huamuliwa kwa kuzingatia `barrier::light_barrier_free()` na uwezo; Linux imesajili `membarrier` ya kuongeza kasi, kwenye Windows viunganishi vya uwezo mkubwa na visivyo na kikomo hutumia protokoli isiyo sawa ya「nguzo sifuri za vifaa za njia moto + taswira moja ya kiwango cha mchakato ya upande wa kukaa」, uwezo mdogo (`cap <= ASYNC_SC_MAX_BOUND`, 256) na majukwaa mengine huhifadhi SC ya ulinganifu, tazama `shared::async_sc_bounded`.
- Uunganishaji wa runtime wa chaguo: baada ya kuwasha `rt`, kuwasisha kwa nucleus moja kuingizwa kwenye mfululizo wa LIFO kwa atomiki sifuri, ushikamaji unarudi kutumia mzunguko wa 4KB wa wakati, na kuwa na hook ya 1Hz kujenga mabaka ya mfululizo wa sehemu.

## Usenyaji wa vipengele

- Ujenzi wa chanzo (sifa tupu): njia, viunganishi vya kuzuia na vya asinkroni, uchaguzi wa njia, vikundi vya kusubiri, njia za matumizi mara moja na matangizo ya kufunga
- `rt` (si chanzo): huanzisha [hio_exec](https://docs.rs/hio_exec); huongeza `send_timeout` na `recv_timeout` kwa viunganishi vya asinkroni, pamoja na `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` na mlango wa kuamsha UI
- `spin-stats` (si chanzo): vigawia vya uchaguzi vinavyohusishwa na thread (`spin_stat::Stats`, `take` na `record_*`) na kuvituma mbele kwa `hio_queue/spin-stats`; chaguzi wa njia hurekodi idadi ya mara slot inapochunguzwa kulingana na thread; wakati imezimwa kwa chanzo, gharama ya kuhesabu ni sifuri

Module ya `rt` yenyewe ni `pub(crate)`, haiwazi kuonekana nje; baada ya kuwashwa, inatoa tu `TrimSpare` kupitia msingi wa crate; mlango wa kutawaza wa UI unatoa kupitia module ya `ui_wake` na `ChanUiGate`.

Tamshi za asynkroni hazitegemei `rt`: `send`, `recv` zinaunda future isiyo na boxing, `send_with_timer`, `recv_with_timer` zinakubali future yoyote ya wakati.

## Muundo wa faili

- `src/lib.rs`: maelezo ya moduli, urejereshaji wa aina za tamshi na makosa, pamoja na trait za `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: aina za makosa ya vitendo vya mchanganyiko na ushikamaji wa wakati.
- `src/block_tx.rs`: upande wa kutuma kwa kublokeshwa `Tx`, `MTx` na `WeakTx`.
- `src/block_rx.rs`: upande wa kupokea kwa kublokeshwa `Rx`, `MRx`, `WeakRx` na muonekano wa iterator.
- `src/async_tx.rs`: upande wa kutuma kwa asynkroni `AsyncTx`, `MAsyncTx` na future ya kutuma isiyo na boxing `SendFut`.
- `src/async_rx.rs`: upande wa kupokea kwa asynkroni `AsyncRx`, `MAsyncRx` na future ya kupokea isiyo na boxing `RecvFut`.
- `src/local.rs`: tamshi za ganda moja `LocalTx`, `LocalRx` na future za `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: muundo wa mzalishi mmoja na mtumizi mmoja, pamoja na majina ya aina `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: kijenzi cha watengenezaji wengi na mtumiaji mmoja, pamoja na majina ya kifupi ya aina za `Ring`, `One`, `Seg`, `SegFifo` na `Null`.
- `src/mpmc.rs`: kijenzi cha watengenezaji wengi na watumiaji wengi, pamoja na majina ya kifupi ya aina za `Ring`, `One`, `Seg`, `SegFifo` na `Null`.
- `src/flavor.rs`: mieleko ya aina za static `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: kiini cha `ChanShared`, kinachogawanya mfululizo na hesabu ya marejeleo baridi kwa safu ya cache ya baiti 128.
- `src/wait/`: rejista ya kusubiri `WaitReg`, node ya kuzuia `BlockNode`, node ya asyn inayoweza kubaki mahali katika wakati ujao `WaitNode`, na `SingleWait` inayotumwa ndani.
- `src/wait_multi.rs`: rejista ya wasubiri wengi `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` na `SelectRx`, ikiwa na eneo la kuingia la asyn na utebuzi wa slot.
- `src/typed.rs`: `TypedSelect` na `TypedToken` ni viingawa vya aina sawa vya `Select`, vinavyothibitisha mpokeaji kwa vigezo vya aina kwenye awamu ya kufunga.
- `src/sel_state.rs`: bitmap isiyo na kufungwa ya kufika na hali ya kusubiri ambazo `Select` na `Multiplex` zinazitumia pamoja.
- `src/mux.rs`: `Multiplex`, `Mux` na `DEFAULT_WEIGHT` za ufutaji wa jumla wa uzito.
- `src/oneshot.rs`: mchanganyiko wa mara moja `OneshotTx`, `OneshotRx` na pooli ya kiini `OneshotPool`.
- `src/null.rs`: mfululizo wa uwasilishaji wa kufungwa usio na buffer `NullQueue` na `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` na `WaitGuard`.
- `src/stream.rs`: msaidizi wa shindano la wakati na hali ya kupiga maswali zinazoweza kurudi kutumwa za `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: module ya faraja chini ya sifa ya `rt`, inayotoa `TrimSpare` na mchemraba wa kurejesha vifungo vyenye nafasi; inatoa tu `TrimSpare` kupitia msingi wa crate.
- `src/ui_wake.rs`: `ChanUiGate`, mlango wa kuamsha UI wa upande mmoja wa mpenyo chini ya kipengele cha `rt`, unaorejea kutumia `SleepGate` ya [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: moduli ya kuhesabu uchaguzi unaohusishwa na thread chini ya sifa ya `spin-stats` (`Stats`, `take` na `record_*`).
- `examples/basic.rs`: onyesho kamili la uchaguzi wa njia kwa kublokeshwa na mabadiliko kutoka kublokeshwa kwenda asynkroni.
- `examples/typed_select.rs`: onyesho la uchaguzi wa njia kwa kublokeshwa wa `TypedSelect` ya mchanganyiko wa aina moja.
- `examples/mem_audit.rs`: kuhesabu kumbukumbu ya mchanganyiko ulio wapiwapi, kutoa ripoti ya matukio ya kutoa kumbukumbu kwa vitu vitatu: baada ya uundaji, baada ya kutuma mara moja, na baada ya kufutwa.

## Matumizi na Viingizo

Mfano kamili ifuatayo unalingana na `examples/basic.rs`:

```rust
//! ! Onyesho la hio_chan mchanganyiko wa kublokeshwa na asynkroni, uchaguzi wa njia wa `Select` na ushikamaji wa `rt`.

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
  // 1. MPSC ya kublokeshwa na Select ya mchanganyiko mingi kati ya nyanda za OS.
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

  // 2. Mzalishi wa kublokeshwa -> upande wa kupokea wa hio_exec wa asynkroni, wenye ushikamaji wa mzunguko wa wakati wa 4KB.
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

Onyesho linatoa mistari miwili: `blocking select received: ["alpha", "beta"]` (mpangilio hutegemea mpaka wa nyanda mbili za wazalishi) na `hybrid async value: 42`. Sehemu ya pili inahitaji kipengele cha `rt` kiwashwe.

### Vya uundaji

`hio_chan::spsc`, `mpsc`, `mpmc` kila moja inatoa vitendo vifuatavyo:

- `bounded_block(cap)`: mzunguko wenye mipaka, upande wa kutuma na wa kupokea kwa kublokeshwa.
- `bounded_async(cap)`: mzunguko wenye mipaka, upande wa kutuma na wa kupokea kwa asynkroni.
- `bounded_block_async(cap)`: mzunguko wenye mipaka, upande wa kutuma kwa kublokeshwa na upande wa kupokea kwa asynkroni.
- `bounded_async_block(cap)`: mzunguko wenye mipaka, upande wa kutuma kwa asynkroni na upande wa kupokea kwa kublokeshwa.
- `one_block()`, `one_async()`: mfululizo wa kugeuzana wenye uwezo wa 1.
- `unbounded_block()`, `unbounded_async()`: mfululizo wa sehemu usio na mipaka.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: tofauti ya kwanza-kuja-kwanza-kutoka (FIFO) ya kimataifa ya mfululizo wa sehemu usio na mipaka (`SegFifo`), inayohakikisha mpangilio wa kupokea kwa wazalishi wote, na baada ya kufanya kifungo kugeuka kwenye ganda jingine; gharama ni kwamba wazalishi wengi wanaishiria safu moja ya ticket. `mpmc` na `mpsc` zote zinatoa.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: mchanganyiko wa ganda moja wa `spsc` na `mpsc`, inarudisha `LocalTx` na `LocalRx`.
- `mpsc` na `mpmc` zina pia `null_block()`, `null_async()`: mchanganyiko wa uwasilishaji wa kufungwa, inarudisha `CloseHandle` na upande wa kupokea.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` na `new::<F, S, R>()`: kujenga pande kutoka `Flavor` ya kibinafsi; `build_sc` inategemea mkataba wa kutawaza wa pande zote mbili.

Constructors zinarudisha majina ya jozi za pande: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` na `AsyncBlockPair<F>`; `spsc` na `mpsc` zina pia `LocalPair<F>` ya thread moja.

`Seg` ya `mpsc::unbounded_block()`, `mpsc::unbounded_async()` na `mpsc::unbounded_local_async()` ni mfululizo usio na mipaka wenye njia zilizogawanywa kulingana na ganda la mzalishi: kutuma ndani ya ganda moja la mzalishi ni mara kwa mara kwanza-kuja-kwanza-kutoka, kati ya wazalishi tofauti hakuna ushikamaji wa mpangilio. Mgawanyiko unategemea ganda sio kifungo cha kutuma, hivyo baada ya kuhamisha kifungo cha `MTx`, `MAsyncTx` kwenye ganda jingine, ujumbe uliopita wa kifungo hicho unaweza kufika baada ya ujumbe unaotumwa na ganda jipya. Unapohitaji kuondoa mpangilio wa kifungo kimoja baada ya kuhamisha kati ya nyanda, weka kifungo hicho kutuma kwenye ganda moja, au usambaze kutuma kwa wewe.

Unapohitaji mpangilio wa kimataifa, badili `mpsc::unbounded_block_fifo()` au `mpsc::unbounded_async_fifo()` (`SegFifo`): inahifadhi mnyororo mmoja wa ticket, upande wa kupokea unauona ujumbe wa wazalishi wote kwa mpangilio wa kutuma, kifungo kama kingea kati ya nyanda haipo mpangilio; gharama ni kwamba wazalishi wengi kila anapotuma ujumbe mmoja anashindana kwa safu ya cache moja ya ticket, kasi inashuka kwa idadi ya wazalishi. Ukitumia kasi kwanza na kutegemea mpangilio ndani ya ganda moja tu, tumia `Seg` ya chaguo-msingi.

`Seg` ya `mpmc::unbounded_block()`, `mpmc::unbounded_async()` pia zinagawanywa kulingana na ganda la mzalishi: njia 16 za `MpmcSeg` zilizojitenga zinaendesha wazalishi wengi na watumizi wengi kila moja, watumizi hupiga hatua kati ya njia. Ndani ya ganda moja la mzalishi ni kwanza-kuja-kwanza-kutoka, kati ya wazalishi tofauti hakuna mpangilio; athari ya kufanya kifungo kugeuka kati ya nyanda ni sawa na `mpsc`. Unapohitaji mpangilio wa kifungo kimoja kati ya nyanda au mpangilio wa ticket ya kimataifa, badili `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), inarejea kwenye mnyororo mmoja wa `tail`/`head`, gharama ni kwamba nyanda zote zinashindana kwa safu moja ya ticket.

Njia 16 za `Seg` za chaguo-msingi zote mbili zinaundwa kwa mahitaji, kila moja inahifadhi tu kiti 1/2 cha zisiotumiwa, mchanganyiko ulio wapiwapi unashikilia takriban KB 1.2 (MPSC) na KB 0.9 (MPMC), `SegFifo` ya njia moja takriban KB 2.0 na KB 1.4 (mahamisho ya `u64`). Njia zisiotumiwa hazitoi kiti cha ujumbe, njia kila ya mzalishi inapokea kwa mara ya kwanza huweka shell na kutoa kiti cha kwanza (chini ya `u64` shell ni baiti 512, kiti ni 2072 / 1024 baiti); watumizi hupiga hatua kwa bitmap ya `used`, mzalishi mmoja anapopata njia ya namba ya juu anakagua njia moja tu. Mchanganyiko mengi na nyanda za kutuma chache, anza na `Ring` au `SegFifo`.

### Tamshi za kublokeshwa

`Tx` na `MTx` zinatoa `try_send`, `send`, `send_timeout`, `send_batch` na `send_batch_vec`; `Rx` na `MRx` zinatoa `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` na `iter`.

Upande wote una utafutaji wa hali `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`, `into_async` inabadilisha kwenda tamshi ya asynkroni. `downgrade` ya `MTx`, `MRx` hutoa `WeakTx`, `WeakRx`, kifungo dhaifu hakiongezi maisha ya mchanganyiko.

### Tamshi za asynkroni

`AsyncTx`, `MAsyncTx`, `AsyncRx` na `MAsyncRx` zinatoa `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` na `try_recv_batch`, pamoja na `send_with_timer` na `recv_with_timer`. Baada ya kuwasha `rt`, zipo zaidi `send_timeout`, `recv_timeout`, `bind_ui_wake` na `register_reclaim`. `downgrade` ya `MAsyncTx` na `MAsyncRx` inatoa `WeakAsyncTx` na `WeakAsyncRx`; handle dhaifu haiongezi uhai wa channel.

`AsyncTx` na `AsyncRx` hutumia rejista ya nafasi moja ya kusubiri; `send`, `recv` na vito vyavyo vya muda hutumia `&mut self` pekee, hivyo ncha moja inaweza kuwa na future iliyosimama moja tu; `MAsyncTx` na `MAsyncRx` hutumia rejista ya wasubiri wengi, bado kwa `&self`, na wanaweza kusubiri kwa ushirikiano.

`AsyncStream` na `AsyncSink` wakati wa ujenzi hutumia `AsyncRx` na `AsyncTx` pekee kwa mtiririko (`new(&mut rx)`, `new(&mut tx)`), huku kuhifadhi hali ya future inayovuka mizunguko, ili mzunguko wa select uiweze kucheza mara kwa mara.

### Mchanganyiko wa ganda moja

Upande wote ukitemelewa kwenye ganda moja, vizuizi vya muungano wa kuwasisha ni gharama tu. `spsc::bounded_local_async`, `mpsc::bounded_local_async` na vya uundaji wengine vinarudisha `LocalTx`, `LocalRx`, `PhantomData<Rc<()>>` yake hufanya tamshi na future zinazozalishwa na `send`, `recv` zikiwe `!Send`, mshakiki anakataa kuhamisha kati ya nyanda, kiini kwa hivyo inasogeza `sc_fence`, `light_barrier` na vizuizi vya mrembo wa kusimama.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Ndani ya ganda moja, kutuma na kupokea kwa kublokeshwa mara moja, wakati wa kubadilishana hushindwa kukodishwa.
tx.try_send(1).expect("kuna nafasi");
assert_eq!(rx.try_recv().expect("imewekwa mfululizoni"), 1);

// Wakati mzunguko umefunika, send future inarejishi kuwasisha, inasubiri mrembo wa ganda huo kutoka mfululizoni.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` inatoa `try_send`, `send`, `try_send_batch` na utafutaji wa hali, `LocalRx` inatoa `try_recv`, `recv`, `try_recv_batch` na utafutaji wa hali. `LocalTx` ya `mpsc` inaweza `clone` ndani ya ganda moja, ile ya `spsc` haitumii.

Tamshi za ganda moja hazitoi kutuma na kupokea kwa kublokeshwa, `into_blocking`, kifungo dhaifu, uwasilishaji wa `Select` na `register_reclaim`: viingizo hivi vingepeleka kiini kwenye ganda jingine au kuingiza mipaka kati ya nyanda, kinakinyuka na msingi wa kutokuwa na vizuizi.

### Muungano wa kuwasisha

Ncha za kati ya uti zina njia mbili za kufunga miguu ya Dekker; wakati wa ujenzi moja huchaguliwa kati ya mbili kulingana na jukwaa na uwezo (`shared::async_sc` / `shared::async_sc_bounded`; ncha za kuzuia na ncha za asinkroni zinafuata kanuni ile ile, na ni ujenzi mseto pekee unaosadili ncha ya kuzuia kama ile isiyo na ulinganifu):

- Usio sawa: kwenye njia ya moto mzalishi hufanya `light_barrier` tu; ikiwa Linux imerekodha `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (au Windows) ni `compiler_fence`, yaani kwa kila ujumbe sifuri vizuizi vya hardware; upande wa kusimama hulipa `heavy_barrier` mmoja wa kiwango cha mchakato (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC sawa: upande wote unafanya `fence(SeqCst)` mara moja kati ya kutoa na kuchunguza, takriban ns 7.5 kwa ujumbe, lakini kusimama halihitaji upandaji wa kiwango cha mchakato.

Mpangilio asimetri hupunguza kizuizi mbili kwa kila ujumbe, na gharama inatokea tu wakati wa kusimamisha kwa kweli. Kwa kiwango cha kusimamisha chini, unapata mwendo wa kupitisha zaidi (hali za kupitisha −25% −44%), lakini kwa kusimamisha mkali hupoteza mara 1.5–1.6 (aina ya ping-pong yenye uwezo wa 1). Kwa hivyo, thamani chaguo-msingi kwa ukwisho wenye mipaka ni: `cap <= ASYNC_SC_MAX_BOUND` (256) hufuata SC, `cap > 256` na ukwisho usio na mipaka hufuata mpangilio asimetri wa chaguo-msingi cha jukwaa; `Multiplex` kila mtiririko huchagua upaji wake kulingana na uwezo wake. Maviano ya `chan/rt_*_park` yana mistari ya kulinganisha ya `_asym`, maviano ya `chan/rt_*_b100` yana mistari ya kulinganisha ya `_sc`, na `./tool/benchGuard.js` hutumia uwiano wa kati zao kuokoa mizinga miwili ya kanuni hii.

### Uchaguzi wa njia

`Select::new(mode)` huunda chaguzi; `add` hurudisha `Result<usize, SelectError>`, na ikiwa imefanikiwa huleta nambari ya nafasi; `remove` hufuta usajili, huku `active_cnt` ikihesabu njia zilizosajiliwa. Ncha ya kupokea moja inaweza kuchukua nafasi moja tu ndani ya chaguzi; ncha za kupokea zenye msubiri mmoja (SPSC/MPSC) zinaweza kuunganishwa na chaguzi moja tu kwa wakati mmoja; kukiuka sharti lolote kunarudisha `SelectError::AlreadySelected`, huku muunganisho uliopo ukiendelea. Ncha za kupokea zenye wasubiri wengi (MPMC) zinaweza kushirikiwa na chaguzi kadhaa. Chaguzi inaweza kusajili nafasi hadi `sel_state::SLOT_CAP`; ikiwa zimezidi, `add` hurudisha `SelectError::Full`; `add` isiyoidhinishwa haibadili ramani ya bit za utayari, na gharama ya usajili haitegemei idadi ya njia zilizosajiliwa.

Kusubiri kwa kublokeshwa kinatumia `try_select`, `select`, `select_timeout`; kusubiri kwa asynkroni kinatumia `select_async`, `select_with_timer`, `select_timeout_async` chini ya `rt` inarudi kutumia mzunguko wa wakati. `Rr`, `Rand`, `Bias` za `SelectMode` hataamua mpangilio wa kuigua wakati mchanganyiko mengi yako tayari wakati mmoja.

`SelectToken::slot_idx` inasoma namba ya seki, `recv` inatoa ujumbe kutoka upande wa kupokea uliokuwa; token isipopotea wakati inakandamizwa inatenga seki iliyotengwa.

`state` hurudisha `sel_state::SelState` inayoshirikiwa na chaguzi na njia zote; uti mwingine unaweza kuitumia kuangalia hali ya kusubiri (`is_waiting_sc`), kwa sababu chaguzi yenyewe haihamishwi kati ya uti.

Wakati aina kadhaa za upande wa kupokea ni sawa, `TypedSelect` inaweza kutumiwa: huweka aina ya upande wa kupokea katika saini, na wakati wa utekelezaji ni `Select` inayotumia `SelectMode::Rr`; slot, ramani ya biti, uchunguzi wa aina sawa na protokoli ya kuamsha ni sawa kabisa; kigezo cha aina hujizuia kupokea upande wa aina tofauti wakati wa uundaji tu. Kiolesura ni sawa na cha `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; chini ya `rt` kuna pia `select_timeout_async`. `TypedToken::slot_idx` hutoa slot, na `recv(&R)` huchukua ujumbe.

Onyesho ifuatayo linalingana na `examples/typed_select.rs`:

```rust
//! Onyesho la kutumia `TypedSelect` yenye aina imara kwenye njia za aina moja.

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

`Multiplex::new()` inaunda kichujio cha mto nyingi wenye muundo mmoja, `bounded_tx`, `bounded_tx_with_weight` zinaweka upande wa kutuma na kurudisha `MTx`. Ufutaji kwa kublokeshwa unatumia `try_recv`, `recv`, `recv_timeout`, ufutaji kwa asynkroni unatumia `recv_async`, `recv_with_timer`, `recv_timeout_async` chini ya `rt` inarudi kutumia mzunguko wa wakati. Kila mchanganyiko kila mzunguko hufuta ujumbe hadi kiwango cha uzito, `DEFAULT_WEIGHT` ni 128.

### Mchanganyiko wa mara moja

`oneshot::channel()` hurejesha `(OneshotTx, OneshotRx)`. Upande wa kutuma `send(self, val)` unaweza kuitwa mara moja tu; upande wa kupokea hutumia `try_recv`, `recv` na `recv_timeout` kuzuia hadi ujumbe upatikane, au unaweza kutumiwa moja kwa moja kama `Future` au kuita `recv_with_timer` kusubiri kwa asinkroni; baada ya kuwezesha `rt`, `recv_timeout_async` na `bind_ui_wake` zinapatikana.

`OneshotPool::new(cap)` inahifadhi kiini hadi `cap`, `channel()` inatumia na kurudisha baada ya kumaliza, maombi ya baadhi yanapendelea kurudi kutumia kiini kilichohifadhiwa.

### Uwasilishaji wa kufungwa

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` zinarudisha `CloseHandle` na upande wa kupokea.

`CloseHandle` inaweza kukopwa; `tx_cnt` hurudisha idadi ya vinywelo vilivyobaki, na `close` hutumia waziwazi kinywelo cha sasa; `is_closed` ya kinywelo cha kutuma hujulisha kama ncha zote za kupokea zimeondoka. Kinywelo cha mwisho kinapotolewa, `recv` ya ncha ya kupokea hurudisha hitilafu ya kufungwa.

### Vikundi vya kusubiri

`WaitGroup::new`, `with_data` na `with_threshold` huunda kikundi cha kusubiri; `guard` huzalisha `WaitGuard`, ambapo wakati wa uharibifu wa muoko hesabu hupunguzwa kwa moja; `set_threshold` hubadilisha kigezo cha kuamsha kwa dinamik; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` na `wait_async` hutumika kukuangalia na kusubiri; baada ya kuwezesha `rt`, `bind_ui_wake` pia inapatikana.

`InlineWaitGroup` inapatia kiwango cha kigeni kama kizigeu, inatoa `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, yenyewe inaweza kuwekwa ndani ya muundo.

### Ulinganishaji wa kumbukumbu

`examples/mem_audit.rs` inaandaa muunganishaji wa kuhesabu, kwa kila mchanganyiko inatoa matukio matatoo ya kutoa kumbukumbu ya heap: baada ya uundaji, baada ya kutuma ujumbe mmoja, na kiti kilichobaki baada ya kufutwa.

```sh
cargo run -p hio_chan --example mem_audit
```

Sehemu iliyowekwa ndani inatoa pia kwa `size_of` peke yake. Mzunguko wenye mipaka na kiti cha ujumbe ni sehemu ya heap, visingizio na orodha ya njia za mgawanyiko ni sehemu iliyowekwa ndani.

### Vitendo sawa na makosa

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` zinaruhusu mizunguko ya generics kutelema tamshi za aina moja kwa usawa.

Makosa yanatofautishwa kwa vitendo: `TrySendErr` ina `Full`, `Closed`, `SendErr` inaonyesha mipokeaji yote imefungwa, `SendTimeoutErr` ina `Timeout`, `Closed`, `TryRecvErr` ina `Empty`, `Closed`, `RecvErr` inaonyesha mikutuma yote imefungwa, `RecvTimeoutErr` ina `Timeout`, `Closed`. Makosa ya kushindwa kwa kutuma yote yanaweza kurejesha ujumbe kupitia `into_inner`.

## Maelezo ya Uchunguzi wa Ufanisi

${ ./bench/detail.md }
