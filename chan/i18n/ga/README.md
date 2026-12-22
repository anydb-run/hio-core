# hio_chan

Leabharlann ceantail hio: soláthraíonn an t-inniún cuirte gan chlúdaigh céanna ceithrephointí blocálacha agus asinchrónacha ag an am céanna.

Sonraítear an cineál staiticiúil ag cruthú ceantail; is féidir ceithrephointí a threosúr gan aon chor. Cinnítear nóid fanachta ar shos agus asuiscíonn ar an todhchaí nó ar fhraimh staca an glaoithora; ní dhéanann seoladh/glacadh coitianta aonchor cuimhne grádáin.

## Meabhrú Feidhmíochta

${ ./bench.md }

## Príomhghnéithe

- Nóid fanachta staca-pinn: cinnítear `SingleWait` san inniún ceantail, is minic `WaitNode` mar fhíléad díreach ar `RecvFut` agus `SendFut`; roinneann sos asinchrónach agus sos blocálach an t-áileán stáit céanna; ní chlúdaítear an cosán fanachta.
- Cineálacha staiticiúla: roghnaíonn `spsc`, `mpsc`, `mpmc` an chur i gcinn cuirte, líon táirgeoirí/íocairí, agus an clárú faoin fhánú ag an am compháilte; aicmíonn `Single` agus `Multi` an féidir le clúdaigh a chruthú agus a roinnt idir snáithíní.
- Idirghníomhaíocht ceithrephointí blocálacha agus asinchrónacha: cuhraíonn ceithre chomhcheangal cruthaithe seoladh/glacadh blocálach, asinchrónach, agus meascach; aistríonn `into_async`, `into_blocking` úinéireacht an inniúin go díreach gan aon chor sonraí.
- Ceannal aonair aon-athrú léamh/athrú aonair: baineadh úsáid as na comharthaí aschuir ón táirgeoir agus ón íocaire go gach ceann a choinníú úinéireacht an inniúin; ní bhíonn aon oibríocht aonair ar an íocaire i rith chuair chomhdhéanta; athúsáideann `OneshotPool` inniúin chun dáileadh athfhillteach a sheachaint.
- Comhartha dúnachta: ní iompraíonn `NullQueue` aonairí, ach amháin comhcheangal gurbh iad gach táirgeoir dúntha; is féidir `CloseHandle` a chriathnú, nuair a scaoiltear an chlúdach deireanach nó `close` ghéar, isuiscítear an t-íocaire.
- Grúpa fanachta dlúth: pacálaíonn `WaitGroup` bith fanachta, líon gáire, agus líon eangair isteach i ngléas 64-bhith aonair amháin; déanann `guard` agus sáróigeacht an gáire uathúil aon athrú aonair; is féidir `InlineWaitGroup` a uchtaithe go díreach.
- Prímphrúin rúndairseach: a chomhghraidíonn `Select` imeachtaí teacht ar suas le 64 cainéal trí bhitléabhar, agus ceanglaítear focail forlíonadh de réir riachtanais nuair a sháraítear an teorainn; tacaíonn sé le feabhas blocáilte agus le feabhas asionchrostach; nuair atá sleamhainn gníomhacha comhchineálach, déantar scanáil an rothaigh iomláin i bhfeidhm aonair. Socríonn `TypedSelect` cineál an ghlacadóra sa chomhartha, agus leanann sé rúndairseach `Select` chéanna ag an tréimhse rith, áit a n-úsáidtear paraiméid cineál amháin chun glacadóirí éagsúla a dhiúltáil ag an tréimhse comhail; folú cainéil chomhstruchtúrtha de réir meáchain gach cainéil le `Multiplex`.
- Ceannal san amháin snáithín: ar ais `!Send` ceithrephointí ó `*_local_async`; cinntíonn an t-ianntóir go bhfanfaidh an dá thaobh san amháin snáithín; de réim sin, dhúnann an t-inniún gach sceáil asuiscíonna trasnúil.
- Roghnaigh an prótacal dúisithe de réir ardáin agus tola: agus pointí críche tras-snáithíneacha á gcur le chéile, roghnaítear an prótacal de réir `barrier::light_barrier_free()` agus an tola; cláraíonn Linux `membarrier` chun luasghéarú a chur leis, agus ar Windows úsáideann pointí críche arda-tola agus gan teorainn an prótacal neamhshiméadrach "gan fhaicill chrua-earraí ar an mbealach te + aon nuashonrú ar leibhéal próisis amháin ar an taobh fanachta"; do thola beag (`cap <= ASYNC_SC_MAX_BOUND`, 256) agus ar ardáin eile, coinnítear SC shiméadrach, féach `shared::async_sc_bounded`.
- Comhshódú rith-in-eagrúcháin roghnach: nuair a chuirtear `rt` ar siúl, cuirimh asuiscíonna trasnúil i gcuire LIFO 0-ainmhit, aistríonn am-líne an tairseach uairín 4KB, agus athfhaigheann huinín 1Hz bloic saoire sa chuire seicthe.

## Dréimhle ginearálta

- Tógáil réamhshocraithe (gan aon ghné): cainéil, pointí críche blocáilte agus asionacha, roghnú bealaí, grúpaí fanachta, cainéil aon-uaire agus teilgean cumhachtaithe dúnta
- `rt` (ní réamhshocraithe): tugtar [hio_exec](https://docs.rs/hio_exec) isteach; cuirtear `send_timeout` agus `recv_timeout` leis na pointí críche asionacha, chomh maith le `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` agus geata dúisithe UI
- `spin-stats` (ní réamhshocraithe): comhairleoirí roghnaitheora áitiúla do gach snáithe (`spin_stat::Stats`, `take` agus `record_*`), agus iad á seoladh ar aghaidh chuig `hio_queue/spin-stats`; taifeadaíonn an roghnaitheoir líon na dturgnamh ar shliotáin de réir snáithe; nuair atá sé múchta mar réamhshocrú, níl aon chostas breise comhairliúcháin ann

Modún `pub(crate)` é `rt` féin, nach gcumhaítear é lasmuigh; nuair a bhíonn cumasaithe, ní eispórtaítear ach `TrimSpare` trí bhun na crate; eispórtaítear an gheata tuairimh UI trí mhodún `ui_wake` agus `ChanUiGate`.

Ní bhraitheann ceithrephointí asinchrónacha ar `rt`: gineann `send`, `recv` todhchaí gan chlúdach, glacann `send_with_timer`, `recv_with_timer` aon todhchaí taimhe.

## Leaganadh comhad

- `src/lib.rs`: ráiteasain móidreachta, ath-íoslódáil ceithrephointí agus cineálacha earráide, chomh maith le trait chomhghairdis `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: cineálacha earráide oibríochtaí ceantail agus am-líne.
- `src/block_tx.rs`: seoltóirí blocálacha `Tx`, `MTx` agus `WeakTx`.
- `src/block_rx.rs`: íocairí blocálacha `Rx`, `MRx`, `WeakRx` agus radhairc léarála.
- `src/async_tx.rs`: seoltóirí asinchrónacha `AsyncTx`, `MAsyncTx` agus todhchaí seolta gan chlúdach `SendFut`.
- `src/async_rx.rs`: íocairí asinchrónacha `AsyncRx`, `MAsyncRx` agus todhchaí glacadh gan chlúdach `RecvFut`.
- `src/local.rs`: ceithrephointí san amháin snáithín `LocalTx`, `LocalRx` agus todhchaí `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: cruthaíochtaí aon-tháirgeoire aon-íocaire, chomh maith le haicme `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: tógálaí iltháirgeoir-aon-tomhaltóra, chomh maith le hainmneacha cineálacha do `Ring`, `One`, `Seg`, `SegFifo` agus `Null`.
- `src/mpmc.rs`: tógálaí iltháirgeoir-ilthomhaltóra, chomh maith le hainmneacha cineálacha do `Ring`, `One`, `Seg`, `SegFifo` agus `Null`.
- `src/flavor.rs`: sainionadaíochtaí cineálacha staiticiúla `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: inniún `ChanShared`, ag glacadh sraithe buipéad 128-bhitéar chun an cuire agus táscaire tagairt oide a scaradh.
- `src/wait/`: clárlann feithimh `WaitReg`, nód blocála `BlockNode`, nód asinch a bhíonn greamaithe i bhfionraí amach `WaitNode` agus `SingleWait` inline.
- `src/wait_multi.rs`: clárú ilfhánaithe `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` agus `SelectRx`, lena bhunphointí asinch agus leathanna slota.
- `src/typed.rs`: ceann cineála comhchineálach `TypedSelect` agus `TypedToken` do `Select`, a shocraíonn an glacadóir le paraiméid cineál ag an tréimhse comhail.
- `src/sel_state.rs`: léarscáil bith tarlú gan chlúdaigh agus stáda fanachta a roinneann `Select` agus `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` agus `DEFAULT_WEIGHT` do dhíothú meascach meáchain.
- `src/oneshot.rs`: ceantail aonair `OneshotTx`, `OneshotRx` agus pool inniúin `OneshotPool`.
- `src/null.rs`: cuire comhartha dúnachta gan bhuipéad `NullQueue` agus `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` agus `WaitGuard`.
- `src/stream.rs`: cuimsí taimhe cnuicéireachta agus stáda ilchuardaíochta `AsyncStream`, `AsyncSink` atá in athúsáid.
- `src/rt.rs`: modún príobháideach faoi ghné `rt`, a sholáthraíonn `TrimSpare` agus hacha athgabháil bloic fhána; ní eispórtaítear ach `TrimSpare` trí bhun na crate.
- `src/ui_wake.rs`：faoin saintréith `rt`, is geata aon-chuan dhúshócháin UI é `ChanUiGate`, agus athúsáideann sé `SleepGate` ó [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modúl comhairliúcháin áitiúil do gach snáithe don roghnaitheoir faoin ngné `spin-stats` (`Stats`, `take` agus `record_*`).
- `examples/basic.rs`: taispeánant iomlán roghna blocálacha agus troidíocht blocálach go hinsinchrónach.
- `examples/typed_select.rs`: taispeánant roghna blocálacha `TypedSelect` do cheantail aonchineálacha.
- `examples/mem_audit.rs`: staitistiú cuimhne buaite ceantail saoire, ag aithbheartú tagairtí dáilte de réimh trí n-ábhar: cruthú, seoladh amháin, agus díothú.

## Úsáid agus eanga

Is é an t-eisimpleir iomlán seo thíos a oiriúnú do `examples/basic.rs`:

```rust
//! ! Taispeántaíonn sé hio_chan meascach blocálach/asinchrónach, roghna Select agus am-líne rt。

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
  // 1. MPSC blocálach agus Select il-cheannal tras-snaiithín córas oibriúcháin.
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

  // 2. Táirgeoir blocálach -> íocaire asinchrónach hio_exec, le tairseach uairín 4KB.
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

Taispeánann an taispeánant dhá shraith: `blocking select received: ["alpha", "beta"]` (oirdreachas bunaithe ar an n-ord a thagann na hai-chnáithíní táirgeoireacha) agus `hybrid async value: 42`. Teastaíonn gné `rt` don dara codarsnach.

### Cruthaíochtaí

Eascraíonn na feidhmeanna seo a leanas ó `hio_chan::spsc`, `mpsc`, `mpmc` go hainmneach:

- `bounded_block(cap)`: cearcall críochta, seoltóir blocálach agus íocaire blocálach.
- `bounded_async(cap)`: cearcall críochta, seoltóir asinchrónach agus íocaire asinchrónach.
- `bounded_block_async(cap)`: cearcall críochta, seoltóir blocálach agus íocaire asinchrónach.
- `bounded_async_block(cap)`: cearcall críochta, seoltóir asinchrónach agus íocaire blocálach.
- `one_block()`, `one_async()`: cuire tráthaithe toille 1.
- `unbounded_block()`, `unbounded_async()`: cuire seicthe gan chríoch.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: athrúchán FIFO cuimsitheach do chuire seicthe gan chríoch (`SegFifo`), cinnteann uimhir ticéid an t-ord glacadh tras gach táirgeoir, agus tar éis bogadh sláithimh an chlúdaigh, ag costas aon roe ticéid roinnte idir il-tháirgeoirí. Soláthraítear le `mpmc` agus `mpsc` araon.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: ceantail san amháin snáithín do `spsc` agus `mpsc`, ar ais `LocalTx` agus `LocalRx`.
- Taitníonn `mpsc` agus `mpmc` `null_block()`, `null_async()` eile: ceantail comhartha dúnachta, ar ais `CloseHandle` agus íocaire.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` agus `new::<F, S, R>()`: comhghin teirminéal ó `Flavor` saincheaptha; déanann `build_sc` an prótacal tuairimh láimhe éigeantach ar an dá thaobh.

Iarrann na comhghin teirminéal alaisanna péirí: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` agus `AsyncBlockPair<F>`; tá `LocalPair<F>` ar an snáith chéanna ag `spsc` agus `mpsc` chomh maith.

`Seg` ar `mpsc::unbounded_block()`, `mpsc::unbounded_async()` agus `mpsc::unbounded_local_async()` ná cuire gan chríoch a roinntear de réimh snáithín an táirgeoire: laistigh den amháin snáithín táirgeoire, is docht FIFO na seoltaí; idir táirgeoirí éagsúla, níl aon chaighdeán oirdreachais. Bunaithe ar an snáithín, ní ar an nasc seolta, mar sin nuair a bhogtar nasc `MTx`, `MAsyncTx` go dtí snáithín eile, d'fhéadfadh airíonna an naisc sin féin a bheith á gcloí níos mó ná airíonna a seolann an snáithín nua. Má theastaíonn ord aon-naisc tar éis bogadh tras-snáithín, coinneáil an nasc ar an snáithín amháin chun seoladh, nó comhshódigh seoladhu féin.

Nuair a theastaíonn oirdreachas cuimsitheach, bain úsáid as `mpsc::unbounded_block_fifo()` nó `mpsc::unbounded_async_fifo()` (`SegFifo`): coinníonn sé slaights amháin ticéad, feiceann an t-íocaire airíonna gach táirgeoire i gcomhréir le sraithe seolta, ní mhilleann bogadh nasc tras-snáithín an t-ord; costas é gurb iarrthaíonn il-tháirgeoirí ar an aon roe ticéad céanna, titeann tairbh de réir líon táirgeoirí. Má bhaineann tú tairbh agus leanann tú ar oirdreachas laistigh snáithin amháin amháin, úsáid `Seg` réamhshocraithe.

`Seg` ar `mpmc::unbounded_block()`, `mpmc::unbounded_async()` ná an cineál céanna roinne de réimh snáithín an táirgeoire: 16 lán neamhspleách `MpmcSeg` ag láimhsiú il-tháirgeoirí agus il-íocairí, lán-rothlach leictreoin ag íocairí. FIFO laistigh den amháin snáithín táirgeoire, gan oirdreachas idir táirgeoirí éagsúla; tionchar bogadh nasc tras-snáithín mar `mpsc`. Má theastaíonn oirdreachas aon-naisc tras-snáithín nó oirdreachas ticéad cuimsitheach, bain úsáid as `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), ar ais go slait amháin `tail`/`head`, costas é go n-iarrthaimid gach snáithín ar an aon roe ticéad céanna.

16 lán ar an dá `Seg` réamhshocraithe, a shuiteáil ar bhonn éilimh, ní bhuaileann gach lán ach 1 / 2 bhloc uachtar; ceannal folamh buaite thart ar 1.2 KB (MPSC) agus 0.9 KB (MPMC), lán amháin `SegFifo` thart ar 2.0 KB agus 1.4 KB (`u64` iolraí). Ní dháilíonn lán neamhúsáideach aon bhloc airí, ag an chéad seoladh a shuiteáil an t-éire agus a dháil an chéad bhloc (do `u64`: éire 512 bhiit, bloc 2072 / 1024 bhiit); lán-rothlach ag íocairí de réir `used` léarscáil bith, táirgeoir aonair ar lán uimhrithe amháin in aghaidh amháin. Má bhfuil ceantail iolra agus snáithíní seolta beag, roghnaigh `Ring` nó `SegFifo`.

### Ceithrephointí blocálacha

Soláthraíonn `Tx` agus `MTx` `try_send`, `send`, `send_timeout`, `send_batch` agus `send_batch_vec`; soláthraíonn `Rx` agus `MRx` `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` agus `iter`.

Tá `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` ag an dá thaobh mar iarrtaisi stádas, athraíonn `into_async` go ceithrephointí asinchrónacha. Faigheann `downgrade` ar `MTx`, `MRx` `WeakTx`, `WeakRx`, ní choinníonn nasc lag saol an cheantail。

### Ceithrephointí asinchrónacha

Soláthraíonn `AsyncTx`, `MAsyncTx`, `AsyncRx` agus `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` agus `try_recv_batch`, chomh maith le `send_with_timer` agus `recv_with_timer`. Nuair a bhíonn `rt` cumasaithe, tá `send_timeout`, `recv_timeout`, `bind_ui_wake` agus `register_reclaim` ann freisin. Tugann `downgrade` ar `MAsyncTx` agus `MAsyncRx` `WeakAsyncTx` agus `WeakAsyncRx`; ní fhadaíonn cluascaigh lagsa saolré na canála.

baineann `AsyncTx` agus `AsyncRx` úsáid as clárú le slota fanachta amháin; glacann `send`, `recv` agus a leaganacha amaithiúna `&mut self` go heisiach, agus mar sin ní féidir ach `future` amháin a bheith ar fionraí ag an gcomhéadan céanna; baineann `MAsyncTx` agus `MAsyncRx` úsáid as clárú il-fhanaitheora, agus fós `&self` atá acu, mar sin is féidir iad a fhánacht go comhuaineach.

núair a thógtar `AsyncStream` agus `AsyncSink`, glacann siad `AsyncRx` agus `AsyncTx` faoi seach go heisiach (`new(&mut rx)`, `new(&mut tx)`), agus sábhálann siad stádas na `future` thar iompraíochtaí feithimhíochta, chun iad a athiompaíochtú ag an lipéad `select` do sheoladh agus glacadh.

### Ceantail san amháin snáithín

Nuair a úsáidtear an dá thaobh san amháin snáithín, ní costas amháin é sceáil phrotacail asuiscíonna. Ar ais `LocalTx`, `LocalRx` ó chruthaíochtaí mar `spsc::bounded_local_async`, `mpsc::bounded_local_async`, ní `!Send` iad na ceithrephointí ná na todhchaí a ghineann `send`, `recv` de bharr `PhantomData<Rc<()>>`; diúltaíonn an t-ianntóir bogadh tras-snáithín, léimann an t-inniún `sc_fence`, `light_barrier` agus sceáil imeada stopáil de bharr sin.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// San amháin snáithín, is féidir seoladh/glacadh neamh-blocálach go díreach, ní stophaidh sé ach mura n-athraíonn sé.
tx.try_send(1).expect("poit saor ann");
assert_eq!(rx.try_recv().expect("san cuire"), 1);

// Nuair atá an chiorcal lán, cláraíonn todhchaí seolta asuiscíonn, fanann ar an taobh eile san amháin snáithín chun a bhaint as an gcuire.
let send_fut = tx.send(2);
drop(send_fut);
```

Soláthraíonn `LocalTx` `try_send`, `send`, `try_send_batch` agus iarrtaisi stádas; soláthraíonn `LocalRx` `try_recv`, `recv`, `try_recv_batch` agus iarrtaisi stádas. Is féidir `LocalTx` ar `mpsc` a chruthú san amháin snáithín, ní féidir `LocalTx` ar `spsc` a chruthú.

Ní chuir ceithrephointí san amháin snáithín ar fáil: seoladh/glacadh blocálach, `into_blocking`, nascanna laga, clárú `Select` agus `register_reclaim`: aistríodh na hinneall seo don snáithín eile nó d'introdh teorainneacha tras-snáithín, in chomhdhéanamh leis an gcomhtháthas sceáil.

### Prótacal asuiscíonna

tá dhá bhealach ann chun na heití Decker idir-snáithíní a dhúnadh; ag an tógáil, roghnaítear ceann amháin de réir an ardáin agus na tola (`shared::async_sc` / `shared::async_sc_bounded`; leanann comhéadain bhacainní agus comhéadain asionra an riail chéanna, agus ní dhéanann ach an tógáil mheascach an comhéadan bacainní a shocrú mar an ceann neamhshiméadrach):

- Neamh-chiméadach: ar an gcosán tanaí, ní dhéanann an táirgeoir ach `light_barrier`; ar Linux áit a bhfuil `MEMBARRIER_CMD_PRIVATE_EXPEDITED` cláraithe (nó Windows), is é `compiler_fence` é, is é sin nialas sceáil gáirdiúin in aghaidh gach airí; íocann an taobh stopálaithe uathúil `heavy_barrier` leibhéis próisis (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Chiméadach SC: déanann an dá thaobh uathúil `fence(SeqCst)` idir foilsíocht agus tástáil, thart ar 7.5 ns in aghaidh gach airí, ach ní theastaíonn athnuachan leibhéis próisis don stopáil.

Bealach neamhshiméadrach: sábháiltear dhá mhúrlann in aghaidh gach teachtaireachta, agus níl an costas ann ach nuair a stopann go cinntí. Nuair a bhíonn an ráta stoifhe íseal, bíonn sé níos tapúla (cásanna sruthaithe −25% −44%), ach nuair a bhíonn stoifaíocht dláth, tá gá 1.5–1.6 uair níos moile (foirm ping-pong le comhtháthas 1). Mar sin, is é luach réamhshocraithe gnothach pointí teoranta ná: `cap <= ASYNC_SC_MAX_BOUND` (256) → SC, agus `cap > 256` le pointí neamh-theoranta → comhlacht neamhshiméadrach réamhshocraithe an phláta; roghnaíonn `Multiplex` an taobh de réir comhtháthais gach sreabh. Tá líne comparáide `_asym` ag cásanna `chan/rt_*_park`, agus tá líne comparáide `_sc` ag cásanna `chan/rt_*_b100`; úsáideann `./tool/benchGuard.js` a gcórais mheáin chun deireanna an rialúcháin seo a choimeád.

### Roghna

cruthaíonn `Select::new(mode)` roghnóir; tarraingíonn `add` `Result<usize, SelectError>` ar ais, agus nuair a éiríonn leis, iompraíonn sé uimhir an tslota; baineann `remove` an clárú de, agus comhaireann `active_cnt` na cainéil chláraithe. Ní féidir le glactha céanna ach slota amháin a ghlacadh sa roghnóir, agus ní féidir le glactha aon-fhanaitheora (SPSC/MPSC) ach roghnóir amháin a nascadh aige amháin; má sháraítear aon cheann de na srianta sin, tarraingítear `SelectError::AlreadySelected` ar ais agus fanann an nascadh roimhe seo mar atá. Is féidir le glactha il-fhanaitheora (MPMC) a roinnt idir roghnóirí. Ní chláraíonn roghnóir níos mó ná `sel_state::SLOT_CAP` slota; nuair a sáraítear an teorainn sin, tarraingíonn `add` `SelectError::Full` ar ais; ní athraíonn `add` a dhiúltaítear don mhaisc bhíodh, agus ní bhraitheann costas an chláraithe ar líon na gcainéal atá cláraithe cheana.

Fanacht blocálach: `try_select`, `select`, `select_timeout`; fanacht asinchrónach: `select_async`, `select_with_timer`, aistríonn `select_timeout_async` an tairseach uairín faoi `rt`. Cinneann `Rr`, `Rand`, `Bias` ar `SelectMode` an t-ord scanála nuair a bhíonn il-cheannal réidh ag an am céanna。

Léann `SelectToken::slot_idx` uimhir an tslise, faigheann `recv` an t-airí ón íocaire comhfhreagrach; má dhíghníomhachtar an chomhartha gan iúsc, scaoiltear an tslí a rinneadh áirithe.

tugann `state` `sel_state::SelState` ar ais a roinntear idir an roghnóir agus gach painéil; is féidir le snáithíní eile é a úsáid chun stádas na fanachta a fhiosrú (`is_waiting_sc`), mar ní théann an roghnóir féin thar snáithíní.

Nuair a bhíonn cineálacha comhionanna ag roinnt glacadóirí, is féidir `TypedSelect` a úsáid: socraíonn sé cineál an ghlacadóra sa shíniú, agus ag rithnóiméar níl ann ach `Select` a úsáideann `SelectMode::Rr`; tá na sliotáin, an maitrís bhit, an scanadh idir cineálacha comhionanna agus an prótacal dúisithe díreach mar an gcéanna; ní dhéanann an paraiméadar cineáil ach glacadóirí de chineálacha éagsúla a dhiúltú ag am comhchlárúcháin. Tá an comhéadan mar an gcéanna le `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; faoi `rt`, tá `select_timeout_async` ar fáil freisin. Tugann `TypedToken::slot_idx` an sliotán, agus tógann `recv(&R)` an teachtaireacht.

Is é an t-eisimpleir seo thíos a oiriúnú do `examples/typed_select.rs`:

```rust
//! Léiríonn sé úsáid `TypedSelect` a bhfuil a chineál socraithe ar chainéil den chineál céanna.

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

Cruthaíonn `Multiplex::new()` il-sruth úsáid il-úsáide aonchineálacha, ceanglaíonn `bounded_tx`, `bounded_tx_with_weight` seoltóirí agus ar ais `MTx`. Díothú blocálach: `try_recv`, `recv`, `recv_timeout`; díothú asinchrónach: `recv_async`, `recv_with_timer`, aistríonn `recv_timeout_async` an tairseach uairín faoi `rt`. Gach ceannal gach cuair, ní dhíotann sé níos mó ná meáchan airí, is é `DEFAULT_WEIGHT` 128.

### Ceantail aonair

Tugann `oneshot::channel()` `(OneshotTx, OneshotRx)` ar ais. Ní féidir `send(self, val)` a thionól ach uair amháin ag an seoltaí; blocálann an glacadóir chun léamh le `try_recv`, `recv` nó `recv_timeout`, nó féadann sé a bheith úsáidte go díreach mar `Future` nó `recv_with_timer` a thionól chun fanacht go hasionach; nuair a bhíonn `rt` cumasaithe, tá `recv_timeout_async` agus `bind_ui_wake` ar fáil freisin.

Buaileann `OneshotPool::new(cap)` go hárdhe `cap` inniúin, faigheann `channel()` agus ar ais tar éis críochnú, roghnaíonn iarrtacha ina dhiaidh sin úsáid as inniúin buaite.

### Comhartha dúnachta

Ar ais `CloseHandle` agus íocaire ó `mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()`.

féadfar `CloseHandle` a chóipeáil; tugann `tx_cnt` líon na láimhseálaithe atá fágtha ar ais, agus ídíonn `close` an láimhseáil reatha go follasach; tuairiscíonn `is_closed` ar láimhseáil an tseoltaí an bhfuil na glacthaí go léir tar éis imeacht. Nuair a scaoiltear an láimhseáil dheireanach, tugann `recv` ar an nglacthaí earráid dhúntha ar ais.

### Grúpaí fanachta

`WaitGroup::new`, `with_data`, `with_threshold` cruthaíonn grúpaí fanachta; déanann `guard` `WaitGuard` a dhíorthú, agus nuair a scriostar an t-eallaí, laghdaíonn an comhaireamh faoi aon; coigeartaíonn `set_threshold` an tairseach dúisithe go dinimiciúil; úsáidtear `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` chun fiosrú agus fanacht; nuair a bhíonn `rt` cinnithe, tá `bind_ui_wake` ar fáil freisin.

Cuirtear tairseach do `InlineWaitGroup` le gné ginearála, soláthraíonn `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, is féidir é féin a uchtú laistigh de struchtúr.

### Tomhas cuimhne

Suiteáilann `examples/mem_audit.rs` dhaileoraí uimhrithe, ar aghaidh gach cineál ceantail, taispeánann sé trí thearrgáil chruinn dáil grádáin: tar éis cruthaithe, tar éis seoladh aonair airí, agus bloic uachtar a bhuaítear fós tar éis díothú.

```sh
cargo run -p hio_chan --example mem_audit
```

Taispeánann cuid inmheánach freisin le `size_of` go leor. Buaileann ciorcalla críochta agus bloic airí go príomha ar an gcuid grádáin, buaileann nascanna agus ailt lán-roinnte go príomha ar an gcuid inmheánach.

### Oibríochtaí aonair agus earráidí

Ligann `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` do chód ginearáilí ceithrephointí aonchineálacha a láimhseáil go comhghairid.

Earráidí de réir oibríochta: tá `Full`, `Closed` ag `TrySendErr`, léiríonn `SendErr` go ndún gach íocaire, tá `Timeout`, `Closed` ag `SendTimeoutErr`, tá `Empty`, `Closed` ag `TryRecvErr`, léiríonn `RecvErr` go ndún gach seoltóir, tá `Timeout`, `Closed` ag `RecvTimeoutErr`. D'fhéadfá an t-airí a fháil ar ais trí `into_inner` ó gach earráid seolta teipthe.

## Mionsonraí Tástála Performathe

${ ./bench/detail.md }
