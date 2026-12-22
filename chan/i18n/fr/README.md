# hio_chan

La bibliothèque de canaux hio : un même noyau de file sans verrouillage fournit à la fois des endpoints bloquants et des endpoints asynchrones.

Le type statique est fixé à la création du canal ; les endpoints peuvent être retournés sans copie. Les nœuds d'attente (suspension et réveil) sont épinglés sur le future ou sur la trame de pile de l'appelant ; les opérations d'envoi et de réception courantes n'allouent aucune mémoire sur le tas.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Nœuds d'attente épinglés sur la pile : `SingleWait` est inliné dans le noyau du canal ; `WaitNode` est directement un champ de `RecvFut` et `SendFut` ; la suspension asynchrone et la suspension bloquante partagent le même automate d'états, et le chemin d'attente n'effectue aucun boîting.
- Flavour statique : `spsc`, `mpsc`, `mpmc` déterminent à la compilation l'implémentation de la file, le degré de production et de consommation ainsi que le registre d'attente ; `Single` et `Multi` indiquent si la poignée peut être clonée et partagée entre threads.
- Interopérabilité bloquant/asynchrone : quatre combinaisons de construction couvrent l'envoi/réception bloquants, asynchrones et mixtes ; `into_async` et `into_blocking` transfèrent directement la propriété du noyau sans copier les données.
- Canal one-shot à lecture-réécriture atomique unique : `oneshot` utilise les drapeaux de sortie du côté émetteur et du côté récepteur pour déterminer l'appartenance du noyau ; une itération terminée n'implique aucune opération atomique côté récepteur ; `OneshotPool` réutilise les noyaux pour éviter les allocations répétées.
- Diffusion de fermeture : `NullQueue` ne transporte pas de messages, il diffuse uniquement le fait que tous les émetteurs sont fermés ; `CloseHandle` est clonable ; le récepteur est réveillé lorsque la dernière poignée est libérée ou lors d'un `close` explicite.
- Groupe d'attente compact : `WaitGroup` pack le bit d'attente, le nombre de gardes et le compteur de propriétaires dans un mot atomique 64 bits unique ; `guard` et la destruction d'une garde effectuent chacun une mise à jour atomique ; `InlineWaitGroup` peut être imbriqué directement.
- Primitif de routage : `Select` enregistre les événements d'arrivée sur au plus 64 canaux au moyen d'un bitmap ; au-delà, des mots de débordement sont branchés à la demande. Il prend en charge l'attente bloquante et asynchrone. Lorsque les slots actifs sont de même type, le balayage complet du tour s'effectue au sein d'une fonction monomorphique. `TypedSelect` fixe le type du récepteur dans sa signature ; à l'exécution, il suit le même routage à tour de rôle que `Select` et n'emploie les paramètres de type qu'au niveau de la compilation pour rejeter les récepteurs hétérogènes. `Multiplex` draine les canaux isomorphes selon le poids de chaque canal.
- Canaux mono-thread : `*_local_async` renvoie des endpoints `!Send` ; le compilateur garantit que les deux extrémités restent dans le même thread, le noyau désactive alors toutes les barrières de réveil inter-cœurs.
- Sélection du protocole de réveil selon la plateforme et la capacité : lors de la construction d'un point de terminaison inter-threads, le protocole est déterminé par `barrier::light_barrier_free()` et la capacité. Linux enregistre l'accélération `membarrier` ; sur Windows, les capacités élevées et les points de terminaison sans limite utilisent le protocole asymétrique « barrière matérielle nulle sur le chemin chaud + rafraîchissement au niveau du processus unique depuis le côté en attente ». Les petites capacités (`cap <= ASYNC_SC_MAX_BOUND`, soit 256) et les autres plateformes conservent un SC symétrique, voir `shared::async_sc_bounded`.
- Intégration runtime optionnelle : avec `rt` activé, le réveil mono-cœur s'enfile en LIFO avec zéro opération atomique, les dépassements de délai réutilisent une roue de temporisation de 4 Ko, et un hook 1 Hz recycle les blocs libres des files segmentées.

## Gating des fonctionnalités

- Construction par défaut (aucune fonctionnalité) : canaux, points de terminaison bloquants et asynchrones, routage, groupes d'attente, canaux à usage unique et diffusion de fermeture
- `rt` (non par défaut) : introduit [hio_exec](https://docs.rs/hio_exec) ; ajoute `send_timeout` et `recv_timeout` aux points de terminaison asynchrones, ainsi que `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` et le seuil de réveil UI
- `spin-stats` (non par défaut) : compteurs locaux par thread pour le sélecteur (`spin_stat::Stats`, `take` et `record_*`), avec transfert vers `hio_queue/spin-stats` ; le routeur enregistre le nombre de sondages de créneaux par thread. Lorsque cette fonctionnalité est désactivée par défaut, le surcoût de comptage est nul

Le module `rt` est lui-même `pub(crate)` et n'est pas exposé à l'extérieur ; une fois activé, seul `TrimSpare` est exporté via la racine du crate, la porte de réveil UI étant exportée par le module `ui_wake` et `ChanUiGate`.

Les endpoints asynchrones ne dépendent pas de `rt` : `send` et `recv` génèrent des futures sans boîting ; `send_with_timer` et `recv_with_timer` acceptent n'importe quel future de temporisation.

## Organisation des fichiers

- `src/lib.rs` : déclarations de modules, réexportation des types d'endpoints et d'erreurs, ainsi que les traits unifiés `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs` : types d'erreurs pour les opérations de canal et les dépassements de délai.
- `src/block_tx.rs` : émetteurs bloquants `Tx`, `MTx` et `WeakTx`.
- `src/block_rx.rs` : récepteurs bloquants `Rx`, `MRx`, `WeakRx` et vues itératrices.
- `src/async_tx.rs` : émetteurs asynchrones `AsyncTx`, `MAsyncTx` et future d'envoi sans boîting `SendFut`.
- `src/async_rx.rs` : récepteurs asynchrones `AsyncRx`, `MAsyncRx` et future de réception sans boîting `RecvFut`.
- `src/local.rs` : endpoints mono-thread `LocalTx`, `LocalRx` et futures `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs` : constructeur monoproducteur / monocousommateur, ainsi que les alias de types `Ring`, `One`, `Seg`.
- `src/mpsc.rs` : constructeur pour producteurs multiples et consommateur unique, ainsi que des alias de types pour `Ring`, `One`, `Seg`, `SegFifo` et `Null`.
- `src/mpmc.rs` : constructeur pour producteurs multiples et consommateurs multiples, ainsi que des alias de types pour `Ring`, `One`, `Seg`, `SegFifo` et `Null`.
- `src/flavor.rs` : définitions des types statiques `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs` : noyau `ChanShared`, séparant file et compteur de référence froid par une ligne de cache de 128 octets.
- `src/wait/` : registre d'attente `WaitReg`, nœud de blocage `BlockNode`, nœud asynchrone `WaitNode` pouvant être ancré dans un `Future`, et `SingleWait` en ligne.
- `src/wait_multi.rs` : registre multi-attenteurs `MultiWait`.
- `src/select/` : `Select`, `SelectMode`, `SelectToken` et `SelectRx`, avec entrées asynchrones et implémentation de slots.
- `src/typed.rs` : coquilles de type homogène `TypedSelect` et `TypedToken` pour `Select`, qui fixent le type du récepteur à la compilation au moyen de paramètres de type.
- `src/sel_state.rs` : bitmap d'arrivée sans verrouillage et état d'attente partagés entre `Select` et `Multiplex`.
- `src/mux.rs` : vidage par lots pondéré de `Multiplex`, `Mux` et `DEFAULT_WEIGHT`.
- `src/oneshot.rs` : canal one-shot `OneshotTx`, `OneshotRx` et pool de noyaux `OneshotPool`.
- `src/null.rs` : file de diffusion de fermeture sans tampon `NullQueue` et `CloseHandle`.
- `src/wg.rs` : `WaitGroup`, `InlineWaitGroup` et `WaitGuard`.
- `src/stream.rs` : aides de course à la temporisation et états de poll réutilisables pour `AsyncStream` et `AsyncSink`.
- `src/rt.rs` : module privé sous la fonctionnalité `rt`, fournissant `TrimSpare` et un crochet de récupération de blocs libres ; seul `TrimSpare` est exporté via la racine du crate.
- `src/ui_wake.rs` : sous la fonctionnalité `rt`, porte d'éveil UI à front unique `ChanUiGate`, réutilisant le `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs` : module de comptage local par thread pour le sélecteur sous la fonctionnalité `spin-stats` (`Stats`, `take` et `record_*`).
- `examples/basic.rs` : démonstration complète de commutation bloquante et de conversion bloquant-vers-asynchrone.
- `examples/typed_select.rs` : démonstration de commutation bloquante avec `TypedSelect` pour canaux de même type.
- `examples/mem_audit.rs` : mesure de la mémoire résidente des canaux au repos, rapportant les événements d'allocation en trois phases : construction, envoi unique et après vidage.

## Utilisation et interfaces

L'exemple complet ci-dessous correspond à `examples/basic.rs` :

```rust
//! Démonstration de hio_chan mixte bloquant/asynchrone, de la commutation Select et des dépassements de délai rt.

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
  // 1. MPSC bloquant et Select multicanaux entre threads OS.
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

  // 2. Producteur bloquant → récepteur hio_exec asynchrone, avec dépassement de délai via roue de temporisation 4 Ko.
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

La démonstration produit deux lignes : `blocking select received: ["alpha", "beta"]` (l'ordre dépend de la succession des deux threads producteurs) et `hybrid async value: 42`. Le second segment nécessite la fonctionnalité `rt`.

### Constructeurs

`hio_chan::spsc`, `mpsc` et `mpmc` exportent chacun les fonctions suivantes :

- `bounded_block(cap)` : anneau borné, émetteur bloquant et récepteur bloquant.
- `bounded_async(cap)` : anneau borné, émetteur asynchrone et récepteur asynchrone.
- `bounded_block_async(cap)` : anneau borné, émetteur bloquant et récepteur asynchrone.
- `bounded_async_block(cap)` : anneau borné, émetteur asynchrone et récepteur bloquant.
- `one_block()`, `one_async()` : file de relais de capacité 1.
- `unbounded_block()`, `unbounded_async()` : file segmentée non bornée.
- `unbounded_block_fifo()`, `unbounded_async_fifo()` : variante FIFO globale de la file segmentée non bornée (`SegFifo`) ; l'ordre de réception est garanti par des numéros de ticket pour tous les producteurs et après déplacement de poignées entre threads, au prix d'une ligne de ticket partagée par les multiproducteurs. Fournie par `mpmc` et `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()` : canaux mono-thread de `spsc` et `mpsc`, renvoyant `LocalTx` et `LocalRx`.
- `mpsc` et `mpmc` proposent en outre `null_block()`, `null_async()` : canaux de diffusion de fermeture, renvoyant `CloseHandle` et un récepteur.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` et `new::<F, S, R>()` : construction d'extrémités à partir d'un `Flavor` personnalisé ; `build_sc` impose le protocole de réveil aux deux extrémités.

Les constructeurs renvoient des alias de paires d'extrémités : `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` et `AsyncBlockPair<F>` ; `spsc` et `mpsc` disposent en plus de `LocalPair<F>` au même thread.

Le `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` et `mpsc::unbounded_local_async()` est une file non bornée à voies par thread producteur : les envois dans un même thread producteur sont strictement FIFO, mais aucun ordre n'est garanti entre producteurs distincts. Le partage de voies est basé sur le thread et non sur la poignée d'envoi ; ainsi, après avoir déplacé une poignée `MTx` ou `MAsyncTx` vers un autre thread, les messages précédents de cette poignée peuvent être reçus après ceux du nouveau thread. Pour préserver l'ordre mono-poignée après un déplacement inter-thread, fixez la poignée à un thread unique pour l'envoi ou synchronisez vous-même les envois.

Pour un ordre global, utilisez `mpsc::unbounded_block_fifo()` ou `mpsc::unbounded_async_fifo()` (`SegFifo`) : il conserve une chaîne de tickets unique, le récepteur voit les messages de tous les producteurs dans l'ordre d'envoi, et un déplacement de poignées inter-thread ne perturbe pas l'ordre ; le prix est que chaque envoi d'un multiproducteur contend la même ligne de cache de ticket, ce qui fait baisser le débit avec le nombre de producteurs. Privilégiez le `Seg` par défaut lorsque le débit est prioritaire et que seul l'ordre intra-thread importe.

Le `Seg` de `mpmc::unbounded_block()` et `mpmc::unbounded_async()` est également partagé par thread producteur : 16 voies `MpmcSeg` indépendantes, chacune traitant plusieurs producteurs et plusieurs consommateurs ; les consommateurs balayent les voies par rotation. FIFO intra-thread producteur, sans ordre entre producteurs distincts ; l'effet d'un déplacement de poignée inter-thread est identique à `mpsc`. Pour un ordre mono-poignée inter-thread ou un ordre global par ticket, utilisez `mpmc::unbounded_block_fifo()` et `mpmc::unbounded_async_fifo()` (`SegFifo`) : retour à une chaîne `tail`/`head` unique, au prix d'un contentement sur la même ligne de ticket par tous les threads.

Les 16 voies du `Seg` par défaut sont installées à la demande, chaque voie ne cache que 1 ou 2 blocs de réserve ; un canal au repos occupe environ 1,2 Ko (MPSC) et 0,9 Ko (MPMC) en mémoire résidente, contre 2,0 Ko et 1,4 Ko pour le `SegFifo` mono-voie (charge `u64`). Les voies inutilisées n'allouent aucun bloc message ; la première voie d'un producteur installe son coquille et alloue le premier bloc au premier envoi (coquille 512 octets, bloc 2072 / 1024 octets pour `u64`) ; le consommateur balaye selon le bitmap `used`, un producteur isolé sur une voie à index élevé n'exige qu'une seule exploration. Avec beaucoup de canaux et peu de threads émetteurs, préférez `Ring` ou `SegFifo`.

### Endpoints bloquants

`Tx` et `MTx` offrent `try_send`, `send`, `send_timeout`, `send_batch` et `send_batch_vec` ; `Rx` et `MRx` offrent `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` et `iter`.

Les deux extrémités exposent les requêtes d'état `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` ; `into_async` convertit en endpoint asynchrone. `downgrade` sur `MTx` et `MRx` produit `WeakTx` et `WeakRx` ; les poignées faibles ne prolongent pas la durée de vie du canal.

### Endpoints asynchrones

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` offrent `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, ainsi que `send_with_timer` et `recv_with_timer`. Après activation de `rt`, s'ajoutent `send_timeout`, `recv_timeout`, `bind_ui_wake` et `register_reclaim`. Le `downgrade` de `MAsyncTx` et `MAsyncRx` produit respectivement `WeakAsyncTx` et `WeakAsyncRx` ; les poignées faibles n'allongent pas la durée de vie du canal.

`AsyncTx` et `AsyncRx` utilisent un registre à créneau d'attente unique ; `send`, `recv` ainsi que leurs variantes temporisées empruntent exclusivement `&mut self`, si bien qu'un même point de terminaison ne peut avoir qu'un seul future en attente ; `MAsyncTx` et `MAsyncRx` utilisent un registre à plusieurs attenteurs, restent sur `&self` et permettent des attentes concurrentes.

`AsyncStream` et `AsyncSink` empruntent respectivement de manière exclusive `AsyncRx` et `AsyncTx` lors de leur construction (`new(&mut rx)`, `new(&mut tx)`), conservent l'état des futures entre les itérations de sondage pour que la boucle select puisse re-sonder l'envoi et la réception.

### Canaux mono-thread

Lorsque les deux extrémités sont utilisées dans le même thread, les barrières du protocole de réveil ne sont qu'un coût. Les constructeurs `spsc::bounded_local_async`, `mpsc::bounded_local_async` etc. renvoient `LocalTx` et `LocalRx` ; leur `PhantomData<Rc<()>>` rend les endpoints et les futures produits par `send` et `recv` `!Send` ; le compilateur refuse tout déplacement inter-thread, et le noyau saute alors `sc_fence`, `light_barrier` et la barrière de bord de stationnement.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dans le même thread, l'envoi et la réception non bloquants sont directement possibles ; en alternance, aucune suspension.
tx.try_send(1).expect("slot disponible");
assert_eq!(rx.try_recv().expect("dans la file"), 1);

// Anneau plein : le future d'envoi s'enregistre pour le réveil, attendant que l'autre extrémité du même thread défile.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` propose `try_send`, `send`, `try_send_batch` et les requêtes d'état ; `LocalRx` propose `try_recv`, `recv`, `try_recv_batch` et les requêtes d'état. Le `LocalTx` de `mpsc` peut être cloné dans le même thread ; celui de `spsc` ne l'est pas.

Les endpoints mono-thread ne fournissent ni envoi/réception bloquants, ni `into_blocking`, ni poignées faibles, ni enregistrement dans `Select`, ni `register_reclaim` : ces interfaces céderaient le noyau à un autre thread ou introduiraient une frontière inter-thread, ce qui contredit le prérequis d'absence de barrières.

### Protocole de réveil

Les points de terminaison inter-threads disposent de deux voies de fermeture des arêtes Dekker ; à la construction, l'une des deux est choisie selon la plateforme et la capacité (`shared::async_sc` / `shared::async_sc_bounded`) ; les points de terminaison bloquants et asynchrones suivent la même règle, seule la construction mixte fixe le côté bloquant sur la voie asymétrique :

- Asymétrique : sur le chemin chaud, le producteur ne fait qu'un `light_barrier` ; si Linux a enregistré `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ou sur Windows), c'est un `compiler_fence`, soit zéro barrière matérielle par message ; côté stationnement, on paie un `heavy_barrier` de niveau processus (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symétrique SC : les deux extrémités exécutent chacune un `fence(SeqCst)` entre publication et détection, environ 7,5 ns par message, mais le stationnement ne requiert pas de rafraîchissement de niveau processus.

Le schéma asymétrique économise deux barrières par message, le coût n'étant payé que lors d'un véritable blocage. Quand le taux de blocage est faible, il est plus rapide (scénarios de débit : −25 % à −44 %), mais quand les blocages sont denses, il est au contraire défavorable par un facteur de 1,5 à 1,6 (cas ping-pong de capacité 1). La valeur par défaut pour les points terminaux bornés est donc : `cap <= ASYNC_SC_MAX_BOUND` (256) → SC ; `cap > 256` et les points terminaux non bornés → protocole asymétrique par défaut de la plateforme ; `Multiplex` sélectionne le camp pour chaque flux selon sa propre capacité. Les scénarios `chan/rt_*_park` portent une ligne de comparaison `_asym`, les scénarios `chan/rt_*_b100` une ligne de comparaison `_sc`, et `./tool/benchGuard.js` utilise leurs ratios médians pour verrouiller les deux extrémités de cette règle.

### Commutation

`Select::new(mode)` crée un sélecteur ; `add` renvoie `Result<usize, SelectError>`, le succès incluant le numéro de créneau ; `remove` annule l'enregistrement, tandis qu'`active_cnt` compte les canaux inscrits. Un même point de terminaison récepteur ne peut occuper au plus qu'un créneau dans un sélecteur, et un récepteur à attenteur unique (SPSC/MPSC) ne peut être lié qu'à un seul sélecteur à la fois ; toute violation de ces contraintes renvoie `SelectError::AlreadySelected`, la liaison existante restant inchangée. Les récepteurs à plusieurs attenteurs (MPMC) peuvent être partagés par plusieurs sélecteurs. Un sélecteur peut inscrire au plus `sel_state::SLOT_CAP` créneaux ; en cas de dépassement, `add` renvoie `SelectError::Full` ; un `add` refusé ne modifie pas le bitmap de prèreté, et le coût d'inscription est indépendant du nombre de canaux déjà inscrits.

L'attente bloquante utilise `try_select`, `select`, `select_timeout` ; l'attente asynchrone utilise `select_async`, `select_with_timer`, et `select_timeout_async` réutilise la roue de temporisation sous `rt`. Les modes `Rr`, `Rand`, `Bias` de `SelectMode` déterminent l'ordre de balayage quand plusieurs canaux sont prêts simultanément.

`SelectToken::slot_idx` lit l'index du slot ; `recv` extrait le message du récepteur correspondant ; si le token est détruit sans consommation, le slot pré-occupé est libéré.

`state` renvoie le `sel_state::SelState` partagé entre le sélecteur et les canaux ; d'autres threads peuvent s'en servir pour observer l'état d'attente (`is_waiting_sc`), car le sélecteur lui-même n'est pas partagé entre threads.

Lorsque plusieurs récepteurs sont de même type, on peut utiliser `TypedSelect` : il fixe le type de récepteur dans sa signature et, à l'exécution, se comporte comme un `Select` utilisant `SelectMode::Rr` ; les créneaux, le bitmap, le balayage entre types identiques et le protocole de réveil sont exactement les mêmes. Le paramètre de type sert uniquement à refuser les récepteurs de types différents au moment de la compilation. L'interface est identique à celle de `Select` : `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer` ; sous `rt`, on dispose en outre de `select_timeout_async`. `TypedToken::slot_idx` indique le créneau, et `recv(&R)` permet d'extraire le message.

La démonstration ci-dessous correspond à `examples/typed_select.rs` :

```rust
//! Démonstration de l'utilisation de `TypedSelect` à types fixes sur des canaux de même catégorie.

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

`Multiplex::new()` crée un multiplexeur de flux isomorphes ; `bounded_tx` et `bounded_tx_with_weight` greffent les émetteurs et renvoient `MTx`. Le vidage bloquant utilise `try_recv`, `recv`, `recv_timeout` ; le vidage asynchrone utilise `recv_async`, `recv_with_timer`, et `recv_timeout_async` réutilise la roue de temporisation sous `rt`. Chaque canal vide au plus `poids` messages par tour ; `DEFAULT_WEIGHT` vaut 128.

### Canaux one-shot

`oneshot::channel()` renvoie `(OneshotTx, OneshotRx)`. L'expéditeur ne peut appeler `send(self, val)` qu'une seule fois ; le récepteur lit en bloquant via `try_recv`, `recv` ou `recv_timeout`, ou peut être utilisé directement comme `Future` ou attendre de manière asynchrone via `recv_with_timer`. Lorsque `rt` est activé, `recv_timeout_async` et `bind_ui_wake` sont également fournis.

`OneshotPool::new(cap)` met en cache jusqu'à `cap` noyaux ; `channel()` en emprunte un et le rend après usage ; les requêtes suivantes réutilisent en priorité les noyaux en cache.

### Diffusion de fermeture

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` renvoient `CloseHandle` et un récepteur.

`CloseHandle` est clonable ; `tx_cnt` renvoie le nombre de descripteurs restants, et `close` consomme explicitement le descripteur courant ; `is_closed` sur le descripteur émetteur indique si tous les récepteurs se sont désconnectés. À la libération du dernier descripteur, `recv` sur le récepteur renvoie une erreur de fermeture.

### Groupes d'attente

`WaitGroup::new`, `with_data` et `with_threshold` créent un groupe d'attente ; `guard` génère un `WaitGuard` qui décrémente le compteur lors de sa destruction ; `set_threshold` ajuste dynamiquement le seuil de réveil ; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` et `wait_async` permettent d'interroger l'état et d'attendre. Lorsque `rt` est activé, `bind_ui_wake` est également disponible.

`InlineWaitGroup` définit le seuil par générique constant et propose `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` ; il peut être imbriqué directement dans une structure.

### Mesure mémoire

`examples/mem_audit.rs` installe un allocateur compteur et affiche trois événements précis d'allocation sur le tas pour chaque type de canal : après construction, après un envoi unique, et les blocs de réserve encore tenus après vidage.

```sh
cargo run -p hio_chan --example mem_audit
```

La partie inlinée est imprimée séparément via `size_of`. Les anneaux bornés et les blocs de message sont principalement sur le tas ; les poignées et les tableaux de voies sont principalement inlinés.

### Opérations et erreurs unifiées

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permettent au code générique de traiter uniformément les endpoints de même catégorie.

Les erreurs sont distinctes par opération : `TrySendErr` a `Full` et `Closed` ; `SendErr` signifie que tous les récepteurs sont fermés ; `SendTimeoutErr` a `Timeout` et `Closed` ; `TryRecvErr` a `Empty` et `Closed` ; `RecvErr` signifie que tous les émetteurs sont fermés ; `RecvTimeoutErr` a `Timeout` et `Closed`. Toute erreur d'envoi échoué permet de récupérer le message via `into_inner`.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
