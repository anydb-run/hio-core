# hio_mesh

Couche de communication inter-noyaux du runtime hio, destinée aux runtimes multi-noyaux à mémoire partagée et liés aux threads. Elle entretient pour chaque paire de noyaux un canal orienté à producteur unique et consommateur unique, une boîte aux lettres par noyau que des producteurs externes peuvent écrire de manière concurrente, et utilise des flancs de sommeil pour coordonner les réveils inter-noyaux.

Fournit trois sous-systèmes au-dessus des canaux et boîtes de réception : `SockDispatcher` répartit les sockets non liés reçus côté écouteur entre les cœurs selon la charge ; `SpawnHub` crée une boîte de réception par cœur et la scinde en worker et client, `SpawnClient::spawn_on` achemine un futur `!Send` vers un cœur cible pour exécution ; `Sharded<T>` maintient une instance de service `!Send` sur un thread dédié par cœur et fournit une entrée d'appel inter-cœurs. `Sharded` utilise directement le `SpawnInbox` et le slot de réveil `WakeSlot` internes à chaque shard, sans passer par `SpawnHub` ni `WakeMatrix`. Ces chemins ne transmettent que la propriété, sans partage d'état de tâche.

## Caractéristiques principales

- Matrice SPSC orientée à allocation paresseuse : `MeshSpscMatrix::new(core_cnt, ring_cap)` n'alloue que `core_cnt²` en-têtes `CachePad<LazySpscRing<T>>` ; les tableaux de slots ne sont alloués qu'à la première écriture. Les paires orientées sans communication et les diagonales inutilisées n'occupent pas de mémoire de slots. `CachePad` est aligné sur 128 octets sur x86_64 et aarch64, de sorte que des paires orientées adjacentes ne se contestent pas les lignes de cache. La matrice est `!Sync`, `split` extrait un `CoreEndpoint` unique par noyau ; les endpoints sont `Send` mais `!Sync`, garantissant qu'il n'y a qu'un seul thread producteur et un seul thread consommateur par anneau.
- Boîte de réception MPSC segmentée sans encapsulation : `MpscInbox<T>` stocke les valeurs directement via `hio_queue::MpscSeg<T>`, sans allocation avant la première mise en file ; le flux stable réutilise des blocs de 64 slots en conservant deux blocs de réserve, éliminant l'encapsulation par message. La mise en file exécute d'abord `pending_cnt.fetch_add(1, Release)` puis écrit la valeur ; la re-vérification au bord de sommeil ne rate pas les éléments en cours de publication. `try_pop` effectue `fetch_sub(1, Release)` après extraction ; lorsqu'un slot est réservé mais non publié, il recule plutôt que de tourner à vide ; `trim_spare` permet de restituer les blocs de réserve. Les poignées de producteur `MpscPush<'_, T>` et `InboxTx<T>` implémentent `Sync` pour permettre l'écriture partagée par plusieurs producteurs ; `InboxRx<T>` et `MpscInbox` fournissent `recv_async` et `drain_async` sans polling via le slot de réveil sans verrou monooctet `InboxWaker`.
- Réveil par flanc de sommeil : `CoreWakeGate<R>` coordonne les deux côtés avec quatre états — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` —, réutilisant la machine à états de `hio_queue::SleepGate` et formant avec les exécuteurs et autres composants hio le même flanc de Dekker. Le producteur publie d'abord le message, exécute `light_barrier` puis lit l'état ; seul le flanc étroit `CORE_SLEEPING -> CORE_PENDING` déclenche `RemoteWake` en passant par le noyau, et l'état est passé à `CORE_NOTIFIED` seulement après acceptation par l'arrière-plan. Un producteur qui rencontre `CORE_PENDING` attend la conclusion de cette réclamation et ne traite pas une réclamation non livrée comme notifiée ; en cas d'échec du réveil, le flanc est ramené à `CORE_SLEEPING`, le prochain producteur (ou une nouvelle tentative de l'appelant) relancera le réveil. Le consommateur `prepare_sleep` entre d'abord en état de sommeil (cette opération inclut un vidage global des buffers d'écriture du processus), re-vérifie la file, n'autorise la suspension que s'il n'y a effectivement aucun travail ; au retour de la suspension, `finish_sleep` est appelé. `WakeMatrix<R>` conserve pour chaque noyau une porte alignée sur cache-line indépendante ; elle peut être créée de manière autonome via `new` ou partager le `CoreState` de l'exécuteur via `new_with_state`.
- Exécution distante de futures `!Send` : les contraintes de `SpawnClient::spawn_on` sont `F: AsyncFnOnce() -> T + Send + 'static` et `T: Send + 'static` ; l'environnement de la fermeture et la sortie doivent traverser les threads, tandis que le futur construit dans la fermeture sur le cœur cible peut être `!Send` et détenir des `Rc`, `Cell`, `RefCell`. Le cœur cible exécute la fermeture une fois que le thread est entré dans `CoreContext`, puis planifie le futur via `try_spawn_local` ; un panic est capturé et converti en `MeshError::TaskPanicked`. Le résultat est renvoyé par `RemoteJoinHandle<T>`, poignée basée sur le canal sans verrou à valeur unique `hio_queue::Oneshot` ; le cœur cible publie le résultat sans verrou, et l'attente peut se faire sur le cœur d'origine, un troisième cœur ou un exécuteur externe ; le rejet de la poignée ne débloque que l'attente, sans annuler la tâche. La tâche est d'abord mise en file puis on réveille ; `spawn_on` renvoie donc `(RemoteJoinHandle<T>, Result<()>)` : l'enveloppe externe signale uniquement l'échec de mise en file, l'interne rapporte le résultat de réveil de la tâche déjà en file. En cas d'échec de réveil, `MeshError::WakeFailed` est retourné : la tâche reste dans la boîte de réception, la poignée demeure valable ; l'appelant réessaye le réveil via `SpawnClient::notify` puis attend la poignée comme d'habitude pour obtenir le résultat, sans redéposer la tâche, et le résultat n'est pas perdu.
- Conteneur à partitionnement symétrique : `Sharded<T>` construit une instance de service `!Send` par cœur sur un thread dédié. `invoke_on` / `invoke_on_all` / `map_reduce` effectuent des appels inter-cœurs et agrègent les résultats, tandis que `stop` vide d'abord les tâches avant de les réclamer une à une. `invoke_on` ne déclenche qu'un seul réveil : une fois la tâche écrite dans le `SpawnInbox` de la partition, le réveilur racine de cette partition marque simultanément le Future cible et réveille la boucle. La boucle de partition et le signal d'arrêt partagent le même slot de réveil interne sans verrou, `WakeSlot` ; lors du remplacement de l'ancien réveilur, l'ancienne boîte est simplement ajoutée à une liste de retrait et n'est libérée qu'à la destruction du slot. Les points d'entrée de démarrage sont organisés en trois niveaux : `start_with` démarre avec un paramètre unique, `start_with_arg` reçoit un paramètre par cœur, et `start_with_enter` installe, une fois le pilote établi, un gardien d'entrée qui survit au thread de travail jusqu'à son exit, couvrant `init` et l'ensemble des appels. `start_with_enter_tick` fait que l'exécuteur de partition conserve l'échelle de temporisation du runtime de l'appelant. `core_cnt`, `stop` et `stop_blocking` interrogent respectivement le nombre de partitions et déclenchent une fermeture asynchrone ou synchrone.
- Distribution de sockets : `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixe le nombre de cœurs, la capacité du tampon circulaire, la matrice de réveil et la stratégie de sélection. `split` fournit à chaque cœur un `SockCorePort`, ainsi qu'un `Arc<CoreLoadTable>` et un `Arc<WakeMatrix<R>>` partagés. `CoreLoadTable` contient, par cœur, un `AtomicU32` aligné sur une ligne de cache. `SelectPolicy::PowerOfTwo` effectue uniquement deux lectures relâchées et sélectionne la cible en temps constant ; `RoundRobin` utilise un curseur propre au port, et `LeastLoaded` procède à un balayage linéaire. La source aléatoire est `fastrand::Rng`, la graine étant fournie par l'appelant. Chaque distribution commence par occuper le slot de charge cible via `OwnedConnGuard::acquire` ; en cas de tampon plein, d'annulation ou de fermeture, le rollback est automatique à la destruction de l'enveloppe. Le cœur cible obtient un `AdoptedSock<S>` via `try_recv_from` ou `drain_inbox` ; le compteur de charge est maintenu tant que le socket est actif, puis décrémenté de un pour ce cœur après libération du gardien, et remis à zéro s'il n'y a plus d'autre connexion. `dispatch_to` livre directement au cœur spécifié, tandis que `try_recv_envelope_from` récupère un `SockEnvelope<S>` accompagné de son gardien. `new_from_remote_li` crée un répartiteur directement à partir des handles de réveil par cœur ; `load_table` / `wake_gate` / `has_pending` permettent aux threads de travail d'effectuer des interrogations.

## Disposition des fichiers

- `src/lib.rs` : déclarations de modules, réexports à la racine de la crate, documentation au niveau de la crate et contraintes de lint globales.
- `src/error.rs` : les branches d'échec de `MeshError` et l'alias `Result<T>`.
- `src/spsc.rs` : `MeshSpscMatrix` et l'endpoint par noyau `CoreEndpoint`.
- `src/mpsc.rs` : `MpscInbox` et le handle producteur `MpscPush`.
- `src/wake.rs` : flanc à quatre états de `CoreWakeGate` et `WakeMatrix`.
- `src/spawn.rs` : `SpawnHub`, `SpawnClient`, `SpawnWorker` et `RemoteJoinHandle` basé sur `hio_queue::Oneshot`.
- `src/sharded/` : conteneur à partitionnement symétrique `Sharded<T>`, incluant par partition sa boîte de réception, son slot de réveil, sa poignée de main de démarrage, son signal d'arrêt et le cycle de vie des threads de travail ; la limite inférieure de pile des threads de travail est identique à celle du runtime.
- `src/dispatch.rs` : `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` et `SelectPolicy`.
- `examples/spawn_dispatch.rs` : démonstration complète de l'exécution distante de futurs `!Send` et du dispatch de sockets par noyau.

## Utilisation et interface

L'exemple complet et exécutable ci-dessous correspond à `examples/spawn_dispatch.rs` :

```rust
//! Exécuter un future `!Send` sur un noyau de travail et dispatcher les sockets entre les noyaux du mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Noyau de travail qui reçoit des tâches dérivées à distance.
const SPAWN_CORE: usize = 0;

/// Nombre de sockets passés au dispatcheur.
const CONN_CNT: usize = 16;

/// Nombre de noyaux couverts par le dispatcheur.
const CORE_CNT: usize = 3;

/// Capacité de l'anneau : chaque socket dispatché peut être contenu, aucun retour arrière ne se produit en cas de file pleine.
const RING_CAP: usize = CONN_CNT;

/// Budget de jobs et de tâches traités par le thread de travail à chaque tour.
const BUDGET: usize = 32;

/// Simulation de socket linéaire : non `Copy`, il est donc déplacé lors du dispatch comme un descripteur réel.
struct MockUnboundSock {
  /// Identifiant unique remplaçant un descripteur de fichier.
  fd_id: usize,
}

/// Adresse de pair déterministe dérivée de l'identifiant de socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Gestionnaire de réveil soutenu par un canal non borné.
///
/// Un réveil émis entre la re-vérification en sommeil et la suspension reste dans la file, donc
/// le thread de travail ne bloquera pas sur une notification déjà survenue.
#[derive(Clone)]
struct ParkWake {
  /// Réveiller le thread de travail en suspension.
  tx: Sender<()>,
}

impl ParkWake {
  /// Créer l'extrémité de réception détenue par le thread de travail et le gestionnaire correspondant.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Créer un gestionnaire pour un noyau qui ne se suspend jamais.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Réveilleur de tâches locales qui lève la suspension du thread en attente.
struct ThreadWake {
  /// Thread bloqué dans `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Faire progresser `fut` sur le thread d'appel jusqu'à achèvement.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Vider les jobs dérivés et les tâches locales d'un noyau individuel jusqu'à ce que `stop` soit positionné.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` exécute d'abord les jobs en file, puis sous la barrière complète de la porte de sommeil
    // re-vérifie la boîte aux lettres et la file locale, avant d'autoriser la suspension.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Exécuter un future `!Send` sur `SPAWN_CORE` et attendre le résultat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Résultat de réveil des tâches dont le rapport de résultat interne a déjà été mis en file d'attente ; même si un réveil de repli est nécessaire, le handle reste valide.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Deux variables locales `Rc<Cell>` rendent ce future `!Send` ; les deux sont uniquement
      // créées et utilisées sur le noyau de travail, jamais sur le thread d'appel.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Libérer le thread de travail en suspension pour que sa boucle observe le drapeau d'arrêt.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatcher des sockets simulés par sélection aléatoire en deux essais et vérifier la libération de la charge.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Le noyau 0 agit en tant qu'accepteur : chaque socket est sélectionné par
  // la politique aléatoire en deux essais, puis acheminé via l'anneau orienté du noyau cible.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Chaque port vide les sockets destinés à son noyau.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Supprimer les sockets acceptés libère tous les gardiens et ramène le tableau de charge à zéro.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Contexte de conception

La communication inter-noyaux suit deux approches courantes : partager une file globale ou créer des canaux indépendants pour chaque paire de noyaux. Une file globale nécessite une synchronisation globale, et le contentieux s'aggrave à mesure que le nombre de noyaux augmente ; des canaux indépendants limitent le contentieux à une seule paire de noyaux, mais la mémoire des slots de `core_cnt²` anneaux peut largement dépasser le volume de communication effectif. `hio_mesh` conserve la propriété sans verrou des canaux indépendants tout en reportant l'allocation des slots à la première écriture : le coût fixe se limite à `core_cnt²` têtes d'anneaux et `core_cnt` portes de réveil, le coût réel croissant avec le nombre de paires orientées actives. Les paires de noyaux inactives n'allouent ni slots ni ne génèrent de contentieux de cache-line.

La conception du flanc de sommeil vise l'asymétrie des coûts entre les deux côtés. Le producteur n'exécute par message qu'un seul `light_barrier` et une seule lecture d'état ; un objectif en `CORE_RUNNING` ou `CORE_NOTIFIED` ne déclenche aucun appel système. Le consommateur n'exécute par suspension qu'un seul `heavy_barrier`, et la re-vérification de la file après l'entrée en état de sommeil verrouille la fenêtre de perte de réveil. Seul le producteur qui réclame la transition de `CORE_SLEEPING` à `CORE_PENDING` appelle le réveil de l'arrière-plan, et ne publie `CORE_NOTIFIED` qu'après acceptation ; en cas d'échec, l'état est ramené à `CORE_SLEEPING` et les notifications du producteur suivant relanceront ce réveil. Un producteur qui rencontre une réclamation `CORE_PENDING` en cours attend sa conclusion avant de décider, empêchant ainsi un flanc où une réclamation « déjà revendiquée mais jamais livrée » serait traitée comme notifiée. Les portes sont remplies en cache-line de manière indépendante par noyau, et la notification d'un producteur n'invalidera pas l'état de sommeil du noyau adjacent.

Le placement des sockets repose sur une sélection aléatoire à deux : à chaque fois, on lit seulement les compteurs relâchés de deux noyaux et on retient le moins chargé, sans verrou global ni instantané atomique de l'ensemble des noyaux. Les compteurs de `CoreLoadTable` sont chacun indépendants ; le résultat de la sélection n'est qu'un indice de placement, non un point de synchronisation. L'exactitude réelle est garantie par `OwnedConnGuard` : en cas d'anneau plein, d'annulation ou de fermeture, une occupation est rétrogradée exactement une fois lors de la destruction de l'enveloppe. L'état du sélecteur reste local au noyau via le port ; `PowerOfTwo` et `RoundRobin` sont en temps constant, `LeastLoaded` en balayage linéaire.
