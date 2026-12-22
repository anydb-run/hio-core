# hio_macro

Proc-macro krefi hio, sem setur saman `async fn` í beint keyrnanlegan inngangspunkt eða próf.

Márkófan greinir eiginleika og fallskýringu á samsetningartíma og þekkur hana í samstíla þversköpunarfall: innan er fallslið upprunalega ósamstíla-fallsins varðveitt, en utan er keyrslutími smíðaður og drifinn eftir fjölda kjarna og framkvæmdarhami. Þegar eiginleiki eða fallskýring er ólögleg, býr mákrófan `compile_error!` til á stað orðtökarins þar sem villan kom upp.

## Kjarnaeiginleikar

- Engar ytri mákröfu-bókasafn: orðtöfugreining og rekurensk niðurfarargreining notar aðeins staðlaða `proc_macro`, án þess að vera háð `syn`, `quote` eða öðrum slíkum bókasafnum.
- Greinirinn er óháð prófanlegur: `src/parse/` notar geníkur til að afstæla span og hráa orðtökur, próf eru í `tests/parse.rs` og keyra án `proc_macro`-þjónustuaðila.
- Eiginleikagreining á samsetningartíma: `core_cnt`, `mode`, `mock`, `crate` eru sannreiktar eitt og eitt; endurtekiðir, óþekktir eða með ólöglegum gildi eiginleikar skila villu á samsvarandi orðtökur.
- Einn kjarni og samhverfur margkjarni: `master` drífur framtíðina á einum samræmingarkjarna og skilar niðurstöðu óbreytta; `each` keyrir eina framtíð fyrir hvern kjarna og sameinar niðurstöður allra kjarna.
- Mock-drifa-próf: `mock = true` skiptir um í áreiðanlegan `hio_mock::MockDriver`, próf geta keyrt án þess að snerta stýrikerfisstjórnara.

## Skráasamsetning

- `src/lib.rs`: tveir eiginleikamákrófu-inngangar, `main` og `test`, ásamt orðtöfavarðveislni, kóðasnið-útsendingu og þekkingaratriðum.
- `src/parse/`: hreint Rúst rekurensk niðurfarargreinir. `mod.rs` skilgreinir orðtöframódel og sameiginleg hjálparfall, `attr.rs` greinir eiginleikaatriði, `item.rs` greinir `async fn`; útgarður gefur eiginleikastillingu `AttrCfg`, falllýsingu `FnSpec` og villu með spani `ParseErr`.

## Notkun og gagnflutting

`#[hio::main]` og `#[hio::test]` eru endurgagnflutt af [hio](https://docs.rs/hio) skilmyndakrefi undir `macro` eiginleika sem er virkað sjálfvirkt; má einnig skrifa `hio_macro::main`, `hio_macro::test` beint.

Báðir geta einungis gæslast `async fn`, taka við mest einu samhengisatriði, og greinir ekki genísk atriði, `where` skilyrði, `self` móttakanda, né `const`, `unsafe`, `extern` gæslur.

`#[hio::test]` bætur `#[test]` við sjálfvirkt þegar það vantar, og varðveitir eiginleika og sýnileika sem kallandi hefur þegar, svo `#[should_panic]` virkar ennþá.

### Eiginleikaatriði

- `core_cnt = N`: Jákvæð heiltala sem táknar fjölda kjarna; styður tugakerfið, forskeytin `0x`, `0o`, `0b` og undirstrik sem aðskilnarmerki; gildir aðeins þegar `mode = "each"`; ef `N` er skrifað í `master` veldur beinni villu.
- `core_cnt = "all"`: Notar alla rökréttu kjarna sem topplag pallarins leyfir. Gildir aðeins þegar `mode = "each"`; ef notað er í `master` veldur beinni villu.
- `core_cnt = "p_core"`: notar aflkjarna í forsíðu; ef engir aflkjarnar eru tiltækir, er afturfallað á alla leyfða kjarna. `master` notar aðeins þetta til að ákvarða festan kjarna, fjöldi kjarna er alltaf 1.
- `mode = "master"`: sjálfvinnur hamur. Einn samræmingarkjarni drífur eina framtíð, skilar skilagildi sínu óbreyttu.
- `mode = "each"`: hver kjarni keyrir eina framtíð, skilar gildi kjarna 0. Þegar skilagagni er beint `Result<...>`, ef einn kjarni skilar `Err`, skilar heildin sömu villu; gagnaheiti taka ekki þátt í viðurkenningu.
- `mock = true` eða ber `mock`: aðeins fyrir `#[hio::test]`, skiptir um í `hio_mock::MockDriver`, prófkrefið þarf beina háð við [hio_mock](https://docs.rs/hio_mock). Má ekki nota samstundis og `mode = "each"` eða `core_cnt`.
- `mock = false`: slökkt mock-drifa til frumvars, notar kerfis keyrslutíma.
- `crate = <tögn>`: þegar `hio` skilmyndakrefi er innflutt með önnur nafni, tilgreinir raunverulegt tögn.

### Einn-kjarna inngangur

```rust
use std::io;

// Sjálfvinnur master hamur: einn samræmingarkjarni drífur framtíðina, skilagildi fer út óbreytt
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Samhverfur margkjarni

```rust
use std::io;

use hio::CoreCtx;

// 4 kjarnar keyra hvert sína framtíð; skilar gildi kjarna 0, ef einn kjarni villist, villist heildin
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Mock-drifa-próf

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Keyrir á áreiðanlegum drifara, atriðið er Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Próf fyrir hvern kjarna

```rust
use hio::CoreCtx;

// Hver kjarni keyrir eina framtíð; CoreCtx veitir core_idx, cpu og driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
