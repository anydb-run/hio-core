# hio_exec

Le noyau de planification mono-cœur de hio. Un thread du système d'exploitation monopolise un cœur d'exécution ; les tâches, la file de prêt, la roue temporelle et le pool de blocage lui appartiennent exclusivement. Le chemin critique de planification n'emploie ni verrou ni instruction atomique.

Il offre trois services aux couches supérieures : créer et réveiller des tâches, réveiller des tâches selon une échéance, et déléguer les appels bloquants à des threads hors-cœur. Les événements d'achèvement sont injectés par le pilote de l'appelant ; le même noyau peut ainsi tourner sous un pilote de plateforme réel comme sous un backend de test déterministe en mémoire pure.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Comptage de référence biaisé : l'en-tête de tâche de 56 octets utilise un compteur simple dans le thread propriétaire ; seuls les réveilleurs clonés inter-cœurs passent par le comptage distant. Réveil local, clonage et libération sont de simples lectures/écritures.
- Slots de tâches paginés : cinq classes de taille de 128 à 2048 octets, alignées sur 16 octets, découpées à partir de pages de 16 Ko. Chaque cœur met en cache les blocs libres ; le chemin critique de création et d'achèvement n'émet pas d'instruction atomique, et l'adresse reste stable pendant la durée de vie de la tâche. Lorsque tous les blocs d'une page entière sont restitués, la page est rendue directement à l'allocationnaire global. Une classe de taille inutilisée pendant un battement 1 Hz complet voit également ses blocs en cache retournés à la page, si bien qu'un cœur au repos ne retient pas la mémoire indûment. Les futures dont l'alignement excède 16 octets basculent vers une allocation indépendante sur le tas.
- Réveil de racine sans atomique : le réveilleur de la future racine de `block_on` place son compteur de référence et son bit de réveil dans des unités ordinaires du thread propriétaire ; les réveils locaux, les clonages et les libérations n'émettent aucune instruction atomique. Seuls les réveilleurs clonés vers un autre thread passent en référence forte et notifient la boucle via un champ atomique. Le réveil inter-cœurs s'émet par un slot de crochet sans verrou, éliminant le verrouillage par réveil. Au signal d'arrêt, on attend d'abord l'achèvement des signaux inter-cœurs en cours, puis on convertit les références locales restantes en compteurs de références fortes ; le dernier thread à libérer un réveilleur en retard le réclame.
- Boucle d'entrée unique : l'exécuteur ne fait qu'une seule entrée de contexte par tour ; les billets de réveil, l'avancement temporel et l'exécution des tâches partagent le même état d'entrée. Un tour sans minuteur échantillonne paresseusement l'horloge de récupération tous les 64 tours ; les boucles au repos ou purement locales n'appellent plus l'horloge à chaque tour.
- Épines adaptatives pilotées par réveil distant : le budget d'attente ne se réinitialise à `SHORT_SPIN_CNT` que lorsqu'un billet a véritablement fait un aller-retour inter-cœurs ou que la future racine a observé un réveil distant ; à chaque épine, l'absence de travail divise le budget par deux. Une boucle I/O mono-cœur pure effectue donc zéro épine avant l'attente noyau, et peut saisir le réveil suivant immédiatement après une rafale d'un producteur distant.
- Tâches sans référence : une tâche dérivée via le contexte du cœur n'enregistre que le numéro de contexte, le pointeur de boîte de réception et la génération ; la création et la libération économisent chacune un incrément du compteur de référence. Les billets inter-cœurs atterrissent directement dans cette boîte de réception, sans balayage de l'annuaire global. La boîte de réception est réutilisée par génération ; les billets expirés sont retournés à l'émetteur, de sorte qu'un réveilleur en retard n'écrit pas dans un nouveau contexte.
- File prête à allocation nulle : un anneau fixe de 2 Ko réside en L1, complété par un slot de dernier réveil et une liste intrusive de débordement réutilisant les champs de l'en-tête de tâche. Une fois le pic passé, la file retrouve son empreinte fixe.
- Minuterie à temps constant : la roue temporelle à bitmap de 64 emplacements sur quatre niveaux occupe au total 4 Ko ; la prochaine échéance est obtenue d'un seul coup par rotation de la bitmap et comptage des zéros de queue, tous les emplacements vides étant sautés ; un `TimerSlot` indépendant, réinstallable sur place et annulable, est également fourni. `with_tick_ns` permet de porter le tick à 250 µs ou 500 µs, sans changer la disposition à 64 emplacements sur quatre niveaux ni l'occupation de 4 Ko ; la durée représentable sur un tour complet diminue avec le tick. Les échéances sous le tick empruntent la voie rapide nanoseconde précise ; tant qu'elles ne sont pas échues, la liste chaînée reste intacte ; lors d'une propagation entre niveaux, toute la liste des échéances arrivées à terme est redistribuée en bloc, en conservant le FIFO au sein d'un même emplacement. L'annulation en lot ne recalcule qu'une seule fois après avoir retiré la valeur minimale courante, évitant un nouveau balayage élément par élément.
- Horloge murale paresseuse et hooks après réveil : `now_ns` / `now_ms` lisent l'horloge monotone mise en cache par l'exécuteur à chaque tour ; `wall_clock_us` / `wall_clock_ms` évitent les appels système `clock_gettime` à haute fréquence grâce à un calibrage paresseux ; `register_wake_hook` permet à un pool de connexions ou à une machine à états d'enregistrer, par génération, des rappels à faible surcoût après le retour du noyau consécutif à un réveil.
- Ordonnancement par groupes pondérés : les groupes d'ordonnancement auxiliaires sont choisis selon le temps d'exécution virtuel mis à l'échelle le plus faible ; la conversion des parts utilise désormais des inverses fixes précalculés : une multiplication-accumulation et un décalage à droite suffisent pour la facturation, sans division entière ; chaque interrogation est facturée selon l'écart d'horloge murale, la facturation d'un tour étant bornée par la tranche coopérative, et le temps durant lequel un thread de cœur est préempté par le système d'exploitation n'est pas imputé au groupe préempté ; un blocage réel dans le poll n'est lui aussi compté que comme une seule tranche, car il monopolise déjà le cœur entier et la tâche bloquante aurait dû être confiée au pool de blocage ; les cœurs n'ayant jamais utilisé de groupe auxiliaire sautent entièrement la réinitialisation à l'inactivité.
- Récupération de mémoire au repos : un crochet de récupération à 1 Hz avance avec la boucle, permettant à la table de slots, au pool de tampons ou au pilote de restituer la mémoire physique inoccupée sans tâche périodique dédiée. Le crochet réside dans une table de slots dense avec génération ; l'enregistrement et le contrôle de vivacité sont en temps constant. La capture du battement réutilise le même tampon, plus aucune allocation en régime stationnaire. Les classes de taille libres de la table de slots de tâches sont aussi suspendues à ce battement ; le temps de la prochaine récupération n'est inclus dans la limite d'attente que si des blocs en cache existent effectivement.
- Pool de blocage à démarrage paresseux : le premier thread de travail n'est créé qu'au premier blocage ; après le délai d'inactivité, le thread sort de lui-même. Un cœur n'ayant pas utilisé le blocage ne laisse aucun thread résiduel. Le résultat est renvoyé via un canal monovalent sans verrou ; le côté attente pollue sans verrou, et l'annulation comme la fermeture du pool se résolvent en erreurs explicites.
- Fermeture ordonnée : l'exécuteur ferme d'abord le réveil racine, annule les tâches actives, vide la roue à minuterie, rejoint les threads de travail, puis libère le pilote en dernier. Un réveil tardif ne trouvera que des signaux déjà fermés.
- `no_std` + `alloc` en double voie : la fonctionnalité par défaut `std` fournit l'horloge système, le pool de threads de blocage et la conversion des erreurs de la bibliothèque standard. Avec les fonctionnalités par défaut désactivées, le noyau de planification, la roue temporelle et la boîte de réception de billets se compilent intégralement ; l'état local est porté par une interface de slot unifiée. Sur plateforme bare-metal, `register_bare_tls_hook` enregistre un rappel « numéro du cœur courant + pointeur de slot par cœur » ; en l'absence d'enregistrement, le slot statique intégré du cœur 0 sert de repli.

## Organisation des fichiers

- `src/lib.rs` : vue d'ensemble du paquet et export des interfaces publiques.
- `src/task/` : en-têtes de tâches, comptage de références biaisé, machines à états et descripteurs de tâches bruts.
- `src/slab.rs` : cache d'emplacements de tâches par classe de taille et par cœur, découpage en blocs de page de 16 Kio et récupération au niveau des pages.
- `src/tls.rs` : emplacements unifiés de l'état local au cœur, données locales au thread hôte et rappels d'emplacements en mode bare-metal.
- `src/cold_mutex.rs` : exclusion mutuelle sur chemin froid : `Mutex` de l'hôte ou verrou tournant d'un seul octet en bare-metal.
- `src/portable.rs` : convergence en cas de panique, terminaison en cas de débordement du comptage de références et repli par cession.
- `src/waker.rs` : table de réveil à double chemin, réveilleurs empruntés et boîte aux lettres de tickets inter-cœurs.
- `src/queue/` : anneau des tâches prêtes, liste chaînée de débordement, budget coopératif et contexte de cœur.
- `src/sched/` : partage coopératif de tranches de temps, préemption et files d'attente équitables pondérées (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/` : roue temporelle, primitives de mise en veille et d'expiration, temporisation périodique, `TimerSlot` rechargeable sur place, point de rappel de récupération à 1 Hz (`ReclaimSlot`) et point de rappel après réveil.
- `src/blocking.rs` : pool de threads bloquants créé à la demande et terminé à l'inactivité (uniquement avec `std`).
- `src/blocking_job.rs` : unité d'effacement de type pour les tâches bloquantes, emplacement à valeur unique pour le résultat et `BlockingHandle` (uniquement `std`).
- `src/stack.rs` : calcul de la limite inférieure de la pile des threads de travail (`worker_stack_byte`, uniquement `std`).
- `src/exec/` : boucle de l'exécuteur, horloge système et ordre d'arrêt.
- `src/step.rs` : passerelle de pilotage en une étape non bloquante destinée à la boucle d'événements de l'hôte (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs` : `CoreState` à trois états avec porte d'activation sur front de veille et `TaskWakeRef`, handle de réveil direct sans atomique.
- `src/ui_wake.rs` : passerelle de réveil UI hôte `UiWakeBridge` fusionnant les fronts entre threads.
- `src/join.rs` : descripteurs de jointure de tâches et extension des résultats.
- `src/comb.rs` : `join`, `try_join`, `select` et `Either` sans allocation.
- `src/error.rs` : causes d'échec des tâches.
- `examples/exec_loop.rs` : démonstration complète : création de tâches, cession, temporisation, blocage et nettoyage à l'arrêt.

## Utilisation et interfaces

```rust
//! Pilote un `Executor` sur un backend mock déterministe : dérivation de tâches,
//! cession coopérative, attente de sleep, interval et timeout, offload d'une
//! closure bloquante, montage d'un crochet de récupération 1 Hz, et démonstration
//! de l'annulation des tâches en arrière-plan lors de la destruction de l'exécuteur.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Comptabilise le nombre de battements de récupération reçus.
struct TickHook {
  /// Nombre de battements reçus.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Positionne un indicateur lorsque la future qui le détient est abandonnée.
struct DropProbe {
  /// Indicateur partagé avec le thread principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valeur collectée pour la démonstration.
struct Summary {
  /// Sortie de la tâche dérivée, lue via `JoinResultExt`.
  joined: u32,
  /// Sortie d'une tâche dérivée via l'entrée libre.
  nested: u32,
  /// Sortie de la closure bloquante offloadée.
  offloaded: u32,
  /// Nombre de battements de récupération reçus pendant le sommeil de la future racine.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // La tâche dérivée cède trois fois avant de produire sa valeur.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'entrée libre pointe vers le contexte dans lequel le thread entre.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // La closure bloquante s'exécute hors cœur et renvoie le résultat via la boucle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un battement par cycle, fourni par la même roue temporelle de 4 Ko.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Le sleep interne dépasse le délai d'expiration ; la course dépasse donc d'abord le timeout.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tâche annulée signale l'annulation plutôt qu'une valeur de retour.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Une fois l'horloge simulée franchie d'un intervalle, le crochet 1 Hz se déclenche.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tâche en arrière-plan est en attente ici ; l'abandon de l'exécuteur l'annule.
    // La sonde est capturée par la future ; même une tâche non polluée l'abandonnera donc.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Voir la démo complète dans `examples/exec_loop.rs`, exécutée sur un backend de test déterministe.

## Interfaces

### Exécuteur

`Executor<D, C = SystemClock>` se lie par défaut à l'horloge système dans `std` et associe un contexte de cœur à un pilote ; en environnement bare-metal (`not(feature = "std")`), l'absence d'horloge système impose de spécifier explicitement le type d'horloge pour `Executor<D, C>`. Une seule implémentation générique prend en charge les deux configurations, et l'ordre de boucle et d'arrêt n'est écrit qu'une seule fois.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns` : construisent respectivement avec l'horloge système (par défaut ou avec un pas de rotation spécifié), l'horloge propre au pilote ou n'importe quelle horloge ; `new` et `with_tick_ns` ne sont disponibles que dans `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state` : récupèrent respectivement le pilote, le contexte du cœur, le handle de réveil de la boucle, entrent dans le contexte ou obtiennent la porte d'activation sur front de veille `CoreState` de ce cœur.
- `spawn`, `spawn_in`, `set_group_share`, `group_share` : créent des tâches dans le groupe par défaut ou dans un `SchedGroup` spécifié, et définissent ou lisent la part du groupe de planification.
- `spawn_blocking`, `set_blocking_cfg` : soumettent des fermetures bloquantes et définissent leur configuration avant la création du pool ; ces deux fonctions n'existent que dans `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile` : installent ou lisent le budget de sondage ; `PollBudget` se divise en budget pour les tâches coopératives et budget pour le sondage actif en espace utilisateur. `from_mode` mappe `PollMode::BusyPoll` sur une fenêtre d'attente active ne dépassant pas `MAX_BUSY_POLL_US` (50 µs), tandis que les autres stratégies d'attente conservent le budget d'interruption ; `set_backoff_from_profile` inscrit dans la configuration globale de repli les profondeurs d'attente active et de cession issues du profil matériel.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook` : ajoutent ou suppriment des points de rappel de récupération à 1 Hz ou des rappels de réveil déclenchés au retour d'une attente bloquante.
- `set_ui_wake`, `clear_ui_wake` : installent ou désinstallent `UiWakeBridge` pour fusionner les réveils distants avec le déclenchement de la boucle d'événements UI de l'hôte, et rechargent automatiquement le verrou de front à chaque début de `poll_step`.
- `block_on` : pilote la future racine. Chaque tour commence par purger les billets inter-cœurs, avancer la roue temporelle et le battement de récupération, puis exécuter un cycle de budget coopératif. Le chemin rapide mono-cœur entre directement dans le tour suivant si la file locale, les billets en attente ou le réveil de racine contient encore du travail ; l'attente ne se déclenche que lorsque les trois sont vides. Sans minuteur et avec `has_dirty_reclaim()` du pilote faux, on passe `None` pour un blocage infini ; sinon l'attente est bornée par le délai d'expiration le plus proche. Le test de file locale vide ne lit que le compteur de longueur, sans balayage de l'anneau de prêt. Un tour où la roue temporelle a ni délai ni crochet de récupération et le pilote est non sale saute la lecture d'horloge ; la valeur reste à sa dernière position d'avancement. Les délais relatifs et battements périodiques montés ensuite rafraîchissent d'abord cette valeur via l'horloge avant de la résoudre en temps absolu. La réentrance dans la future pilotant elle-même lève directement une erreur.
- `poll_step` : avance d'une étape non bloquante en utilisant le budget local et traite les E/S en employant strictement `Duration::ZERO` afin de ne pas bloquer le thread appelant ; renvoie `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` pour que la boucle d'événements UI de l'hôte planifie la prochaine exécution.
- Implémente `Clock` et `LocalSpawn` ; la destruction ferme les signaux, annule les tâches, rejoint les threads de travail puis libère le pilote, dans un ordre fixe.

`SystemClock` prend `Instant` comme origine ; la lecture est en nanos monotones, excluant le temps de veille du système. Disponible uniquement sous `std`. En bare-metal, l'appelant fournit son propre `Clock` via `with_clock`.

### Contexte de cœur et tâches

`CoreContext` détient la file de tâches prêtes, la table des tâches actives, la roue à minuterie, la boîte de réception inter-cœurs et le pool de blocage.

- `new`, `with_now_ns` : création depuis zéro ou à partir d'une lecture donnée.
- `enter` : entre dans le contexte jusqu'à la destruction de `CoreGuard` ; `spawn` et `spawn_in` créent des tâches dans le groupe par défaut ou dans un groupe spécifié ; `set_group_share` et `group_share` lisent et écrivent la part du groupe.
- `drive_budget`, `drive_until_idle`, `drain_remote` : exécuter un tour de budget coopératif, courir jusqu'à l'inactivité, ou ne traiter que les tickets distants.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor` : avancent et interrogent la chronologie ; `next_deadline_ns` lit les valeurs mises en cache à chaque montage, annulation et avancement, sans emprunter la roue temporelle lors de l'interrogation.
- `next_slab_reclaim_ns` : prochain battement à 1 Hz pour la récupération des emplacements de tâches vacants ; n'est renvoyé que s'il existe des blocs en cache ; lorsque la valeur atteint `u64::MAX` et déborderait après incrémentation, renvoie `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active` ; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` n'existent que dans `std`.

La file des tâches prêtes est pilotée par `CoreContext::drive_budget` et `has_queued` ; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` et `clear` sont des détails de disposition internes au crate. `drive_budget` renvoie `DriveStat { polled, has_more }`. `COOP_BUDGET` est le budget coopératif public ; la capacité de l'anneau, la limite de retraits consécutifs LIFO et les formes fixes sont des constantes de disposition internes au crate, non nommées de l'extérieur.

- Entrées libres : `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` permettent de distribuer des tâches et d'interroger ou d'ajuster le poids du groupe dans le contexte actuellement entré.
- Cession coopérative et préemption : `yield_now` renvoie `YieldNow` pour céder une fois le CPU et confier la replanification à l'extrémité FIFO ; `maybe_yield` renvoie `MaybeYield` et ne cède le CPU que lorsque le quantum de temps est épuisé ; `need_preempt`, `preempt_slice_ns` et `set_preempt_slice_ns` lisent et configurent le quantum coopératif par cœur (par défaut `DEFAULT_PREEMPT_SLICE_NS`).
- Groupes d'ordonnancement pondérés : `SchedGroup` (avec `DEFAULT`, `from_raw`, `as_u8`, `index`) identifie le numéro de groupe, dont la limite est `MAX_SCHED_GROUP`, avec un poids par défaut de `DEFAULT_SHARE`.
- Combinateurs sans allocation : `join`, `try_join`, `select` et `Either` effectuent, sur la pile de l'appelant et avec un nombre d'opérandes fixe, un sondage concurrent ou une course.
- Poignées de tâche : `RawTask` fournit l'ordonnancement, l'annulation, le réveil et la jonction au niveau de la tâche ; `TaskSched` est le contrat d'ordonnanceur porté par la tâche, `TaskHdr` est un en-tête de tâche de 56 octets fixe, et `current_owner_id` renvoie le numéro de propriétaire du thread courant.

La tâche de jonction attendant `JoinHandle<T>` est insérée à l'extrémité FIFO par notification d'achèvement plutôt qu'au slot de réveil le plus récent : les tâches du même niveau venant d'achever se terminent généralement dans le même tour, et exécuter d'abord le côté jonction ne ferait que le bloquer à nouveau. `JoinHandle<T>` implémente `Future<Output = ExecResult<T>>` ; sous `std`, cet alias est `io::Result<T>`, en bare-metal il s'agit de `hio_trait::IoResult<T>` indépendant de l'allocation. Les méthodes `is_finished`, `cancel`, `detach` et `abort` sont fournies. `JoinResultExt` expose `exec_error`, `is_cancelled`, `is_panicked` et `unwrap_or_cancel` sur le résultat, permettant de traiter différemment l'annulation et la panique.

### Minuterie

`TimerWheel` est une roue temporelle à bitmap sur quatre niveaux ; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` et `next_deadline_ns` couvrent l'armement, le désarmement, l'avancement et l'interrogation ; `SLOT_CNT` et `WHEEL_SPAN` sont des constantes de disposition internes au crate, `NS_PER_TICK` est le tick par défaut public, et `NS_PER_TICK_NZ` en est la forme `NonZeroU64` destinée aux constructeurs de tick ; `tick_ns` et `span_ns` rapportent le tick d'exécution et la durée maximale représentable. `WHEEL_SPAN` se compte toujours en ticks (2²⁴ tops), donc `span_ns = WHEEL_SPAN × tick_ns` : par défaut, 1 ms correspond à environ 4,7 heures, 250 µs à environ 70 minutes et 125 µs à environ 35 minutes.

`sleep` et `sleep_until` renvoient un `Sleep` embarquant un `TimerNode`, sans allocation mémoire ; le nœud est initialisé sur place dès le premier sondage, si bien qu'un `Timeout` dont le future interne est déjà prêt et qui n'est jamais sondé se contente d'écrire une description d'échéance sans construire de nœud, et `node` renvoie `None` avant son premier sondage. `timeout` et `timeout_at` renvoient `Timeout<F>`, le dépassement étant signalé par `Elapsed` ; `interval` renvoie `Interval`, et `tick` avance par période en sautant les battements accumulés. `Deadline` accepte un `Instant` (uniquement avec `std`) ou une valeur en nanosecondes. `TimerSlot` est un emplacement de minuteur réutilisable pouvant être soumis sur place et de façon répétée à `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` et `poll_elapsed` ; un réarmement sur la même échéance est une opération vide.

`now_ns`, `now_ms`, `try_now_ns` et `try_now_ms` lisent l'horloge monotone du contexte couramment entré ; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` et `try_set_wall_clock_us` (uniquement avec `std`) lisent et écrivent l'horloge murale Unix calibrée paresseusement.

`register_reclaim`, `try_register_reclaim` et `unregister_reclaim` gèrent un hook de récupération à 1 Hz dans le contexte entré, de période `RECLAIM_INTERVAL_NS` ; `TimerStat { fired, reclaimed }` rapporte le nombre de nœuds déclenchés et de hooks exécutés lors d'une avance. `ReclaimId` enregistre le contexte propriétaire et une clé d'emplacement générationnelle, et est `!Send` ; `ReclaimSlot` gère en RAII, au sein de la structure hôte, un enregistrement idempotent et une désinscription à la destruction. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` et `WakeHookId` gèrent des rappels à faible coût exécutés immédiatement après le retour d'un blocage noyau.

`WeakReclaim<T>` dégrade `Rc<T>` en référence faible avant l'enregistrement ; le battement de réclamation n'allonge pas la durée de vie du propriétaire : chaque battement ne tente la promotion qu'une seule fois, si le propriétaire est libéré, l'opération est un no-op, `is_alive` et `has_reclaim` renvoient tous deux `false`, et la boucle en veille s'immobilise indéfiniment en conséquence. `new` encapsule le propriétaire, `is_alive` vérifie directement sa vivacité.

Une fois l'horloge avancée jusqu'à `u64::MAX`, il n'existe plus de battement suivant : la consultation de l'échéance de récupération renvoie `None`, le déclenchement est traité comme sans échéance, la boucle ne tourne pas à vide avec un délai nul et les hooks ne se réexécutent pas à chaque tour.

### Pool de blocage

Le pool de blocage est entièrement sous la fonctionnalité `std`. `BlockingPool` ne crée son premier thread de travail qu'au premier `spawn` ; un thread inactif au-delà de `idle_timeout` se termine de lui-même.

- `new(cfg)` et `with_wake(cfg, wake)` : créent le pool selon la configuration ; le second est accompagné d'une source de réveil de boucle.
- `spawn` : soumet le clôturant et renvoie `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown` : consulter les compteurs ou fermer le pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }` : la limite par défaut est `DEFAULT_MAX_THREAD` et l'inactivité par défaut `DEFAULT_IDLE_TIMEOUT` ; `WorkerInit` est un hook exécuté une fois par thread de travail avant sa première tâche, sans effet par défaut, que la plateforme peut utiliser pour fixer l'affinité aux cœurs à haute efficacité énergétique ou la QoS en arrière-plan.
- `BlockingHandle` implémente `Future<Output = io::Result<R>>` et offre `is_finished`, `cancel` et `abort` ; le fait de supprimer la poignée annule la tâche.
- `spawn_blocking`, `try_spawn_blocking` et `worker_stack_byte` : soumettent une fermeture au contexte couramment entré, ou calculent le plancher de pile des threads de travail (au moins 8 MiB, en respectant `RUST_MIN_STACK`).

### Réveil inter-cœurs et erreurs

- `WakeDrainQueue` et `WakeReturn` : `WakeDrainQueue` est la boîte de réception de tickets côté thread propriétaire, et `set_remote_wake` installe la source de réveil de la boucle ; `WakeReturn` est la poignée producteur remise au thread distant. Les tickets inter-cœurs sont déposés directement sur le pointeur de boîte de réception de l'enregistrement de tâche, sans passer par aucun registre ni prendre aucun verrou ; la boîte de réception est réutilisée par génération, les tickets dont la génération ne correspond pas sont renvoyés tels quels à l'expéditeur, et reviennent au pool de réutilisation intra-processus à la destruction du contexte.
- `CoreState` et `TaskWakeRef` : `CoreState` encapsule le portail de franchissement d'endormissement inter-threads et exporte les quatre constantes d'état `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` et `CORE_PENDING` ; `TaskWakeRef` est une poignée de réveil directe de 8 octets sans aucune opération atomique, dont la construction, le réveil et la libération sur le thread propriétaire se font tous sans opération atomique.
- `UiWakeBridge` : fusionne les signaux de réveil inter-threads autour de l'`UiWakeAdapter` de la plateforme, et fournit `new`, `adapter`, `is_armed` et `rearm_latch`.
- `BareCoreTlsSlot` et `register_bare_tls_hook` : fournis uniquement sous `not(feature = "std")`, ils permettent aux plateformes bare-metal de publier des emplacements statiques par cœur et des rappels.
- `ExecError` : distingue l'annulation de tâche, la panique de tâche, l'absence d'exécuteur et la fermeture de l'exécuteur ; dans `std`, il est converti en `std::io::Error`, et en mode bare-metal, en `hio_trait::IoError`, le motif spécifique étant codé dans le champ du code système d'origine, de sorte que `JoinResultExt` peut toujours distinguer l'annulation de la panique. `TaskWakeRef` conserve un handle atomique de 8 octets, et `TaskHdr` conserve 56 octets ; les deux sont verrouillés par `assert_size!` au moment de la compilation.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
