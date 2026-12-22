# hio_macro

Cáiste na mbeicre prósacha hio a shonraíonn `async fn` mar ionraon nó tástáil a d'fhéadfá a rith go díreach.

Déanann an mheicrú anailís ar airíonna agus ar shíniú na feidhme ag am an chompailtigh, agus síneann sé amach ina ghnáthfheidhm chumhachtaí: coinníonn sé an chorp asinchrónúil bhunaidh istigh, agus tógann sé an rith-am de réir líon na gcroíthe agus an mhodha rith agus tiomáineann é. Nuair nach bhfuil airí nó síniú bailí ann, gineann an mheicrú `compile_error!` ag suíomh an toicéin a bhfuil botún ann.

## Príomhghnéithe

- Ní chuireann sé aon leabharlann mheicre seachtrach isteach: úsáideann an anailís fhoclóireachta agus an parsáil mhíobhríonach díreach an leabharlann chaighniúil `proc_macro` amháin, gan brath ar leabharlanna cosúil le `syn` nó `quote`.
- Is féidir an parsáilí a thástáil go neamhspleách: déanann `src/parse/` chumarscáil ghinearálta de shíneálacha agus de thicéin bhunúsa chun abstracháid, agus atá na tástálacha i `tests/parse.rs`, ag rith seachas an freastalaí `proc_macro`.
- Parsáil airíonna ag am an chompailtigh: brathann `core_cnt`, `mode`, `mock`, `crate` ar aonár, agus bíonn earráid ag an gcaighdeán toicéin chuí d'airí déanach, aithnidh, nó le luach neamhchleamh.
- Croí aonair agus ilchroí siméadrach: tiomáineann `master` future ar an gcroí comhordanóireachta aonair agus fionnaíonn sé an toradh mar atá; ríonn `each` cóip de future ar gach croí agus cuireann sé toraidh gach croí le chéile.
- Tástáil tiománaigh mhock: nuair a bhíonn `mock = true`, athraíonn sé go dtí an `hio_mock::MockDriver` díobhálach, agus is féidir na tástálacha a rith gan an scéidheoraíon córais oibriúcháin a chur i gcomhair.

## Leagan comhaid

- `src/lib.rs`: ionraonta dhá mheicre mbea airí, `main` agus `test`, ináoin choinneáil ticéin, scaipeadh codáin phictéar, agus an lógic síneadh.
- `src/parse/`: parsáilí míobhríonach díreach i Rust. Sainíonn `mod.rs` an múnla ticéan agus cúntóirí choiteann, parsáilann `attr.rs` airíonna paráiméadair, parsáilann `item.rs` `async fn`; tugtar an socrú airí `AttrCfg`, an cur síos ar fheidhm `FnSpec`, agus earráid le síneáil `ParseErr` lasmuigh.

## Úsáid agus comhéagar

Ath-easpórtáiltear `#[hio::main]` agus `#[hio::test]` ag an gcáiste mhóin [hio](https://docs.rs/hio) faoin gcarachtar `macro` atá cnámhtaithe go dtosaitheach; féadfar `hio_macro::main` nó `hio_macro::test` a scríobh go díreach freisin.

Níl siad ag athchur ach ar `async fn`, níl siad ag glacadh ach le paráiméad aonair aonair, agus níl aon pharáiméad ghinearálta, `where` ráitis, glacadóir `self`, ná airí `const`, `unsafe`, `extern` á nglacadh.

Cuirtear `#[test]` le go huathoibríoch nuair nach bhfuil sé ann, agus coinníonn `#[hio::test]` airíonna agus infheictheacht atá ag an gcaighdeán glaochóir, mar sin `#[should_panic]` ag fágáil i ngníomh.

### Paráiméid airí

- `core_cnt = N`：slánuimhir dheimhneach mar líon na gcroí, ag tacú le réamhfhocail dheichdéagacha, `0x`, `0o`, `0b` agus le híosghrafanna mar scaradán; úsáidtear é amháin le `mode = "each"`; má scríobhtar `N` faoi `master`, tugtar earráid láithreach.
- `core_cnt = "all"`：úsáidtear na croíonna loighciúla uile a cheadaíonn topolaíocht an ardáin. Úsáidtear é amháin le `mode = "each"`; má úsáidtear é faoi `master`, tugtar earráid láithreach.
- `core_cnt = "p_core"`: tugtar na croí feidhme roimhe, agus má níl croí feidhme ann, téanar an fithis ar gach croí ceadaithe. Úsáideann `master` é chun an croí ceangail a sholáthar amháin, agus bíonn an líon croíthe 1 i gcónaí.
- `mode = "master"`: an modh caighdeánach. Tiomáineann croí comhordanóireachta aon future amháin, agus fionnaíonn sé a luach aisbhille mar atá.
- `mode = "each"`: ríonn gach croí cóip de future, agus fionnaíonn sé an luach ó chroí 0. Nuair is é `Result<...>` an t-airt aisbhille, má fionnaíonn croí ar bith `Err`, fionnaítear an earráid sin go forálta; ní bhíonn ailiáis airt i gceist.
- `mock = true` nó `mock` gan luach: le haghaidh `#[hio::test]` amháin, athraíonn sé go dtí `hio_mock::MockDriver`, agus ní mór don gcáiste tástála brath go díreach ar [hio_mock](https://docs.rs/hio_mock). Níl sé le cur i ngleic le `mode = "each"` nó `core_cnt` ag an am céanna.
- `mock = false`: dísheasmhacht an tiománaigh mhock, agus úsáidtear an rith-am ailtí.
- `crate = <aithníoir>`: nuair a thagann an gcáiste mhóin `hio` isteach mar alías, sainíonn sé an aithníoir fíor.

### Ionraon aonchroí

```rust
use std::io;

// Modh master caighdeánach: tiomáineann croí comhordanóireachta aonair future, agus fionnaítear an luach aisbhille mar atá
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Ilchroí siméadrach

```rust
use std::io;

use hio::CoreCtx;

// Ríonn gach ceann de 4 chroí cóip; fionnaíonn sé an luach ó chroí 0, agus má fheidhmíonn croí ar bith earráid, fionnaítear an earráid sin go forálta
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Tástáil tiománaigh mhock

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Ag rith ar thiománóir díobhálach, paráiméad: Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Tástáil gach croí

```rust
use hio::CoreCtx;

// Ríonn gach croí cóip; soláthraíonn CoreCtx core_idx, cpu agus driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
