# hio_mock

Le backend de chaos déterministe de hio offre à la boucle d'événements monocœur une injection de pannes reproductible, un système de fichiers et un réseau en mémoire pure, ainsi qu'une horloge à avancement manuel. Il regroupe la soumission, l'achèvement, l'annulation et la récupération des opérations de type « completion » dans une même boucle de test, permettant de vérifier de manière itérative les chemins de zéro copie, de prêt de tampon et de récupération de page, sans noyau réel.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Injection de pannes mono-cœur : toutes les opérations sont mis en file d'attente sur le driver d'un seul et même thread ; le chaos injecte, en fonction de la graine, des complétions désordonnées, des transferts tronqués, des épuisements de tampons gérés et des complétions en retard.
- Table de slots paginée : `PagedSlab` accueille 64 slots en cours sur des pages de 4 Ko ; les pages entièrement vides sont libérées lors de la récupération périodique ou manuelle, selon un seuil de niveau à moyenne mobile exponentielle ; la récupération élève `gen_floor`, de sorte qu'une complétion tardive ne tombe pas sur un slot réutilisé.
- Zéro copie en deux phases : `tcp_send_zc` reçoit d'abord une complétion portant `MORE`, le tampon restant détenu par le noyau ; ce n'est qu'ensuite que `NOTIF` réveille la tâche et restitue le même bloc. Lorsque la tâche est abandonnée, le jeton `hio_slab::RawGuard` laisse la propriété dans le slot ; la libération n'intervient qu'à l'arrivée de la notification.
- Alignement des capacités : `cap()` ne déclare que les capacités réellement implémentées ; le réseau en mémoire ne disposant pas de descripteurs TLS de noyau, `ktls` est donc faux.
- Backend purement en mémoire : `MockFs` stocke l'arborescence des répertoires et le contenu des fichiers, `MockNet` relie les points terminaux de flux par une boucle d'octets ; les datagrammes prennent en charge l'envoi et la réception par lots, le déchargement segmenté, l'envoi et la réception sur connexion (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), ainsi que le TTL et les bits de notification de congestion explicite.
- Injection de signaux en mémoire : `SignalState` maintient l'écoute de `MockSignal` via une liste de disponibilité des emplacements ; `inject_signal` et `inject_signal_err` mémorisent la distribution des signaux et des pannes selon le masque de bits. Aucun événement n'est perdu entre des `await` consécutifs, sans appel système ni instruction atomique.
- Horloge manuelle : `MockClock` ne lit pas l'heure du système d'exploitation ; la boucle de test l'avance pas à pas, le driver faisant progresser exactement 1 ms par pas.
- Reproductibilité par graine : une même graine dans `ChaosCfg` produit la même séquence de pannes ; les compteurs et les variations de slots et de pages sont comparables pas à pas.

## Organisation des fichiers

| Fichier                  | Contenu                                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportation des modules ; toutes les interfaces publiques sont importées depuis la racine du paquet.                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` et flux aléatoire.                              |
| `src/clock.rs`           | `MockClock` et la constante du nombre de nanosecondes par milliseconde.                                                |
| `src/wake.rs`            | `MockWake`, l'enregistrement local de thread pour les réveils et l'identifiant du driver.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` et liste de disponibilité des emplacements de signaux.                                |
| `src/topo.rs`            | `MockTopo` et la disposition fixe de 12 processeurs.                                                                   |
| `src/fs/`                | Arborescence de répertoires purement en mémoire de `MockFs` et descripteurs `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implémentations en mémoire de `FsExtDriver` et `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` et `MockUnboundSock`.                                           |
| `src/net_ext.rs`         | Optimisation, inspection et datagrammes hachés de `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulations de `ProcSpawnDriver`, `ShmDriver` et `TtyDriver`, ainsi que `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulations de `MountWatchDriver`, `WatchDriver` et `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` et compteurs d'injection de pannes étendues.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, file d'opérations et diverses tâches asynchrones.                        |
| `examples/mock_chaos.rs` | Démonstration complète : topologie, zéro copie, annulation, fichiers, tampons locés, récupération de pages et horloge. |

## Utilisation et interface

```rust
//! Dériver le backend de chaos déterministe en thread unique : explorer la topologie simulée, envoyer en zéro copie en deux phases,
//! annuler le future pendant que le noyau détient encore le tampon, acheminer le fichier simulé par flux vers le socket simulé,
//! emprunter un tampon de réception managé et réduire les pages de slots de 4 Ko.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Graine du flux de pannes reproductible.
const SEED: u64 = 0x5eed_cafe;
/// Charge de la démonstration de zéro copie.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Charge écrite dans le fichier simulé.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Charge acheminée vers la réception managée.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nombre de nanosecondes d'une milliseconde simulée.
const NS_PER_MS: u64 = 1_000_000;
/// Nombre de slots soumis dans la démonstration de réduction de pages, dépassant deux pages de 4 Ko.
const BURST_CNT: usize = 130;

/// Interroger `fut` entre les pas de la boucle jusqu'à achèvement.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Imprimer la topologie de 12 CPU sur deux nœuds et un placement de cœur.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Exécuter l'envoi en zéro copie en deux phases et restituer le même bloc tampon.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 1 : le noyau délivre `MORE` et conserve le tampon.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Phase 2 : `NOTIF` réveille le future et restitue le même bloc tampon.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Abandonner le future de zéro copie pendant que le noyau détient encore le tampon.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // Le future a disparu, mais le slot détient encore le tampon.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Écrire dans le fichier simulé, réserver de l'espace et l'acheminer par flux vers le socket simulé.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Emprunter un tampon de réception managé et tolérer l'épuisement injecté.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Remplir plusieurs pages de slots, puis restituer les pages libres à l'allocateur.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Attendre que la complétion en retard de la page récupérée arrive et soit écartée.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Lire les deux horloges et avancer manuellement le temps du pilote.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Imprimer les compteurs collectés par le moteur de chaos.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Pour une démonstration complète exécutable, voir [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interface

### Driver et plateforme

`MockPlatform` implémente `Platform` : `probe_topo` renvoie `MockTopo`, `new_driver` renvoie le driver et le poignee de réveil ; les types associés `Topo`, `Wake` et `Driver` sont respectivement `MockTopo`, `MockWake` et `MockDriver`.

`MockDriver` détient l'état complet de la boucle de test et ne peut être utilisé que sur le thread qui l'a créé.

- `new` / `with_chaos` : crée un pilote calme selon `DriverCfg`, ou avec une configuration explicite du chaos ; les deux renvoient `Rc<Self>` et `MockWake`. Une géométrie de `DriverCfg` invalide est rejetée par `InvalidInput` avant tout enregistrement de l'état du pilote.
- `tick` : déplace la file tampon dans la liste des opérations en cours et fait avancer d'un pas ; renvoie le nombre d'opérations complétées à ce pas.
- `advance_clock` / `now_ns` : fait avancer ou lit l'heure simulée manuellement.
- `chaos_stat` : récupère un instantané des compteurs.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt` : nombre de slots en cours, nombre de pages de 4 Ko, plancher de génération et nombre cumulé de pages récupérées.
- `raw_wait_slot_cnt` : nombre brut de slots d'attente de disponibilité ; zéro indique l'absence de fuite de slot.
- `tcp_pair` / `uds_pair` : crée une paire d'extrémités de flux déjà connectées.
- `set_direct_io` : choisir d'accepter ou non l'ouverture en mode non tamponné.
- `take_wake_cnt` / `take_wake_record` : lit et remet à zéro les enregistrements de réveil locaux ; le second renvoie également le cœur source de la dernière inscription faite sur le thread propriétaire via `wake_from_core`.
- Implémente `Clock` : `now_ns` transmet vers l'horloge simulée.
- Implémentation de `IoDriver` : `flush_submit` déplace la file de soumission tamponnée, `submit_wait` n'avance qu'un seul pas virtuel et ignore `timeout`, `reclaim_idle` récupère immédiatement les pages inactives, `local_wake` renvoie un jeton de réveil pointant vers la boucle courante. Le mock ne gare pas de thread réel : l'état réseau et fichiers appartient au thread propriétaire ; entre deux pas, aucune source externe ne peut compléter une opération. Le réveil distant ne fait qu'`unpark` le thread propriétaire — il faut un `park` réel pour l'observer. Un blocage réel détruirait la détermination et empêcherait Miri de vérifier ; la sémantique d'attente exige donc que l'appelant interroge la complétion et reprenne l'avancement, et ne doit pas être comprise selon la sémantique bloquante de `submit_wait` du noyau.
- Implémente également `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` et `FsDriver`, plaçant les requêtes fichiers et sockets dans la même liste en cours.

### Configuration de chaos et compteurs

`ChaosCfg` décrit les taux de pannes ; les champs en pourcentage sont tronqués à 100 lorsqu'ils sont définis via les méthodes `with_*`.

- `seed` : graine du flux aléatoire reproductible.
- `reorder_pct` : pourcentage de complétions désordonnées.
- `short_io_pct` : pourcentage de transferts tronqués.
- `short_max_len` : longueur maximale en bytes des transferts courts.
- `enobufs_pct` : pourcentage d'échecs d'allocation de tampons gérés.
- `zc_notif_delay_max` : nombre maximal de battements de délai avant la notification sans copie, garanti non nul par le type.
- `stale_cqe_pct` : pourcentage de complétions tardives laissées en suspens.
- `reclaim_every_tick` : intervalle en battements entre deux récupérations de pages inactives ; zéro désactive la récupération.
- `new` : configuration calme, aucune panne injectée ; `Default` équivaut à `new(0)`.
- `stress` : configuration à haute intensité — désordre 40 %, transferts courts 35 %, plafond 64 bytes, épuisement 15 %, délai de notification 3 battements, retard 30 %, récupération tous les 16 battements.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick` : remplacement individuel du champ correspondant.

`ChaosStat` conserve les compteurs : `submit_cnt` (nombre de soumissions), `complete_cnt` (nombre de complétions), `reorder_cnt` (nombre de réordonnancements), `short_io_cnt` (nombre de transferts courts), `enobufs_cnt` (nombre d'épuisements, qu'ils proviennent du pool ou de l'injection), `zc_more_cnt` (nombre de premières complétions portant `MORE`), `zc_notif_cnt` (nombre de complétions de notification), `cancel_cnt` (nombre de tâches en vol abandonnées), `orphan_drop_cnt` (nombre de slots orphelins libérés, incluant les slots orphelins libérés lors de la complétion et les extrémités non adoptées libérées lors de la destruction dans n'importe quel thread), `stale_cqe_injected_cnt` (nombre de complétions en retard injectées), `stale_cqe_ignored_cnt` (nombre de complétions en retard écartées), `reclaim_page_cnt` (nombre de pages récupérées).

`is_enobufs` détermine si l'erreur est un épuisement injecté : la classification est `OutOfMemory` et le code système correspond à la marque d'injection `105`. La valeur d'erreur est sans allocation ; l'épuisement du pool et l'épuisement injecté renvoient la même erreur.

### Topologie

`MockTopo` simule 2 nœuds NUMA ; chaque nœud dispose de 2 cœurs de performance et de 2 cœurs d'efficacité, chaque cœur de performance étant associé à 2 frères en hyper-threading, soit 12 processeurs logiques au total.

- `new` / `with_cpu_li` / `Default` : construit la disposition par défaut, ou selon la liste de processeurs fournie par l'appelant.
- `reset_pin` : efface l'enregistrement d'attachement à un cœur du thread courant.
- `Topology` : `probe` renvoie la disposition fixe, `allowed_cpu_li` fournit la liste des processeurs, `pin_current` enregistre le processeur courant, `pin_verify` vérifie l'enregistrement.

### Réveil

`MockWake` est un poignee de réveil inter-thread, implémentant `RemoteWake`.

- `wake` / `wake_from_core` : sur le thread propriétaire, incrémentent le compteur ; `wake_from_core` enregistre en plus le cœur source. Sur un autre thread, les deux appellent simplement `Thread::unpark` sans modifier le registre.
- Un réveil arrivé après la destruction du driver ne recrée pas l'entrée du registre ; le registre local au thread ne reste pas en suspens.
- `MockDriver::take_wake_record` lit et remet à zéro le compteur et le cœur source le plus récent ; `take_wake_cnt` ne renvoie que le compteur, mais remet également ce enregistrement à zéro.

### Horloge

`MockClock` est une horloge monotone qui ne lit pas l'heure du système d'exploitation.

- `new` : l'horloge reste au zéro absolu.
- `now_ns` / `tick_cnt` : nombre de nanosecondes courants et nombre de pas exécutés.
- `advance` / `advance_ns` : avance par intervalle de temps ou par nombre de nanosecondes, avec addition saturée.
- `step_tick` : avance du nombre de nanosecondes indiqué et incrémente le compteur de pas.
- `Clock::now_ns` : porte le même nom que la méthode intrinsèque ; renvoie vers la même lecture.

### Système de fichiers

`MockFs` est l'implémentation purement en mémoire derrière `FsDriver` : le répertoire racine est `/`, les chemins sont découpés sur `/` et `\` avec résolution de `.` et `..` ; chaque fichier ouvert correspond à une poignée, et la liste des répertoires est triée par nom. `MockFile` est une poignée numérotée, implémentant `Debug`.

- Vérifie `direct`, `create`, `create_new` et `truncate` à l'ouverture ; le chemin parent doit être un répertoire. En création exclusive, un nom déjà occupé (y compris un lien symbolique orphelin) renvoie `AlreadyExists`, sans suivre le lien final.
- L'ouverture en mode ajout seul confère les droits d'écriture ; les écritures se font toujours en fin de fichier. Pour un nouveau fichier, les bits de permission fournis par l'appelant sont appliqués, sans application du umask de l'hôte ; une réouverture ne modifie pas les permissions existantes.
- Les droits de lecture/écriture sont vérifiés selon le mode d'ouverture ; les écritures en ajout se placent en fin de fichier ; une écriture non vide étend le fichier par zéro ; une écriture vide renvoie zéro, sans modifier la longueur ni les horodatages ; `file_alloc` ne réserve que de la capacité ; `file_set_len` ajuste la longueur ; les longueurs dépassant l'espace d'adressage sont rejetées, et un échec de réservation renvoie mémoire insuffisante.
- Les descripteurs bruts enregistrés conservent le mode d'ouverture et l'inode présents au moment de l'enregistrement ; ils ne peuvent être repris qu'une seule fois, et la fermeture après reprise libère la référence initiale.
- Les opérations sur répertoires couvrent la création, la création récursive, la suppression de fichier, la suppression de répertoire vide, le renommage, la synchronisation de répertoire et la listation ; le répertoire racine ne peut ni être supprimé ni renommé, et le renommage ne peut pas déplacer un répertoire dans sa propre sous-arborescence.
- Un chemin non UTF-8 valide, une plage dépassant l'espace d'adresses, un répertoire non vide, etc. sont mappés sur le `io::ErrorKind` correspondant.

Le type associé `File` de `FsDriver` est `MockFile` ; les méthodes comprennent `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` et `fs_read_dir`.

`send_file_raw` de `SendFileDriver` lit l'intervalle indiqué dans le fichier simulé et l'écrit vers l'extrémité de flux ; renvoie le nombre de bytes réellement transmis.

### Pool de tampons et sockets

`MockBufPool` est créé par `NetDriver::buf_pool_new` ; il conserve un nombre fixe de blocs initialisés à zéro.

- `total_cap` / `buf_len` / `free_cnt` : nombre total de blocs, taille en bytes de chaque bloc et nombre actuellement libre.
- L'échec de l'acquisition de bloc signale `ENOBUFS` ; l'épuisement injecté aboutit à la même erreur. `buf_acquire` et les chemins de réception managée partagent le même compteur d'injection ; l'épuisement du pool lors de la réception UDP managée est donc également visible dans le mock.
- `MockManagedBuf` est un bloc locé : `as_slice` renvoie le préfixe initialisé, `cap` renvoie la capacité totale du bloc ; implémente `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` et `SetLen` ; à la destruction, le bloc est restitué au pool.

`MockSock` est un identifiant de socket enregistré auprès du pilote. `MockUnboundSock` est un identifiant ouvert par le pilote mais pas encore remis à la boucle d'événements ; `sock_adopt` vérifie le pilote et le thread propriétaire — un identifiant étranger déclenche `Unsupported`. Un identifiant accepté mais non adopté, qu'il soit détruit dans le thread courant ou dans un autre thread, écrit le numéro d'extrémité dans la file de libération partagée du pilote, qui procède à la libération au pas suivant, conformément au contrat `Send` et de propriété linéaire de `UnboundSock`.

Les méthodes de `NetDriver` sont `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` et `sock_close` ; les deux méthodes de récupération de socket standard renvoient `Unsupported`.

`TcpDriver` surcharge `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown` ; `tcp_connect_with` établit d'abord la connexion avant d'envoyer le tampon. Pour les connexions acceptées lors d'une écoute générique, l'adresse locale est la destination de la connexion du client ; à épuisement des ports éphémères, la liaison renvoie `AddrInUse`. Un `accept` exécuté sur un socket de flux sans appel préalable à `listen` se termine par `InvalidInput`.

`UdpDriver` couvre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` et `udp_send_gso`, ainsi que les opérations non bloquantes `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` et `try_send_gso`. `udp_recv_meta_from` rapporte les mêmes métadonnées que le chemin par lots : `len` ne dépasse pas la capacité du tampon de réception, `truncated` indique que le datagramme a été tronqué, la taille des segments et les bits ECN sont conservés tels quels ; par défaut, `udp_recv_managed_from` obtient des blocs via `buf_acquire` et partage l'injection d'épuisement avec les autres mécanismes de blocs gérés. La charge utile segmentée par défaut est de 1472 octets, les ports temporaires des datagrammes sont alloués à partir de 50000 et, en cas d'épuisement, la liaison renvoie `AddrInUse`.

`UdsDriver` couvre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown` ; la table d'écoute par chemin garantit qu'un même chemin ne peut être lié qu'une seule fois ; l'adresse locale est représentée par une adresse non spécifiée.

### Simulation de chaos étendue

- `ExtChaosCfg` et `ExtChaosStat` : injectent respectivement le dépassement de surveillance de répertoires (`watch_overflow_pct`), le réordonnancement (`watch_reorder_pct`), les conflits de verrous de plage (`lock_conflict_pct`), le plafond de quota de descripteurs UDS (`handle_quota_cap`) et la troncature des messages de contrôle (`cmsg_trunc_pct`).
- Contrats de couverture : `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, liens physiques, liens symboliques, verrous de plage, horodatage et E/S vectorielle), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` et `TtyDriver`, le tout restant mono-cœur, sans appel système, et compatible avec les vérifications strictes de Miri.
- Descripteurs correspondants : `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard` ; `MockDriver::proc_record` renvoie le `MockSpawnRecord` du pid concerné, qui enregistre le programme, les paramètres, l'environnement, le répertoire de travail, les descripteurs hérités, les signaux livrés et l'état des signaux en attente.

## Détail de l'évaluation des performances

${ ./bench/detail.md }
