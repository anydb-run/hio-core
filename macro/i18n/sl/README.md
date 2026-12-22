# hio_macro

Procesni makro crate za hio, ki sestavi `async fn` v neposredno izvedljivo vstopno točko ali test.

Makro ob času prevodenja razčlene lastnosti in podpis funkcije ter se razvije v sinhrono ovojno funkcijo: notranje ohrani izvirno asinhrono telo funkcije, zunanje pa po številu jedrov in načinu izvajanja zgradi runtime in ga poganja. Če lastnosti ali podpis nista veljavna, makro na lokaciji napačnega lexema generira `compile_error!`.

## Ključne lastnosti

- Ne uvaja zunanjih makro knjižnic: leksikalna analiza in rekurzivno spustna razčlenitev uporabljata samo standardno knjižnico `proc_macro`, brez odvisnosti od knjižnic kot `syn`, `quote`.
- Razčlenjevalnik je mogoče testirati neodvisno: `src/parse/` z generičnimi abstrakcijama razponov in surovih lexemov, testi so v `tests/parse.rs` in delujejo brez `proc_macro` strežnika.
- Razčlenitev lastnosti ob času prevodenja: `core_cnt`, `mode`, `mock`, `crate` se preverjajo eno za drugim; podvojeni, neznan ali z neveljavno vrednostjo lastnosti izzovejo napako na ustreznem lexemu.
- Eno jedro in simetrično večjedro: `master` poganja future na enem usklajevalnem jedru in vrne rezultat nespremenjen; `each` za vsako jedro izvede po en future in konsolidira rezultate vseh jedrov.
- Testiranje s simuliranim poganjalnikom: `mock = true` uporabi deterministični `hio_mock::MockDriver`, testi se lahko izvajajo brez vpliva na razporejevalnik operacijskega sistema.

## Razporeditev datotek

- `src/lib.rs`: vstopni točki za dva atributna makro `main` in `test`, ter ohranjanje lexemov, izdajanje odločkov koda in logika razvoja.
- `src/parse/`: čist Rust rekurzivno spustni razčlenjevalnik. `mod.rs` določi model lexemov in skupne pomožne funkcije, `attr.rs` razčlene argumente lastnosti, `item.rs` razčlene `async fn`; navzven izpostavi nastavitev lastnosti `AttrCfg`, opis funkcije `FnSpec` in napako z razponom `ParseErr`.

## Uporaba in vmesnik

`#[hio::main]` in `#[hio::test]` znova izdaja фасадni crate [hio](https://docs.rs/hio) pod privzeto omogočeno lastnostjo `macro`; mogoče je neposredno napisati `hio_macro::main`, `hio_macro::test`.

Oba sta lahko samo modificirata `async fn`, sprejeta lahko največ en kontekstni parameter, ne sprejemata generičnih parametrov, `where` stavka, sprejemnika `self` ter modificatorjev `const`, `unsafe`, `extern`.

`#[hio::test]` samodejno doda `#[test]`, če manjka, in ohrani lastnosti ter vidnost, ki jih ima kličujoča stranka, zato `#[should_panic]` še vedno deluje.

### Parameterji lastnosti

- `core_cnt = N`: pozitivno celo število jedra; podprte so desetiška zapisava, predponi `0x`, `0o` in `0b` ter ločila z nizko črto. Uporablja se izključno pri `mode = "each"`; v načinu `master` vnos `N` neposredno povzroči napako.
- `core_cnt = "all"`: uporabi vsa logična jedra, ki jih omogoča topologija platforme. Uporablja se izključno pri `mode = "each"`; v načinu `master` neposredno povzroči napako.
- `core_cnt = "p_core"`: prednostno uporabi jedra za zmogljivost; če jedra za zmogljivost niso na voljo, se vrne na vsa dovoljena jedra. `master` to uporabi samo za določitev vezanega jedra, število jedrov je vedno 1.
- `mode = "master"`: privzeti način. En usklajevalni jedro poganja en future in vrne njegovo povratno vrednost nespremenjeno.
- `mode = "each"`: vsako jedro izvede po en future, vrne vrednost jedra št. 0. Če je povratna vrsta doslovno `Result<...>`, če katerikolo jedro vrne `Err`, celoten rezultat vrne to napako; aliasi vrst ne sodelujejo pri prepoznavanju.
- `mock = true` ali golo `mock`: samo za `#[hio::test]`, uporabi `hio_mock::MockDriver`, testni crate mora neposredno odvisovati od [hio_mock](https://docs.rs/hio_mock). Ne sme se uporabljati hkrati z `mode = "each"` ali `core_cnt`.
- `mock = false`: izričajno onemogoči simulirani poganjalnik, uporabi runtime platforme.
- `crate = <identifikator>`: ko se фасадni crate `hio` uvozi pod alias, določa dejanski identifikator.

### Vstopna točka z enim jedrom

```rust
use std::io;

// Privzeti način master: en usklajevalni jedro poganja future, povratna vrednost se prenese nespremenjena
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetrično večjedro

```rust
use std::io;

use hio::CoreCtx;

// Vsako od 4 jedrov izvede po eno; vrne vrednost jedra št. 0, če katerikolo jedro napake, celoten rezultat napake
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Testiranje s simuliranim poganjalnikom

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Izvede na determinističnem poganjalniku, parameter je Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test po jedru

```rust
use hio::CoreCtx;

// Vsako jedro izvede po eno; CoreCtx zagotavlja core_idx, cpu in driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
