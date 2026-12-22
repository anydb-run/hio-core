# hio_chan

hio kanalite raamatukogu: sama lukuvaba järjekordade tuum pakub korraga nii blokeerivaid kui ka asünkroonseid lõppepunkte.

Kanali loomisel määratakse staatne liik; lõppepunkte saab nullkopiiga ümber suunata. Peatamise ja ärkamise ootelnode on fikseeritud future'sse või kutseja stagi raamidesse; tavaline saatmine ja vastuvõtmine ei eralda heapmälu.

## Jõudluse hindamine

${ ./bench.md }

## Põhiomadused

- Stagi fikseeritud ootelnode: `SingleWait` on sisetatult kanali tuumas, `WaitNode` on otse `RecvFut` ja `SendFut` väli; asünkroonne ja blokeeriv peatamine jagavad sama olekumasinat, ooteteedel ei mähita paki.
- Staatne liik: `spsc`, `mpsc`, `mpmc` valitakse koodikompileerimisel – järjekorda, tootmis- ja tarbimisarv ning oote-reister; `Single` ja `Multi` näitavad, kas käsitse saab kloonida ja jagada threadide vahel.
- Blokeerivate ja asünkroonsete lõppepunktide vahetus: neli konksutakompositsiooni katavad blokeeriva, asünkroonse ja segatud saatmise/vastuvõtmise; `into_async` ja `into_blocking` viivad tuuma omandit üle ilma andmeid kopeerimata.
- Ühekordse atomse lugemine-ja-kirjutamisel põhinev ühekordne kanal: `oneshot` kasutab saatja ja vastuvõtja igaühe väljumismärgist, et määrata tuuma omand; juba läbi viidud voorul vastuvõtja poolt ei ole atomset operatsiooni; `OneshotPool` taaskasutab tuuma, et vältida korduvaid eraldusi.
- Suletuste hääletus: `NullQueue` ei kanna sõnumeid, vaid hääletab, et kõik saatjad on suletud; `CloseHandle` on kloonitav, viimase käsitse vabastamisel või ekspliitsilisel `close`-il ärkavad vastuvõtjad.
- Tihendatud ootegrupp: `WaitGroup` pakkib ootemärgi, kaitsearvu ja omanikuarvu ühe 64-bitsi atomseks sõnaks; `guard` ja kaitsehävitus teevad igaüks ühe atomse uuenduse; `InlineWaitGroup` saab otseselt sisse ehitada.
- Marsruutimisprimitiivid: `Select` registreerib bitmapiga kuni 64 kanali saabumissündmusi, ületades piiri liidab vajadusel ülevoolusõnu, toetades blokeerivat ja asünkroonset ootamist; kui aktiivsed slott on sama tüüpi, toimub kogu ringi skaneerimine ühe monomorfse funktsiooni sees. `TypedSelect` fikseerib signatuuri vastuvõtja tüübi, ajajooksul kasutab sama ringmarsruutimist nagu `Select`, kasutades tüüpiparameetreid ainult koompileerimisel heterogeensete vastuvõtjate tagasilükkamiseks; `Multiplex` tühjendab isomorfseid kanaleid iga kanali kaalu järgi.
- Sama-threadi kanalid: `*_local_async` tagastab `!Send` lõppepunktid; koodur tagab, et mõlemad pooled jäävad samasse threadi, tuum seega sulgeb kõik tuumaülekaud ärkamise kindlused.
- Äratamisprotokoll valitakse platvormi ja mahuti järgi: ristniidulistepunktide loomisel määratakse protokoll vastavalt `barrier::light_barrier_free()`-le ja mahutile; Linuxis on registreeritud kiirendus `membarrier`, Windowsis kasutavad suured mahutid ja piiramatud punktid asümmeetrilist protokolli „kuum tee nulli riistvaraliste barjääriga + seisma jääval pool ühe protsessitasandi värskendusega“, väikesed mahutid (`cap <= ASYNC_SC_MAX_BOUND`, 256) ja ülejäänud platvormid säilitavad sümmeetrilise SC, vt `shared::async_sc_bounded`.
- Valikuline ajajõu (runtime) integratsioon: `rt` lubamisel liidetakse sama-tuum ärkamine null-atomse LIFO jaotisse, aegumine taaskasutab 4 KB ajatüüri ning 1 Hz haak korda segmenteeritud järjekordade vabad blokid.

## Omaduste juhe

- Vaikimisi koost (tühi omadus): kanalid, blokeerivad ja asünkroonsed punktid, teevalik, ootegrupid, ühekordsed kanalid ja sulgemisside
- `rt` (mitte vaikimisi): toob sisse [hio_exec](https://docs.rs/hio_exec); lisab asünkroonsetele punktidele `send_timeout` ja `recv_timeout` ning ka `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ja UI äratamisvärava
- `spin-stats` (mitte vaikimisi): niidilokaalne valiku loendur (`spin_stat::Stats`, `take` ja `record_*`), mis edastab ka `hio_queue/spin-stats`; teevalik registreerib niidi kaupa pesaotsingute arvu; kui omadus on vaikimisi välja lülitatud, on loendurkulu null

`rt` moodul on ise `pub(crate)` ja ei avaldata väljapoole; lubamisel eksportida ainult `TrimSpare` crate juure kaudu, UI ärkamisvaht eksportida `ui_wake` mooduli ja `ChanUiGate` kaudu.

Asünkroonsed lõppepunktid ei sõltu `rt`-st: `send` ja `recv` loovad null-pakendiga future, `send_with_timer` ja `recv_with_timer` aktsepteerivad suvalisi taimeriga future.

## Failide paigutus

- `src/lib.rs`: moduli deklaratsioonid, lõppepunktide ja veatüüpide uueks eksportimiseks ning `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ühtseks traitiks.
- `src/error.rs`: kanali operatsioonide ja aegumise veatüübid.
- `src/block_tx.rs`: blokeerivad saatjapooled `Tx`, `MTx` ja `WeakTx`.
- `src/block_rx.rs`: blokeerivad vastuvõtjapooled `Rx`, `MRx`, `WeakRx` ja iteraatoriga vaated.
- `src/async_tx.rs`: asünkroonsed saatjapooled `AsyncTx`, `MAsyncTx` ja null-pakendiga saatja future `SendFut`.
- `src/async_rx.rs`: asünkroonsed vastuvõtjapooled `AsyncRx`, `MAsyncRx` ja null-pakendiga vastuvõtja future `RecvFut`.
- `src/local.rs`: sama-threadi lõppepunktid `LocalTx`, `LocalRx` ja `!Send` future `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: ühe tootja ja ühe tarbija konstruktorid ning `Ring`, `One`, `Seg` liikide sünonüümid.
- `src/mpsc.rs`: mitme tootja ja ühe tarbija konstruktorid ning liigid `Ring`, `One`, `Seg`, `SegFifo` ja `Null` aliasitena.
- `src/mpmc.rs`: mitme tootja ja mitme tarbija konstruktorid ning liigid `Ring`, `One`, `Seg`, `SegFifo` ja `Null` aliasitena.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` staatsete liikide määramised.
- `src/shared.rs`: `ChanShared` tuum, mis eraldab 128-bajti kahe puhvrirea abil järjekorda ja külmaks viidatud-arvu.
- `src/wait/`: oote register `WaitReg`, blokeeriv sõlm `BlockNode`, asünkroonne sõlm `WaitNode`, mida saab fikseerida Future'isse, ja sissesõritud `SingleWait`.
- `src/wait_multi.rs`: mitme ootaja reister `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ja `SelectRx`, sealhulgas asünkroonsed sisened ja sloti implementatsioonid.
- `src/typed.rs`: `Select`-i homogeense tüübi karp `TypedSelect` ja `TypedToken`, fikseerib vastuvõtja koompileerimisel tüüpiparameetritega.
- `src/sel_state.rs`: `Select` ja `Multiplex` jagatud lukuvaba saabumise bitikaart ja ooteolek.
- `src/mux.rs`: kaalustatud partiipõhise tühjendamise `Multiplex`, `Mux` ja `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: ühekordne kanal `OneshotTx`, `OneshotRx` ja tuumapakk `OneshotPool`.
- `src/null.rs`: nullpuhverdusega suletuste hääletusjärjekord `NullQueue` ja `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ja `WaitGuard`.
- `src/stream.rs`: aegumise võiduabiabi ning taaskasutatavad `AsyncStream`, `AsyncSink` ringiküsimise olekud.
- `src/rt.rs`: privaatne moodul `rt` funktsionaalsuse all; pakub `TrimSpare` ja vabade plokkide taastamishaake, eksportida ainult `TrimSpare` crate juure kaudu.
- `src/ui_wake.rs`: `rt` funktsionaalsuse all asuv ühepoolse tõusuvarega UI-äratuse värav `ChanUiGate`, mis taaskasutab [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) `SleepGate`-i.
- `src/spin_stat.rs`: `spin-stats` omaduse all niidilokaalne valiku loendurimoodul (`Stats`, `take` ja `record_*`).
- `examples/basic.rs`: täisdemo blokeerivast suunamisest ja blokeeriva üleminekust asünkroonseks.
- `examples/typed_select.rs`: samatüübi kanalite `TypedSelect`-i blokeeriva suunamise demo.
- `examples/mem_audit.rs`: loeb vaba kanali alaline mälu ja esitab kolm eralduse sündmust: pärast konksutamist, pärast ühe sõnumi saatmist ning pärast tühjendamist allesjäänud varublokid.

## Kasutus ja liidesed

Järgnev täisnäide vastab `examples/basic.rs`-ile:

```rust
//! Näitab blokeeriva ja asünkroonse segu hio_chan-ka, Select suunamist ja rt aegumist.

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
  // 1. Blokeeriv MPSC ja operatsioonisüsteemi threadide vaheline mitme-kanali Select.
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

  // 2. Blokeeriv tootja -> asünkroonne hio_exec vastuvõtjapool, 4 KB ajatüüriga aegumisega.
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

Demo väljund on kaks rida: `blocking select received: ["alpha", "beta"]` (järjekord sõltub kahe tootja-threadi järjestusest) ja `hybrid async value: 42`. Teine osa nõuab `rt` omaduse lubamist.

### Konstruktorid

`hio_chan::spsc`, `mpsc`, `mpmc` eksportivad igaüks järgmised funktsioonid:

- `bounded_block(cap)`: piiratud ring, blokeeriv saatjapool ja blokeeriv vastuvõtjapool.
- `bounded_async(cap)`: piiratud ring, asünkroonne saatjapool ja asünkroonne vastuvõtjapool.
- `bounded_block_async(cap)`: piiratud ring, blokeeriv saatjapool ja asünkroonne vastuvõtjapool.
- `bounded_async_block(cap)`: piiratud ring, asünkroonne saatjapool ja blokeeriv vastuvõtjapool.
- `one_block()`, `one_async()`: mahutavusega 1 üleandmiskärjekord.
- `unbounded_block()`, `unbounded_async()`: piiramata segmentaarkärjekord.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: piiramata segmentaarkärjekorra globaalne FIFO-variant (`SegFifo`); piletinumber tagab vastuvõtmise järjekorra üle kõigi tootjate ning käsitse threadidevahelise liikumise järelgi, hinnana mitme tootja jagatud üks piletinumbri rida. `mpmc` ja `mpsc` pakuvad mõlemad.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` ja `mpsc` sama-threadi kanalid, tagastavad `LocalTx` ja `LocalRx`.
- `mpsc` ja `mpmc` pakuvad lisaks `null_block()`, `null_async()`: suletuste hääletuskanal, tagastab `CloseHandle` ja vastuvõtjapool.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ja `new::<F, S, R>()`: moodustavad lõppu punkti kohandatud `Flavor`'st; `build_sc` seab mõlema lõpu ärkamiskokkuleppe.

Konstruktored tagastavad lõppupunkti paari pseudonime: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ja `AsyncBlockPair<F>`; `spsc` ja `mpsc` omavad lisaks sama vörtsu `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ja `mpsc::unbounded_local_async()` `Seg` on tootja-threadi kaupa jagatud piiramata kärjekord: sama tootja-threadi sisetamine on rangelt FIFO, erinevate tootjate vahel ei ole järjekorra garantiid. Jagamine põhineb threadil, mitte saatja käsitsel, seega kui `MTx` või `MAsyncTx` käsitse viiakse teise threadi, võib selle käsitse enda varasemad sõnumid saabuda hiljem kui uue threadi saadetud sõnumid. Kui vajalik säilitada ühe käsitse järjekord threadidevahelise liikumise järel, hoidke seda käsitsel ühes threadis saatmiseks või sünkroonige saatmist ise.

Globaalse järjekorra vajadusel kasutage `mpsc::unbounded_block_fifo()` või `mpsc::unbounded_async_fifo()` (`SegFifo`): see hoiab üht piletijärge, vastuvõtjapool näeb kõigi tootjate sõnumeid saatmisjärjekorras, käsitse threadidevaheline liikumine ei häiri järjekorda; hind on see, et iga tootja iga sõnumi saatmisel peab konkureerima sama piletinumbri puhvrirea pärast, läbilaskevõime langeb tootjate arvuga. Kui läbilaskevõime on esmatähtis ja toetub ainult ühe threadi sisetamise järjekorra, kasutage vaikimisi `Seg`-i.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` `Seg` on samuti tootja-threadi kaupa jagatud: 16 sõltumatut `MpmcSeg` liini igaüks teenindab mitut tootjat ja mitut tarbijat, tarbijad skaneerivad ringipõhimõttel liinide vahel. Sama tootja-threadi sees on FIFO, erinevate tootjate vahel järjestust pole; käsitse threadidevahelise liikumise mõju on sama nagu `mpsc`-il. Ühe käsitse threadidevahelise järjekorra või globaalse piletijärjekorra vajadusel kasutage `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), mis tagasi ühele `tail`/`head` järgle, hinnana kõik threadid konkureerivad sama piletinumbri rida pärast.

Kahe vaikimisi `Seg`-i 16 liini paigaldatakse vastavalt vajadusele, igaüks kaheletab ainult 1/2 varublokki; tühi kanali alaline suurus on umbes 1,2 KB (MPSC) ja 0,9 KB (MPMC), ühe liini `SegFifo` umbes 2,0 KB ja 1,4 KB (`u64` koormus). Kasutamata liinid ei eralda sõnumiblokke; iga tootja-liini esimese saatmise paigaldatakse kest ja eraldatak esimene blokk (`u64` korral kest 512 bahti, blokk 2072/1024 bahti); tarbijad skaneerivad `used` bitikaartide järgi, isegi üksik tootja kõrge numbriga liinis uurib ainult ühte liini. Kui kanaleid on palju ja saatja-threads on vähe, eelista `Ring`-i või `SegFifo`-t.

### Blokeerivad lõppepunktid

`Tx` ja `MTx` pakuvad `try_send`, `send`, `send_timeout`, `send_batch` ja `send_batch_vec`; `Rx` ja `MRx` pakuvad `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Mõlemad pooled omavad `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` olekute küsijaid; `into_async` muudab asünkroonseks lõppepunkti. `MTx` ja `MRx` `downgrade` annab `WeakTx` ja `WeakRx`; nõrk käsitse ei pika kanali elu.

### Asünkroonsed lõppepunktid

`AsyncTx`, `MAsyncTx`, `AsyncRx` ja `MAsyncRx` pakuvad `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` ning `send_with_timer` ja `recv_with_timer`. `rt` lubamisel lisaks `send_timeout`, `recv_timeout`, `bind_ui_wake` ja `register_reclaim`. `MAsyncTx` ja `MAsyncRx` `downgrade` annab `WeakAsyncTx` ja `WeakAsyncRx`; nõrgad käepited ei venita kanali eluiga.

`AsyncTx` ja `AsyncRx` kasutavad ühe ootepesa registrit; `send`, `recv` ning nende ajastusvariandid laenavad eksklusiivselt `&mut self`, mistõttu saab ühel otseühendusel korraga olla ainult üks peatatud future; `MAsyncTx` ja `MAsyncRx` kasutavad mitme ootepealse registrit, säilitavad `&self` ja võimaldavad paralleelset ootamist.

`AsyncStream` ja `AsyncSink` laenavad konstrueerimisel vastavalt eksklusiivselt `AsyncRx`-i ja `AsyncTx`-i (`new(&mut rx)`, `new(&mut tx)`), salvestades future oleku üle tsüklivahetuste, et select-tsükkel saaks neid korduvalt uurida andmete saatmiseks ja vastu võtmiseks.

### Sama-threadi kanalid

Kui mõlemad pooled kasutatakse samas threadis, on ärkamislepingu kindlused ainult kulud. `spsc::bounded_local_async`, `mpsc::bounded_local_async` jt konstruktorid tagastavad `LocalTx` ja `LocalRx`; nende `PhantomData<Rc<()>>` teeb lõppepunktid ja `send`, `recv` loodud future'ad kõik `!Send`-iks; koodur keelab threadidevahelise liikumise, tuum vastavalt hüppab üle `sc_fence`, `light_barrier` ja parkimiskülje kindluse.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Samas threadis saab otse mittablokeerivalt saata ja vastuvõtta; vaheldumisi toimides ei peatu kunagi.
tx.try_send(1).expect("on vaba koht");
assert_eq!(rx.try_recv().expect("järjekorda lisatud"), 1);

// Kui ring on täis, registreerib send future ärkamise, ootab sama threadi vastaspoolt välja võtmist.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` pakub `try_send`, `send`, `try_send_batch` ja olekute küsija; `LocalRx` pakub `try_recv`, `recv`, `try_recv_batch` ja olekute küsija. `mpsc` `LocalTx` saab samas threadis kloonida, `spsc`-i ei saa.

Sama-threadi lõppepunktid ei paku blokeerivat saatmist/vastuvõtmist, `into_blocking`-i, nõrku käsitsi, `Select` registreerimist ega `register_reclaim`-i: need liidesed annaksid tuuma teisele threadile või toocks threadidevahelise piiri, mis on vastuolus kindluseideta eeldusega.

### Ärarkumisleping

Voogudevahelistel otseühendustel on kaks Dekkari serva sulgemise strateegiat, mis valitakse konstrueerimisel platvormi ja mahutavuse põhjal (`shared::async_sc` / `shared::async_sc_bounded`; blokeerivad ja asünkroonsed otseühendid järgivad sama reeglit ning ainult segakonstruktsioon määrab blokeeriva otseühenduse asümmeetrilisele poolele):

- Asümmeetriline: kuumal teel teeb tootja ainult `light_barrier`-i; Linuxil, kus on registreeritud `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (või Windowsil), on see `compiler_fence`, st null riistvaralisi kindlusi sõnumi kohta; parkimise poolt maksab üks kord protsessitasemel `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Sümmeetriline SC: mõlemad pooled teevad avaldamise ja uurimise vahel igaüks ühe `fence(SeqCst)`; umbes 7,5 ns sõnumi kohta, aga parkimise ei pea protsessitasemel värskendamist.

Asümmeetriline skeem säästab iga sõnumi kohta kahte fense'i, kuid maksumus realiseerub alles tegeliku parkimise korral. Madala parkimismäära juures on see kiirem (läbipuseseenariodes −25 % −44 %), kuid tiheda parkimise juures jääb see 1,5–1,6 korda aeglasemaks (ping-pong kuju, maht 1). Seetõttu on piiratud otsapunkti vaikimisi väärtus: `cap <= ASYNC_SC_MAX_BOUND`（256）juures kasutatakse SC-d, `cap > 256` juures ja piiramatu otsapunktid kasutavad platvormi vaikimisi asümmeetrilist protokoli; `Multiplex` valib iga vooga selle mahu põhjal vastava poole. `chan/rt_*_park` stsenaariumides on `_asym` võrdlusrida, `chan/rt_*_b100` stsenaariumides on `_sc` võrdlusrida, `./tool/benchGuard.js` hoiab nende mediaanse suhtega selle reegli mõlemat äärt.

### Suunamine

`Select::new(mode)` loob valija; `add` tagastab `Result<usize, SelectError>` ja sisaldab edukuse korral pesa numbrit; `remove` tühistab registreerimise; `active_cnt` loendab registreeritud kanaleid. Üks ja sama vastuvõtupool hõivab valijas maksimaalselt ühe pesa ning ühe ootepealse (SPSC/MPSC) vastuvõtupool võib korraga olla seotud ainult ühe valijaga; kummagi piirangu rikkumisel tagastatakse `SelectError::AlreadySelected` ja varasem seotus jääb muutumatuks. Mitme ootepealse (MPMC) vastuvõtupooli võivad jagada mitu valijat. Valija võib registreerida maksimaalselt `sel_state::SLOT_CAP` pesa; selle piiri ületamisel tagastab `add` `SelectError::Full`. Tagasilükatud `add` ei muuda valmisoleku bitimaski ning registreerimise kulu ei sõltu juba registreeritud kanalite arvust.

Blokeeriv ootamine kasutab `try_select`, `select`, `select_timeout`; asünkroonne ootamine kasutab `select_async`, `select_with_timer`; `select_timeout_async` taaskasutab `rt` all ajatüüri. `SelectMode` `Rr`, `Rand`, `Bias` määravad mitme kanali samal ajal valmisolekul skaneerimise järjekorda.

`SelectToken::slot_idx` loeb koha numbri; `recv` võtab sõnumi vastava vastuvõtjapoolelt; kui tokeni ei tarbita ja see hävitatakse, vabastatakse reserveeritud koht.

`state` tagastab valija ja kanalite vahel jagatava `sel_state::SelState`; teised voogud saavad selle abil jälgida ooteolekut (`is_waiting_sc`), sest valija ise ei ole voogudevaheline.

Kui mitu vastuvõtjat on sama tüüpi, saab kasutada `TypedSelect`: see fikseerib allkirjas vastuvõtja tüübi ning tööajal kasutab see `SelectMode::Rr`-ga `Select`-i; pesad, bitikaardid, sama tüübi skaneerimine ja äratamisprotokoll on täiesti samad; tüüpiparameeter tagab ainult selle, et erinevat tüüpi vastuvõtjad tagatakse kompilatsiooniajal. Liides on sama mis `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` all on lisaks `select_timeout_async`. `TypedToken::slot_idx` annab pesa numbri ning `recv(&R)` võtab sõnumi välja.

Järgnev demo vastab `examples/typed_select.rs`-ile:

```rust
//! Näitab, kuidas kasutada samatüüpi kanalite puhul tüübikindlat `TypedSelect`-i.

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

`Multiplex::new()` loob isomorfsese mitmevoogu režiimera; `bounded_tx` ja `bounded_tx_with_weight` ühendavad saatjapooli ja tagastavad `MTx`. Blokeeriv tühjendus kasutab `try_recv`, `recv`, `recv_timeout`; asünkroonne tühjendus kasutab `recv_async`, `recv_with_timer`; `recv_timeout_async` taaskasutab `rt` all ajatüüri. Iga kanal tühjeneb voorus maksimumi kaalu sõnumini; `DEFAULT_WEIGHT` on 128.

### Ühekordsed kanalid

`oneshot::channel()` tagastab `(OneshotTx, OneshotRx)`. Saatja `send(self, val)` võib kutsuda ainult üks kord; vastuvõtja kasutab blokeerivaks lugemiseks `try_recv`, `recv` ja `recv_timeout` või võib toimida otse `Future`-ina või kutsuda `recv_with_timer` asünkroonseks ootamiseks; kui `rt` on lubatud, on saadaval ka `recv_timeout_async` ja `bind_ui_wake`.

`OneshotPool::new(cap)` puhverdatab maksimaalselt `cap` tuuma; `channel()` võtab kasutusele ja tagastab lõpetamisel; järgmised taotlused eelistavad puhvris olevat tuuma.

### Suletuste hääletus

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` tagastavad `CloseHandle` ja vastuvõtjapool.

`CloseHandle` on kloonitav; `tx_cnt` tagastab allesolevate käepidmete arvu; `close` tarbib väljendatult praeguse käepidme; saatva poole käepidme `is_closed` teatab, kas kõik vastuvõtupoole käepidmed on juba lõpetatud. Viimase käepidme vabastamisel tagastab vastuvõtupool `recv`-ist sulgemisvea.

### Ootegrupid

`WaitGroup::new`, `with_data` ja `with_threshold` loovad ootegrupi; `guard` genereerib `WaitGuard`-i, mille destruktor vähendab loendurit ühe võrra; `set_threshold` muudab äratamisläve dünaamiliselt; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` ja `wait_async` võimaldavad andmeid pärida ja oodata; kui `rt` on lubatud, on saadaval ka `bind_ui_wake`.

`InlineWaitGroup` annab konstandiga üldistatud künnise; pakub `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; ise saab sisse ehitada struktuuri.

### Mälumõõdud

`examples/mem_audit.rs` paigaldab luguri eraldaja; iga kanali tüübi korral trübib kolm täpset heap-eralduse sündmust: pärast konksutamist, pärast ühe sõnumi saatmist ning pärast tühjendamist allesjäänud varublokid.

```sh
cargo run -p hio_chan --example mem_audit
```

Sisemiselt paigutatu osa trübitakse eraldi `size_of` abil. Piiratud ringid ja sõnumiblokid on peamiselt heapi osa; käsitsed ja jagatud liinide massiivid on sisemiselt paigutatu osa.

### Ühtsed operatsioonid ja vead

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` võimaldavad üldistatud koodi ühtselt töödelda sama tüübi lõppepunkte.

Vead jagunevad operatsioonide järgi: `TrySendErr` on `Full`, `Closed`; `SendErr` tähendab, et kõik vastuvõtjapooled on suletud; `SendTimeoutErr` on `Timeout`, `Closed`; `TryRecvErr` on `Empty`, `Closed`; `RecvErr` tähendab, et kõik saatjapooled on suletud; `RecvTimeoutErr` on `Timeout`, `Closed`. Kõiki saatmise viga saab sõnumi taastada `into_inner` abil.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
