[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Die reine Vertragsschicht der hio-Laufzeit; sie umfasst Pufferübergabe, Scatter-Gather, Datagramm-Batchverarbeitung, Hardware-Topologie, kernübergreifendes Aufwecken sowie Plattform-, Protokoll- und Dateitreiber-Schnittstellen.

Completion-basierte Systemaufrufe müssen den Puffer weiterhin halten, während sie unterwegs sind; daher zerlegt `IoBuf` den Puffer in ein Eigentümer-Token sowie Adresse und Länge, die der Kernel benötigt, und stellt ihn nach der Rückkehr des Aufrufs über das Token wieder her.

Bei gleichem Layout schreibt das Token den ursprünglichen Heap-Puffer direkt um; Zerlegen und Wiederherstellen erzeugen keine zusätzliche Allokation. Bei abweichendem Token-Layout wird stattdessen eine separate Token-Tabelle verwendet, und beim Entfalten werden bereits zerlegte Elemente wiederhergestellt.

## Kernmerkmale

- Keine externen Abhängigkeiten: nur die Standardbibliothek; Fehler und Diagnosen sind handgeschrieben und werden für obere Schichten transparent weitergegeben.
- Keine zusätzliche Allokation für einen einzelnen Puffer: Das Zerlegen von `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` und benutzerdefinierten Frames fester Länge überträgt lediglich das Eigentum.
- Container werden in-place umgeschrieben: `Vec<B>` und `Box<[B]>` schreiben den ursprünglichen Heap-Puffer direkt um, wenn Token und Element dasselbe Layout haben; nur bei abweichendem Layout wird eine separate Token-Tabelle alloziert. Ein Panic-Unwinding während des Zerlegens stellt die bereits erzeugten Tokens wieder her und führt nicht zum Leck der Elemente.
- Keine Plattform-Verzweigungen: Es gibt keinerlei plattformspezifische bedingte Kompilierung; Erkennung, CPU-Bindung und Aufwecken werden von den jeweiligen System-Backends implementiert.
- Einheitlicher Exportpfad: Alle öffentlichen Typen werden direkt aus der Crate-Wurzel importiert, z. B. `hio_trait::UdpBatch`.
- Layout-Assertions zur Kompilierzeit: `assert_size!` und `assert_align!` fixieren die Byte-Größe und Ausrichtung kritischer Strukturen.

## Verwendung und Schnittstelle

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Eine vollständige Demonstration findet sich in [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Schnittstelle

Die Traits für Puffer, Scatter-Gather und Batchverarbeitung sind alle `unsafe`: Implementierer müssen garantieren, dass die Adresse während der Borrow-Dauer stabil bleibt und das Token das vollständige Allokationseigentum hält.

### Pufferübergabe

`IoBuf`: schreibgeschützter Puffer.

- `as_init`: der bereits initialisierte Präfix.
- `buf_ptr` / `buf_len` / `is_empty`: Adresse, Länge und Leerprüfung des Präfix.
- `into_raw`: zerlegt in Eigentümer-Token, Adresse und Länge.
- `from_raw`: stellt den Puffer aus dem Token wieder her und akzeptiert Tokens aus beiden Zerlegungspfaden (Lesen und Schreiben).

`IoBufMut`: beschreibbarer Puffer, erbt von `IoBuf` und `SetLen`.

- `as_uninit`: uninitialisierte Sicht auf die gesamte Kapazität.
- `buf_mut_ptr` / `buf_cap`: beschreibbare Adresse und Gesamtkapazität.
- `into_raw_mut`: zerlegt in Token, beschreibbare Adresse und gesamte Kapazität.

`SetLen` passt die sichtbare initialisierte Länge an.

- `set_len`: Die neue Länge darf die Kapazität nicht überschreiten; die darunterliegenden Bytes müssen initialisiert sein. Ein Puffer ohne verbleibende Kapazität bleibt vollständig sichtbar.

`IoBuf` ist implementiert für `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` und `&'static str`; `IoBufMut` und `SetLen` nur für die ersten drei.

### Scatter-Gather

`IoSliceRaw` und `IoSliceMutRaw` sind `#[repr(C)]`-Einträge entsprechend `iovec` und bieten jeweils die Konstante `EMPTY` für einen leeren Eintrag; `WSABUF` hat ein abweichendes Layout und muss feldweise konvertiert werden.

`IoVecBuf`: schreibgeschützter Puffer-Vektor.

- `vec_len` / `total_len`: Anzahl der Elemente bzw. Summe der initialisierten Längen.
- `into_raw_vec`: schreibt `min(vec_len, dst_li.len())` Einträge und gibt die Anzahl der geschriebenen Einträge zurück.
- `from_raw`: stellt den Container aus dem Token wieder her.

`IoVecBufMut`: beschreibbarer Puffer-Vektor.

- `vec_len` / `total_cap`: Anzahl der Elemente bzw. Summe der Kapazitäten.
- `into_raw_mut_vec`: schreibt `min(vec_len, dst_li.len())` beschreibbare Einträge.
- `from_raw`: stellt den Container aus dem Token wieder her.
- `set_vec_len`: weist die Gesamtlänge der Reihe nach zu und setzt nachfolgende Elemente auf null.

`[B; N]` legt die Tokens auf dem Stack ab; `Vec<B>` und `Box<[B]>` werden in-place umgeschrieben, wenn Token und Element dasselbe Layout haben; nur bei abweichendem Layout wird eine separate Token-Tabelle angelegt.

### Datagramm-Batchverarbeitung

`UdpBatch`: ein Datagramm-Batch, der mit einem einzelnen Aufruf gesendet wird.

- `batch_len` / `batch_cap`: aktuelle Anzahl der Datagramme und maximale Anzahl der Slots.
- `into_raw_batch`: schreibt gleichzeitig Nutzlast-Einträge und Zieladressen; die Anzahl der geschriebenen Einträge ist das Minimum aus `batch_len`, Nutzlast-Tabelle und Adress-Tabelle.
- `from_raw_batch`: stellt den Batch aus dem Token wieder her.

`UdpBatchMut`: ein Datagramm-Batch, der mit einem einzelnen Aufruf empfangen wird.

- `batch_len` / `batch_cap`: Anzahl der Slots und maximale Anzahl der Slots.
- `into_raw_mut_batch`: schreibt beschreibbare Nutzlast-Einträge.
- `from_raw_mut_batch`: stellt den Batch aus dem Token wieder her.
- `set_batch_len`: wendet Metadaten der Reihe nach an, setzt nicht gemeldete Slots am Ende auf null und ändert `batch_len` nicht.

`UdpPktMeta`: Abschluss-Metadaten eines einzelnen Datagramms.

- `addr`: Quelladresse beim Empfangen bzw. Zieladresse beim Senden.
- `len`: Länge der Nutzlast.
- `gso_seg`: die vom Offload auf der Empfangsseite gemeldete Segmentgröße in Bytes, nicht die Anzahl der Segmente.
- `ecn`: das Explicit-Congestion-Notification-Bit des Datagramms.

### Hardware-Topologie und CPU-Bindung

`Topology` beschreibt die für den Prozess verfügbaren logischen Kerne und wählt gemäß Platzierungsstrategie die Bindungsziele aus.

- `probe`: erkennt die lokale Topologie.
- `allowed_cpu_li`: die Teilmenge der Kerne, auf denen der Prozess laufen darf; Container-`cpuset`- und `taskset`-Beschränkungen sind bereits berücksichtigt.
- `select_core_li`: wählt gemäß `Placement` höchstens `cnt` Kerne aus; bei `cnt` = 0 oder leerer verfügbarer Menge wird eine leere Liste zurückgegeben.
- `pin_current` / `pin_verify`: bindet den aktuellen Thread an den angegebenen Kern und liest zur Verifikation zurück.

`Placement` ist standardmäßig `PerfCoreFirst`: Zuerst werden die Haupt-Threads aller Performance-Kerne belegt, dann die Haupt-Threads der Effizienz-Kerne, und schließlich werden die SMT-Geschwister beider Kernarten ergänzt; `Auto` füllt zuerst die physischen Kerne und verwendet dann Geschwisterkerne, ohne zwischen großen und kleinen Kernen zu unterscheiden; `PinList` behält die Reihenfolge des Aufrufers bei, verwirft Nummern außerhalb der verfügbaren Menge und behält bei doppelten Nummern nur das erste Vorkommen.

`CpuInfo` enthält `id`, `kind` (`Perf` / `Eff`), `numa` und `smt_group`; Threads desselben physischen Kerns teilen sich `smt_group`. `CoreId` und `NumaId` sind die entsprechenden Kennungstypen.

### Kernübergreifendes Aufwecken und Drop-Tickets

Jeder Kern besitzt exklusiv seinen eigenen `!Send`-Task-Zustand; andere Kerne und externe Threads können ihn nicht freigeben. `DropTicket` sendet nur den Zeiger und seine Freigabefunktion an den Erzeugungskern zurück, wo sie vom Thread dieses Kerns ausgeführt wird.

- `RemoteWake`: `wake` unterbricht die Ereignisschleife des Zielkerns; `wake_from_core` leitet standardmäßig an `wake` weiter, Backends können auf einen direkten Pfad spezialisieren.
- `DropReturn::send_ticket`: Der Produzent wirft das Ticket an den Zielkern zurück; bei Fehlschlag wird das Ticket zurückgeholt, sodass es erneut versucht oder zurückgelegt werden kann, bis der Eigentümerkern erreichbar ist, und dann freigegeben wird.
- `WakeSink`: die Ticket-Warteschlange auf der Zielkernseite; `drop_return` ruft das Produzenten-Handle ab, `drain_ticket_li` führt sie einzeln aus und gibt die Anzahl zurück, `has_pending` dient der Hauptschleife zur Entscheidung, ob geleert werden muss; Closures müssen die Tickets ausführen oder halten; wird eines verworfen, leakt die von ihm bewachte Allokation.
- `DropTicket`: `new` ist unsicher und kapselt Zeiger und Freigabefunktion; `exec_on_owner` führt sie auf dem Eigentümerkern aus. Es ist weder `Copy` noch `Drop`; dasselbe Ticket kann nicht zweimal ausgeführt werden, und Verwerfen ist ein explizites Leck statt einer stillen Freigabe im falschen Thread.

### Plattform und gemeinsame Netzwerkschicht

`Platform` wählt das Backend einmalig aus und verknüpft `Topo`, `Wake` und `Driver`.

- `probe_topo`: erkennt die Hardware-Topologie.
- `new_driver`: erstellt gemäß `DriverCfg` einen Ereignisschleifen-Treiber und ein Weck-Handle; der Treiber wird als `Rc` zurückgegeben und bleibt im Thread, in dem er erstellt wurde.

Ein `IoDriver` wird von einem Single-Core-Thread betrieben.

- `flush_submit`: reicht die eingereihten Operationen ein und gibt die Anzahl der an den Kernel übergebenen Operationen zurück; wie viele pro Runde eingereicht werden, bestimmt `submit_all`.
- `submit_wait`: reicht zuerst ein und wartet dann auf Abschluss; `None` wartet auf Abschluss, Aufwecken oder ein Signal, `Some` begrenzt die Wartedauer.
- `reclaim_idle`: Hook zur Leerlaufrückgewinnung, etwa einmal pro Sekunde, standardmäßig eine leere Implementierung.
- `local_wake`: ruft das Weck-Handle dieser Schleife ab.

`DriverCfg` beschreibt die Ringkapazität und ist backendübergreifend gleich.

- Standardmäßig sind `sq_cap` = 256, `cq_mult` = 2, `fixed_fd_cap` = 0 und `submit_all` = `true`.
- `cq_mult` ist das Vielfache der Completion Queue relativ zur Submission Queue; ein Wert größer als 1 kann Abschlüsse aufnehmen, die bei geschäftiger Schleife eintreffen.
- Bei `fixed_fd_cap` = 0 wird die feste Deskriptor-Registrierung deaktiviert; das Backend fällt darauf zurück, den Deskriptor pro Operation einzureichen.
- Wenn `submit_all` wahr ist, werden pro Runde alle eingereihten Operationen eingereicht; andernfalls in Batches.

`NetDriver` definiert aufbauend auf `IoDriver` ausschließlich Handles und Pufferpools.

- Verknüpfte Typen: das threadübergreifend verschiebbare `UnboundSock`, das vom Treiber gehaltene `Sock` und `BufPool` sowie das aus dem Pool entnommene `ManagedBuf`.
- `sock_open` / `sock_adopt`: Ersteres öffnet und konfiguriert ein nicht registriertes Handle im Thread des Treibers; das zurückgegebene `UnboundSock` ist threadübergreifend verschiebbar. Letzteres übernimmt es im Zielkern-Thread, wobei jedes Handle nur einmal übernommen wird.
- `sock_from_std_tcp` / `sock_from_std_udp`: übernehmen bereits verbundene oder gebundene Standardbibliotheks-Handles, ohne den Deskriptor erneut zu öffnen.
- `buf_pool_new`: erstellt einen Pufferpool mit `buf_cap` Puffern der Größe `buf_len` Bytes.
- `sock_close`: schließt das Handle und schließt erst ab, nachdem der Kernel den Deskriptor freigegeben hat.
- `sock_drop`: Synchroner Destruktionsvertrag, verwirft standardmäßig den Handle direkt. Die obere Schicht nutzt ihn, um im aufrufenden Thread ohne Allokation freizugeben – ohne Tasks in die Warteschlange zu stellen und ohne eine laufende Event-Loop vorauszusetzen. Das Backend kann dies überschreiben, um den Registry-Slot oder den Ready-Slot sofort freizugeben.

`Domain` ist `V4` / `V6`; `from_addr` ermittelt die Familie aus der Adresse. `SockType` ist `Stream` / `Dgram`. `SockCfg` beschreibt die Optionen beim Öffnen: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` und `v6_only`; standardmäßig sind alle deaktiviert bzw. `None`, und das System entscheidet.

### Orthogonale Protokoll- und Dateitreiber

`TcpDriver` bietet aufbauend auf `NetDriver` Byte-Stream-Operationen.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: gibt ein nicht registriertes Handle und die Peer-Adresse zurück; das Handle wird später von `sock_adopt` übernommen.
- `tcp_connect` / `tcp_connect_with`: Letzteres kann die erste Nutzlast im Handshake mitführen; Backends, die das nicht können, senden sie nach Abschluss des Verbindungsaufbaus.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: Letzteres holt direkt einen `ManagedBuf` aus dem Pool und gibt keine Byteanzahl mehr zurück.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: Wenn Zero-Copy nicht verfügbar ist, wird auf normales Senden zurückgefallen; zurückgegeben wird die an den Kernel übergebene Byteanzahl, ohne Zusicherung, dass keine Kopie erfolgt ist.
- `tcp_shutdown`: halb- oder vollständiges Schließen gemäß `Shutdown`.

`AsDriverSock<D>` legt Treiber und Handle aus einem Socket-Wrapper offen: `driver` gibt `&Rc<D>` zurück, `driver_sock` gibt `&D::Sock` zurück.

`KtlsKey` speichert das Schlüsselmaterial für Kernel-TLS-Offload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` und `seq`; `key_slice` / `iv_slice` geben nur die gültigen Bytes zurück; `Debug` verbirgt die Schlüssel; der Destruktor setzt sie mit volatile-Schreibvorgängen auf null. `KtlsVersion` ist `Tls12` / `Tls13`, `KtlsCipher` ist `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` bietet optionales Offload: Standardmäßig gibt `ktls_raw_fd` `None` zurück und `install_ktls` meldet „nicht unterstützt“; `&T` und `&mut T` leiten automatisch weiter.

`UdpDriver` bietet sowohl asynchrone als auch nicht-blockierende Pfade.

- `udp_bind` / `udp_connect` / `udp_local_addr`; nach dem Verbinden stehen günstigere Aufrufe für verbundene Datagramme zur Verfügung.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: Das Backend kann sie akzeptieren und dann ignorieren; `gso_max_seg` ist die Nutzlast in Bytes pro Segment, 1 bedeutet nicht verfügbar.
- `udp_recv_from` / `udp_send_to`: einzelnes Datagramm.
- `udp_recv_batch` / `udp_send_batch`: geben die Anzahl der Datagramme zurück, nicht die Byteanzahl.
- `udp_send_gso`: teilt gemäß `seg_size` in aufeinanderfolgende Segmente und gibt die gesamte Nutzlast in Bytes zurück, nicht die Anzahl der Segmente.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: versuchen nur einmal; nur bei `WouldBlock` oder `EAGAIN` wird `None` zurückgegeben.

`UdsDriver` vereinheitlicht lokale Streams über Pfade.

- `uds_bind`: erstellt und bindet ein Listening-Handle, das direkt vom Treiber gehalten wird.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Sendet und empfängt native Handle-Listen atomar zusammen mit einer Meldung.

`WatchDriver` und `MountWatchDriver` integrieren Systemüberwachung und Volume-Mount-Änderungen in dieselbe Ereignisschleife.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` und `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` und `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` und `TtyDriver` stellen plattformübergreifende Verträge für Prozessableitung und Terminalmodus bereit; `ProcSignal` umfasst dabei `Interrupt`, `Terminate`, `Kill`, `Suspend` und `Resume`.

`FsDriver` bietet aufbauend auf `IoDriver` Datei- und Verzeichnisoperationen.

- `direct_supported`: standardmäßig `false`; nur wenn wahr, versucht der Aufrufer `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: konsumiert das Handle; eine Verwendung nach dem Schließen ist ein Compilerfehler.
- `file_drop`: Synchroner Destruktionsvertrag, verwirft standardmäßig den Handle direkt. Bei der Destruktion von `File` wird über ihn im aufrufenden Thread ohne Allokation freigegeben, was zusammen mit `file_close` einen Doppelkanal bildet. Das Backend kann dies überschreiben, um Deskriptor und Lock-Status synchron freizugeben.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` beschreibt die Öffnungsoptionen: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` und `mode`; standardmäßig wird kein Zugriffsrecht angefordert, `mode` ist standardmäßig `0o666`. Kann das Backend `direct` nicht erfüllen, schlägt das Öffnen fehl, statt still zu puffern; `no_cache` kann ignoriert werden.

`SyncMode` ist `Data`, `Barrier` oder `Full`; Letzteres ist am stärksten. Ist das Gerät schwächer, wird die stärkstmögliche Synchronisierung ausgeführt und Erfolg gemeldet. `Advise` ist `DontNeed`, `Sequential` oder `Random`.

`FileStat` enthält `size`, `is_file`, `is_dir` und `mtime_ns`; die Änderungszeit ist in vorzeichenbehafteten Nanosekunden angegeben und kann vor der Epoche liegen. `DirEntry` enthält `name`, `is_file` und `is_dir`; `name_str` gibt `None` zurück, wenn der Name nicht UTF-8 ist.

`AsDriverFile<D>` legt `driver` und `driver_file` offen. `SendFileDriver` erfordert sowohl `TcpDriver` als auch `FsDriver`; `send_file_raw` sendet einen Dateibereich an ein Stream-Handle und gibt die Anzahl der übertragenen Bytes zurück.

### Stream-Traits und Scheduler-Hooks

Stream-Traits leihen lediglich Eigentum aus; die zurückgegebenen Futures haben keine `Send`-Beschränkung. `use<..>` erfasst die Ausleihen präzise, sodass Wrapper-Typen eine `&mut`-Referenz über `.await` hinweg halten können.

`AsyncReadRent`: sequenzielles Lesen in einen eigenen Puffer.

- `read`: Bei Erfolg liegt `Ok(n)` in `0..=buf_cap()`; der Puffer hat diese `n` Bytes als initialisierten Präfix. `Ok(0)` bedeutet Ende der Eingabe oder keine bereitgestellte Kapazität.
- `read_vec`: schreibt sequenziell über die Elemente hinweg und entspricht einem einmaligen `read` auf den verketteten Puffer.
- `&mut T` leitet automatisch weiter.

`AsyncWriteRent`: sequenzielles Schreiben aus einem eigenen Puffer.

- `write`: höchstens eine Übermittlung pro Aufruf; kurze Zählwerte sind normal. `Ok(0)` bedeutet leerer Puffer oder die Empfangsseite nimmt nichts mehr an.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` leitet automatisch weiter.

`AsyncReadAtRent` liest mit `&self` an einem Offset und rückt den Dateizeiger nicht vor; `&T` und `&mut T` leiten beide weiter.

`AsyncWriteAtRent` schreibt mit `&mut self` an einem Offset; der exklusive Zugriff vermeidet Verflechtung; `&mut T` leitet weiter.

`AsyncReadManaged` verleiht ein schreibgeschütztes Fenster und vermeidet byteweises Kopieren.

- `fill_buf`: gibt ein sofort lesbares Fenster zurück; ein leeres Fenster bedeutet Ende der Eingabe. Während der Ausleihe darf der Stream nicht weiter fortbewegt werden.
- `consume`: meldet `amt` Bytes vom Kopf des vorherigen Fensters als verbraucht; darf die Länge dieses Fensters nicht überschreiten. Implementierungen dürfen kürzen oder panicen.
- `&mut T` leitet automatisch weiter.

`LocalSpawn` reiht eine geboxte Aufgabe auf dem zugehörigen Kern ein; die Aufgabe ist nicht `Send` und kann Single-Thread-Zustände wie `Rc` und `RefCell` einfangen; `&T` und `Rc<T>` leiten weiter.

`Clock` liest monotone Nanosekunden vom zugehörigen Kern; der Ursprung ist beliebig, und Werte dürfen nur mit Messwerten derselben Uhr verglichen werden; `&T` und `Rc<T>` leiten weiter.

`ReclaimHook` abonniert die niederfrequente Leerlaufzurückgewinnung der Schleife; `on_reclaim` erhält `now_ns`, und der Hook entscheidet, wie viel Zustand freigegeben wird. Die Methode nimmt `&self`, sodass der Hook direkt als `Rc<dyn ReclaimHook>` registriert werden kann; `&T` und `Rc<T>` leiten weiter.

### Fehler und Ergebnisse

`BufResult<T, B>` ist `(io::Result<T>, B)`; der Puffer wird auch bei einem Fehler zurückgegeben und kann direkt mit `let (res, buf)` destrukturiert werden.

`TraitError` umfasst `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` und `InvalidArg` und kann in `io::Error` umgewandelt werden: `Io` wird unverändert durchgereicht; die übrigen Varianten werden auf `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` bzw. `InvalidInput` abgebildet.

`assert_size!` fixiert die Byte-Größe zur Kompilierzeit: `assert_size!(T, 64)` fordert exakt 64, `assert_size!(T <= 24)` verbietet nur mehr als 24.

`assert_align!` fixiert die Ausrichtung zur Kompilierzeit: `assert_align!(T, 64)` verlangt eine Ausrichtung von genau 64 Bytes.
