# hio_macro

Craite proc-macro do hio – a chur `async fn` ri chèile mar thòisiche no deuchadh a ghabhas ruith sa bhad.

Aig ùine còd-atharrachaidh, nì am macro pàrsadh nan buidhneachd is fo-sainn na foinsine, agus leudaichidh e gu foinsach-wrappair shincronach: a-staigh, cumaidh e corp na foinsine asinkronach tùr; a-muigh, togaidh e an runtime a rèir àireamh nan cèirn is modh gnìomhachaidh, agus stiùiridh e. Ma tha an buidhneachd no an fo-sainn mì-dhligheach, cruthaichidh am macro `compile_error!` aig suim a' token mearachd.

## Prìomh fheartan

- Gun leabharlann macro-extern: tha an sgrùdadh tuillteach is pàrsadh tuillteach tursanach a' cleachdadh `proc_macro` àm feallsanachd a-mhàin, gun bhuileachd air `syn`, `quote` no leabharlannan eile.
- Faodar a' pàrsair a dheuchainn gu neo-eisimeileach: tha `src/parse/` a' cruthachadh span is token tùr le generic, tha na deuchainnean ann an `tests/parse.rs`, a' ruith a-mach à seirbheis `proc_macro`.
- Pàrsadh buidhneachd aig ùine còd-atharrachaidh: `core_cnt`, `mode`, `mock`, `crate` – air an dearbhadh pìos pìos; bidh buidhneachd dualach, ana-aithnichte, no luach mì-dhligheach a' togail mearachd aig a' token iomchaidh.
- Cèirn singilte is ioma-chèirn siméireach: bidh `master` a' stiùradh future air cèirn aon-chòrdanach agus a' tilleadh an toraidh mar atà; bidh `each` a' ruith fear dhen future air gach cèirn, a' cruinneachadh toraidhean nan cèirn.
- Deuchainnean le stiùiriche simidh: bidh `mock = true` a' gabhail `hio_mock::MockDriver` dearbhte, faodar deuchainnean a ruith gun bhualadh scheduler an t-siostaim obrach.

## Leabhag nan faidealan

- `src/lib.rs`: dà thòisiche macro-buidhneachd – `main` is `test` – agus logic cumail token, sgaoileadh còd-sgòthan is leudachadh.
- `src/parse/`: pàrsair tuillteach tursanach pur Rùist. `mod.rs` a' mìneachadh modail token is cuideachaidhean co-roinnte, `attr.rs` a' pàrsadh airmearan buidhneachd, `item.rs` a' pàrsadh `async fn`; air an toirt a-mach mar stèidh-bhidhneachd `AttrCfg`, tuairisgeul foinsineach `FnSpec` is mearachd le span `ParseErr`.

## Cleachdadh is eadar-aghaidh

Tha `#[hio::main]` is `#[hio::test]` air an cur a-mach a-rithist le craite facal-fuadain [hio](https://docs.rs/hio) fo ghnè `macro` air a chur an comas gu bunaiteach; faodar `hio_macro::main`, `hio_macro::test` a sgrìobhadh gu dìreach cuideachd.

Faodar dhaibh `async fn` a mhaoineachadh a-mhàin, a ghabhail paramaidair còntèist aon a-mhàin; chan gabh iad paramaidair generic, còras `where`, neach-gabhail `self`, no maoineachadh `const`, `unsafe`, `extern`.

Bidh `#[hio::test]` a' cur `#[test]` ris gu fèin-ghnàth ma tha e a dhìth, a' cumail na buidhneachd is ri-ghinleachas a bha aig an neach-gairm mu thràth, mar sin tha `#[should_panic]` fhathast a' gnìomhachadh.

### Airmearan buidhneachd

- `core_cnt = N`：àireamh slàn dheimhinnichte de chridhean; tha ro-làimhseachaidhean deich-deic, `0x`, `0o`, `0b` ri taic còmhla ri fo-sgaradh; airson `mode = "each"` a-mhàin, agus ma chuirear `N` an sàs ann am `master` thèid mearachd a thoirt seachad sa bhad.
- `core_cnt = "all"`：cleachd na cridhean loidsigeach uile a bheir topòlas an t-àrd-ùrlair leotha. Airson `mode = "each"` a-mhàin, agus ma chleachdar ann am `master` thèid mearachd a thoirt seachad sa bhad.
- `core_cnt = "p_core"`: a' toirt fèin-ghnàth do chèirn coileanta; ma nì e nach eil cèirn coileanta ann, faighidh e air na cèirn ceadail uile. Bidh `master` a' cleachdadh a-mhàin airson a dhearbhadh dè an cèirn a tha ceangailte, tha àireamh nan cèirn 1 an-còmhnaidh.
- `mode = "master"`: modh bunaiteach. Bidh cèirn còrdanach aon a' stiùradh future aon, a' tilleadh a thill mar atà.
- `mode = "each"`: bidh future aon air gach cèirn, a' tilleadh luach cèirn 0. Ma tha an seòrsa tilleadh `Result<...>` facal-athar, ma thilleas `Err` bho chèirn sam bith, tilleadh e an mearachd sin gu h-iomlan; chan eil alias seòrsa a' gabhail pàirt san aithne.
- `mock = true` no `mock` a-mhàin: airson `#[hio::test]` a-mhàin, bidh e a' gabhail `hio_mock::MockDriver`, feumaidh craite deuchainn [hio_mock](https://docs.rs/hio_mock) a ghabhail gu dìreach. Chan urrainn a bhith còmhla ri `mode = "each"` no `core_cnt`.
- `mock = false`: a' cur às do stiùiriche simidh gu soilleir, a' cleachdadh runtime an t-siostaim.
- `crate = <àbhar>`: nuair a tha craite facal-fuadain `hio` air a thionndadh le alias, a' comharrachadh an àbhair fìor.

### Tòisiche cèirn aon

```rust
use std::io;

// Modh master bunaiteach: bidh cèirn còrdanach aon a' stiùradh future, a' tilleadh an toraidh mar atà
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Ioma-chèirn siméireach

```rust
use std::io;

use hio::CoreCtx;

// Bidh 4 cèirn, gach fear a' ruith fear dhen future; a' tilleadh luach cèirn 0, ma tha mearachd air cèrn sam bith, mearachd gu h-iomlan
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Deuchainnean le stiùiriche simidh

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Air stiùiriche dearbhte a ruigh, airmear Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Deuchainn gach cèirn

```rust
use hio::CoreCtx;

// Gach cèirn a' ruith fear dhen future; bidh CoreCtx a' toirt core_idx, cpu is driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
