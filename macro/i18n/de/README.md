# hio_macro

Prozedurmakro-Crate für hio, die `async fn` zu direkt ausführbaren Einstiegspunkten oder Tests aufbaut.

Das Makro parst Attribute und Funktionssignaturen zur Kompilierzeit und expandiert sie zu synchronen Wrapper-Funktionen: Intern bleibt der ursprüngliche asynchrone Funktionskörper erhalten, extern wird die Laufzeitumgebung basierend auf der Kernzahl und dem Ausführungsmodus aufgebaut und angestoßen. Sind Attribute oder Signatur ungültig, erzeugt das Makro an der Position des fehlerhaften Tokens ein `compile_error!`.

## Kernmerkmale

- Keine externen Makro-Bibliotheken: Lexikalische Analyse und rekursiver Abwärts-Parser verwenden ausschließlich die Standardbibliothek `proc_macro`, ohne Abhängigkeit von Bibliotheken wie `syn`, `quote` usw.
- Der Parser ist unabhängig testbar: `src/parse/` abstrahiert Span und rohe Tokens generisch; die Tests befinden sich in `tests/parse.rs` und werden außerhalb des `proc_macro`-Servers ausgeführt.
- Attribut-Parsee zur Kompilierzeit: `core_cnt`, `mode`, `mock`, `crate` werden einzeln validiert; doppelte, unbekannte oder ungültige Werte führen zu einem Fehler am jeweiligen Token.
- Einkern und symmetrisches Multicore: `master` treibt das Future auf einem koordinierenden Kern an und gibt das Ergebnis unverändert zurück; `each` führt auf jedem Kern ein eigenes Future aus und aggregiert die Ergebnisse aller Kerne.
- Simulierter Treiber-Test: `mock = true` wechselt zu einem deterministischen `hio_mock::MockDriver`, sodass Tests ohne Kontakt zum OS-Scheduler ausgeführt werden können.

## Dateistruktur

- `src/lib.rs`: Zwei Attribut-Makro-Einstiegspunkte `main` und `test` sowie die Logik für Token-Erhaltung, Codefragment-Erzeugung und Expansion.
- `src/parse/`: Reiner Rust rekursiver Abwärts-Parser. `mod.rs` definiert das Token-Modell und gemeinsame Hilfsfunktionen, `attr.rs` parst Attribut-Argumente, `item.rs` parst `async fn`; nach außen werden die Attribut-Konfiguration `AttrCfg`, die Funktionsbeschreibung `FnSpec` und der spanbasierte Fehler `ParseErr` bereitgestellt.

## Verwendung und Schnittstelle

`#[hio::main]` und `#[hio::test]` werden von der Fassaden-Crate [hio](https://docs.rs/hio) unter dem standardmäßig aktivierten Feature `macro` weiterexportiert; alternativ können `hio_macro::main` und `hio_macro::test` direkt verwendet werden.

Beide dürfen ausschließlich `async fn` qualifizieren, akzeptieren höchstens einen Kontext-Parameter und erlauben keine generischen Parameter, `where`-Klauseln, `self`-Empfänger sowie `const`-, `unsafe`- oder `extern`-Modifikatoren.

`#[hio::test]` ergänzt `#[test]` automatisch, wenn es fehlt, und erhält dabei bereits vorhandene Attribute und Sichtbarkeit des Aufrufers, sodass `#[should_panic]` weiterhin wirksam bleibt.

### Attribut-Argumente

- `core_cnt = N`: Positive Ganzzahl als Kernanzahl, unterstützt Dezimalzahlen sowie die Präfixe `0x`, `0o`, `0b` und Unterstriche als Trennzeichen; nur verwendbar mit `mode = "each"`, die Angabe von `N` unter `master` löst unmittelbar einen Fehler aus.
- `core_cnt = "all"`: Verwendet alle logischen Kerne, die die Plattformtopologie zulässt. Nur verwendbar mit `mode = "each"`, unter `master` löst dies unmittelbar einen Fehler aus.
- `core_cnt = "p_core"`: Bevorzugt Performance-Kerne; falls keine vorhanden sind, wird auf alle erlaubten Kerne zurückgefallen. `master` nutzt diesen Wert nur zur Bestimmung des Bindungskerns, die Kernzahl bleibt stets 1.
- `mode = "master"`: Standardmodus. Ein koordinierender Kern treibt ein Future an und gibt dessen Rückgabewert unverändert zurück.
- `mode = "each"`: Jeder Kern führt ein eigenes Future aus; der Wert des Kerns 0 wird zurückgegeben. Ist der Rückgabetyp buchstäblich `Result<...>`, so führt ein `Err` auf einem beliebigen Kern zur Rückgabe dieses Fehlers für das gesamte Resultat; Typaliasnamen werden dabei nicht berücksichtigt.
- `mock = true` oder bloß `mock`: Nur für `#[hio::test]`, wechselt zu `hio_mock::MockDriver`; die Test-Crate muss [hio_mock](https://docs.rs/hio_mock) direkt als Abhängigkeit führen. Nicht gleichzeitig mit `mode = "each"` oder `core_cnt` verwendbar.
- `mock = false`: Schaltet den simulierten Treiber explizit ab und verwendet die Plattformlaufzeit.
- `crate = <Identifizierer>`: Gibt den tatsächlichen Namen an, wenn die Fassaden-Crate `hio` unter einem Alias importiert wird.

### Einkern-Einstiegspunkt

```rust
use std::io;

// Standardmäßig Master-Modus: Ein koordinierender Kern treibt das Future an, der Rückgabewert wird unverändert ausgegeben
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symmetrisches Multicore

```rust
use std::io;

use hio::CoreCtx;

// 4 Kerne führen jeweils ein Future aus; der Wert des Kerns 0 wird zurückgegeben, ein Fehler auf einem beliebigen Kern führt zum Gesamtfehler
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulierter Treiber-Test

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Wird auf einem deterministischen Treiber ausgeführt, der Parameter ist Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Pro-Kern-Test

```rust
use hio::CoreCtx;

// Jeder Kern führt ein eigenes Future aus; CoreCtx stellt core_idx, cpu und driver() bereit
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
