# hio_queue

Composants de files d'attente sans verrou et de mémoire partagée inter-processus pour le runtime hio. Il fournit des anneaux bornés, des échanges de capacité 1, des files segmentées non bornées, ainsi que des anneaux et des slabs paginés sur des mappages de mémoire partagée. Le côté réveil offre des drapeaux à trois états, un backoff sensible à la topologie, une attente d'adresse intra-processus, ainsi que des pilotes futex inter-processus et wait-on-address.

La file d'attente elle-même n'emploie que des opérations atomiques ; le parking et le réveil passent par des appels système de la plateforme, et sur les systèmes dépourvus de primitives d'attente d'adresse, on retombe sur une table de buckets de variables de condition intra-processus. Les anneaux, files à simple emplacement et files segmentées intra-processus convergent tous vers l'interface `RawQueue`, de sorte que le sélecteur et la logique d'attente n'ont pas à distinguer les types de files concrets.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Isolation des lignes de cache : `CachePad` aligne sur la taille de ligne de cache de l'architecture cible (128 octets pour x86_64, aarch64, arm64ec, powerpc64), les curseurs du producteur et du consommateur étant placés sur des lignes distinctes afin d'éviter le faux partage.
- Anneaux bornés : les tableaux d'emplacements de `SpscRing`, `MpscRing` et `MpmcRing` sont disposés selon la capacité logique, les numéros de ticket sautent les positions de queue inutilisées à chaque tour, et le producteur ne lit pas le curseur du consommateur sur le chemin rapide. `SpscRing` et `LazySpscRing` prennent en charge le push et le pop par lots, `MpscRing` prend en charge le pop par lots ; `LazySpscRing` n'alloue la mémoire des emplacements qu'après la première écriture.
- Échanges à simple emplacement : `OneSpsc` utilise un unique emplacement et un mot d'état atomique, `OneMpsc` et `OneMpmc` utilisent deux emplacements et des numéros de ticket ; la capacité logique est fixée à 1, le stockage est inline et aucune mémoire du tas n'est allouée.
- Files segmentées : la capacité de `SpscSeg`, `MpscSeg` et `MpmcSeg` n'a pas de plafond, les messages sont organisés par blocs, les blocs entièrement lus passent dans un pool de réserve, et l'alloueur n'est pas appelé de manière répétée en régime stationnaire.

  Chaque emplacement au sein d'un bloc porte un état `WRITE`, `READ` ou `DESTROY` ; le dernier lecteur recycle l'ensemble du bloc.

  Le producteur revendique le numéro de ticket par CAS ; le producteur qui revendique le dernier emplacement disponible du bloc installe le bloc successeur avant d'écrire la valeur, de sorte que le consommateur, en cherchant le bloc successeur, ne passe jamais par un bloc déjà recyclé.

  Le consommateur de `MpscSeg` ne lit que les emplacements publiés ; celui de `MpmcSeg` revendique d'abord le numéro de ticket, puis attend que le producteur correspondant y écrive la valeur.

  Le MPMC non borné dispose en outre de `MpmcShardSeg`, qui partitionne par thread producteur : chaque voie est une file segmentée indépendante, conservant son propre protocole de recyclage complet ; producteurs et consommateurs ne se disputent plus la même ligne de numéros de ticket, et les consommateurs ne scannent que les voies utilisées grâce au bitmap `used`.

  Les voies sont installées à la demande, chacune ne mettant en cache qu'un petit nombre de blocs de réserve ; les voies inutilisées n'allouent aucun bloc de messages.
- Drapeau de réveil : `AwakeFlag` maintient trois états, `IDLE`, `NOTIFIED` et `AWAKE` ; `mark_notified` retourne immédiatement si la cible est déjà réveillée, attend la stabilisation de la revendication si un réveil tiers est encore en cours, et en cas de retrait, re-revondique et déclenche l'appel système ; `reset_to_idle` récupère le réveil qui entrait en compétition avec l'endormissement, évitant ainsi la perte d'un réveil.
- Porte de sommeil unifiée : `SleepGate` regroupe l'état de la porte, le bourrage de ligne de cache et les paires `light_barrier` / `heavy_barrier` en un seul point, pour un usage commun par le sélecteur, le cœur du runtime et la boucle UI. Les états sont `IDLE`, `ARMED`, `PENDING` et `SIGNALED` : après revendication, on s'arrête d'abord sur `PENDING`, ne passe à `SIGNALED` qu'en cas de réveil réussi, et revient à `ARMED` en cas d'échec ; ainsi, celui qui observe une revendication en cours attend qu'elle se stabilise, au lieu de considérer un réveil non acheminé comme déjà notifié. `AwakeFlag` retire le bit `NOTIFIED` en cas d'échec du réveil, de sorte qu'une nouvelle tentative ne soit pas bloquée par la marque de la tentative précédente.
- Échange en une seule fois : `oneshot` publie la valeur et le réveil en un seul `fetch_or`, et le récepteur peut la récupérer en une seule lecture ; le waker asynchrone est stocké en ligne, sans reclonage lors des sondages répétés, et prend en charge le sondage asynchrone, la réception non bloquante, l'annulation côté récepteur et la fermeture basée sur drop.
- Backoff et parking : `Backoff` et `BackoffCfg` avancent selon deux paliers de budget, rotation et cession du CPU ; les valeurs par défaut sont choisies selon l'architecture et le nombre de CPU disponibles, et `set_cfg` permet de surcharger la configuration globale. Le module `park` fournit `wait`, `wait_timeout`, `wake_one` et `wake_all` intra-processus, ainsi que `Doorbell` avec une paire de barrières asymétriques.
- Interface de file brute : `RawQueue` unifie le push, le pop, ainsi que la consultation de la longueur et de la capacité ; `RawSelectQueue` utilise `try_select` pour obtenir un token et `read_token` pour déplacer un élément, les implémentations MPMC réservant l'emplacement à la phase de sélection.
- L'empreinte de disposition de l'en-tête de mémoire partagée est calculée localement par FNV-1a ; les anneaux et slabs partagés n'emploient aucune bibliothèque de hachage ; `ihash` n'est utilisé que pour la mise en cache de la table d'attente des sémaphores nommés sous Windows.
- Attente inter-processus : `OsSharedPark` implémente `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) ; macOS utilise `os_sync_wait_on_address`, Linux utilise `FUTEX_WAIT_BITSET` avec une échéance sur horloge monotone. `ShmParkTable` et `ShmParkCtx` placent la table de comptage des attentes dans le mappage partagé et convertissent les décalages en fonction de l'adresse de base du mappage.
- Anneaux et slabs en mémoire partagée : `ShmSpscRing` et `ShmMpscRing` représentent les pointeurs internes comme des décalages en octets par rapport à l'adresse de base du mappage, ce qui permet de les rattacher à des adresses virtuelles différentes dans des processus différents ; `ShmPagedSlab` fournit des lectures instantanées grâce à des pages fixes, un bitmap et un seqlock générationnel.

## Portes de fonctionnalités

- `default` : active simultanément `std` et `shm`.
- `std` : active par ricochet `hio_trait/std`, `thiserror?/std`, `libc` et, uniquement pour les cibles Windows, `ihash`. Ajoute l'attente d'adresse intra-processus et la sonnette (`park`, `Doorbell`, `OsSharedPark`), l'échange en une seule fois `oneshot`, la conversion de `ShmError` vers `std::io::Error`, ainsi que la détection de la configuration de backoff selon le nombre de CPU ; la table d'attente des sémaphores nommés sous Windows utilise `ihash`.
- `shm` : introduit `thiserror`. Ajoute `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ainsi que `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats` : active `std` par extension. Ajoute des compteurs de backoff et de lectures en vol thread-locaux (`spin_stat::Stats`, `take` et `record_*`), permettant aux outils de mesure d'attribuer les attentes aux threads ; le compteur de sélecteur se trouve dans `hio_chan::spin_stat`. Désactivé par défaut ; une fois activé, chaque étape du backoff ajoute quelques instructions.

Avec `std` désactivé (`--no-default-features`), le crate entier est compilé en `#![no_std]` + `alloc` : les anneaux inter-processus, files à un seul slot, files segmentées, `Backoff`, `AwakeFlag` et `ShmParkTable`/`ShmParkCtx` restent disponibles ; la phase de cession du backoff se réduit à `core::hint::spin_loop()`, et les barrières utilisent des `fence` matériels purs ; `park`, `Doorbell`, `OsSharedPark` et la conversion de `std::io::Error` sont supprimés. Désactiver également `shm` supprime les anneaux mémoire partagée, le slab mémoire partagée, `ShmError` et la dépendance `thiserror` ; l'arborescence de dépendances ne contient alors ni `std`, ni `libc`, ni `windows-sys`.

## Disposition des fichiers

Seuls les modules référencés par un chemin externe conservent `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`) ; les autres modules sont privés, et les éléments publics sont exportés de manière aplanie depuis la racine du crate.

- `src/lib.rs` : déclarations de modules, portes de fonctionnalités et exports publics.
- `src/raw.rs` : traits `RawQueue` et `RawSelectQueue`.
- `src/pad.rs` : wrapper d'alignement sur ligne de cache `CachePad`.
- `src/lap.rs` : calculs de numéros de ticket et mappage de slots pour les anneaux bornés.
- `src/heap.rs` : lotissement du réclamation de la pile sous glibc pour éviter que chaque libération ne déclenche un `malloc_trim`.
- `src/shm_util.rs` : utilitaires d'alignement, calcul de disposition et vérification des limites pour la zone partagée.
- `src/spsc_ring.rs` : anneau SPSC borné et variante à allocation paresseuse.
- `src/mpsc_ring.rs` : anneau MPSC borné.
- `src/mpmc_ring.rs` : anneau MPMC borné.
- `src/turn_ring.rs` : anneau de numéros de ticket partagé entre `MpscRing` et `MpmcRing`, type interne, non exporté.
- `src/seg_spare.rs` : pool de blocs de secours `SparePool` et protocole de blocs `SpareBlock` pour les files segmentées, type interne.
- `src/one.rs` : files SPSC, MPSC et MPMC de capacité 1.
- `src/seg_spsc.rs` : file segmentée SPSC non bornée.
- `src/seg_mpsc.rs` : file segmentée MPSC non bornée, chaîne de tickets unique, FIFO global inter-producteurs.
- `src/seg_shard.rs` : mécanisme de voies partagé entre les files MPSC et MPMC sharded : cache de voies par thread, table d'installation paresseuse, course à la première installation, réclamation des blocs de secours, balayage de bitmap et destruction (fonctionnalité `std`).
- `src/seg_mpsc_shard.rs` : variante sharded par thread producteur pour MPSC non borné, une `MpscSeg` indépendante par voie, FIFO intra-thread, non ordonné inter-threads (fonctionnalité `std`).
- `src/seg_mpmc.rs` : file segmentée MPMC non bornée, chaîne de tickets unique, FIFO global inter-producteurs.
- `src/seg_mpmc_shard.rs` : variante sharded par thread producteur pour MPMC non borné, une `MpmcSeg` indépendante par voie, le consommateur balaye toutes les voies ; FIFO intra-thread, non ordonné inter-threads (fonctionnalité `std`).
- `src/awake.rs` : drapeau de réveil à trois états.
- `src/sleep_gate.rs` : porte de sommeil `SleepGate`, avec l'état de réclamation en cours `PENDING`.
- `src/oneshot.rs` : transfert de valeur unique à usage unique `OneshotTx`, `OneshotRx` et `oneshot` (fonctionnalité `std`).
- `src/backoff.rs` : backoff par spin et cession.
- `src/park.rs` : attente d'adresse intra-processus, réveil et portillon (fonctionnalité `std`).
- `src/barrier.rs` : barrières mémoire à la frontière de réveil, réparties en quatre groupes.
  - Paires asymétriques : `light_barrier`, `heavy_barrier`, `light_barrier_free`. Sur Linux, avec `membarrier` expédié enregistré, la voie chaude comporte zéro barrière matérielle ; Windows utilise `compiler_fence` et `FlushProcessWriteBuffers` sur la voie froide ; `light_barrier_free` informe si la moitié légère locale est exempte de barrière matérielle, permettant à l'appelant de choisir entre les deux protocoles.
  - SC symétrique : `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Utilitaires de sondage post-RMW : `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Barrière d'immobilisation : `park_fence`.
- `src/park_shared.rs` : pilote `SharedPark` inter-processus (fonctionnalité `std`) et table d'attente partagée sans `std`.
- `src/shm_ring.rs` : anneaux SPSC et MPSC en mémoire partagée (fonctionnalité `shm`).
- `src/shm_slab.rs` : slab paginé en mémoire partagée (fonctionnalité `shm`).
- `src/spin_stat.rs` : compteurs de backoff et de lectures en vol thread-locaux (fonctionnalité `spin-stats`).
- `src/error.rs` : `ShmError` (fonctionnalité `shm`).

## Utilisation et interface

Les files circulaires, à emplacement unique et segmentées au sein d'un même processus implémentent toutes `hio_queue::RawQueue`. Les méthodes d'ajout et de retrait sont `unsafe` : l'appelant doit garantir que chaque file d'attente ne compte que le nombre autorisé de producteurs et de consommateurs (SPSC : un producteur et un consommateur, MPSC : plusieurs producteurs et un consommateur, MPMC : nombre arbitraire). `len`, `cap`, `is_empty` et `is_full` sont des curseurs en lecture seule, partageables en toute sécurité. Les marqueurs `MultiProducer` et `MultiConsumer` indiquent qu'une file d'attente autorise plusieurs producteurs ou consommateurs ; les canaux de haut niveau s'en servent pour limiter le clonage des descripteurs de pointes. `LazySpscRing` implémente uniquement `RawQueue` ; les autres files circulaires bornées, à emplacement unique et segmentées implémentent également `RawSelectQueue`, afin de permettre au sélecteur d'effectuer une récupération en deux phases.

### Files circulaires bornées

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SÉCURITÉ : cet exemple dispose d'un unique producteur et d'un unique consommateur.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

La version complète et exécutable se trouve dans `examples/queue_basic.rs` (elle illustre également le transfert à emplacement unique et les files segmentées).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` et `MpmcRing::new(cap)` créent des files d'attente dont la capacité logique est `cap`.

`SpscRing` et `LazySpscRing` proposent `unsafe push_batch` et `unsafe pop_batch` ; `MpscRing` propose `unsafe pop_batch` (l'appelant doit être l'unique consommateur). Pour SPSC, `unsafe pop_batch_mapped` avance le curseur du consommateur même si la fermeture de mappage lève une panique ; les emplacements déjà extraits ne seront pas relus. La fermeture de mappage ne doit pas rappeler la même file circulaire. `LazySpscRing` n'alloue pas le tableau d'emplacements avant la première écriture ; `is_allocated` indique cet état.

`MpscRing` et `MpmcRing` partagent une file circulaire interne de numéros de ticket, `TurnRing`, qui localise les emplacements par ticket. Elles utilisent des tampons `Release` pour publier les éléments, accompagnés de barrières asymétriques (barrière légère pour les producteurs, barrière lourde pour les consommateurs en attente), compatibles avec la détection de files vides par le sélecteur. Le côté consommateur de `MpscRing` n'écrit que dans son propre mot de cache, sans effectuer de CAS.

### Transfert à emplacement unique et files segmentées

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SÉCURITÉ : cet exemple dispose d'un unique producteur et d'un unique consommateur.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` et `OneMpmc::new()` n'acceptent aucune capacité : leur capacité logique est fixée à 1, et leur état ainsi que leurs emplacements sont intégrés directement dans la structure.

`SpscSeg::new()`, `MpscSeg::new()` et `MpmcSeg::new()` créent des files d'attente non bornées. `push` ne renvoie pas d'erreur, mais est `unsafe` : l'appelant doit être l'unique producteur ; `try_pop` exige de même un consommateur unique. `trim_spare` libère les blocs du pool de secours et renvoie leur nombre.

### Réveil, backoff et mise en veille

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Émetteur : renvoie true si la cible est déjà réveillée, sans appel système ; si le réveil en cours n'est pas encore consolidé, lance soi-même l'appel système
let already_awake = flag.mark_notified();
// Boucle de la cible : publie IDLE et renvoie s'il existe un réveil concurrent
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

La version complète et exécutable se trouve dans `examples/wake_backoff.rs`.

`new` pour `AwakeFlag` renvoie l'état `AWAKE` ; `set_awake` efface les notifications en attente, tandis que `reset_to_idle` publie `IDLE` avant la mise en veille. `mark_notified` enregistre le réveil et indique si un appel système est nécessaire : si la cible est réveillée, renvoie true ; s'il ne reste que le bit `NOTIFIED`, cela signifie que l'appel d'un autre émetteur est encore en cours — on effectue alors une rotation bornée pour lui laisser se consolider ; si la cible passe à `AWAKE`, le réveil est considéré comme livré ; si la revendication est annulée, on la reprend et on renvoie false, l'appelant devant lancer l'appel système.

`BackoffCfg::new(spin_limit, yield_limit)` définit le budget ; `Backoff::new` utilise la configuration globale actuelle, `with_cfg` utilise une configuration explicite, `with_profile` reçoit un `HardwareProfile` pour en déduire les profondeurs de rotation et de cession, et `for_selector_wait` est destiné à l'attente bloquante du sélecteur. `spin`, `snooze` et `yield_now` font avancer la séquence ; `is_done` indique l'épuisement du budget, et `reset` la réinitialise. `set_cfg` remplace la configuration au niveau du processus, tandis qu'`active_cfg` renvoie la configuration actuellement appliquée.

Les fonctions `wait`, `wait_timeout`, `wake_one` et `wake_all` du module `hio_queue::park` opèrent sur un `AtomicU32`. `Doorbell` fournit `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` et `park_until`.

### Interface des files d'attente brutes

`RawQueue` définit `Item` et `IS_BOUNDED`, et propose les méthodes suivantes :

- `unsafe try_push_ptr` : déplace un élément depuis un pointeur ; en cas de succès, la propriété est transférée à la file d'attente.
- `unsafe try_push` et `unsafe try_push_one` : ajoutent un élément par valeur et renvoient la valeur d'origine en cas d'échec ; l'appelant doit être un producteur autorisé pour cette file d'attente. `try_push_one` n'effectue qu'une seule vérification : en cas de file circulaire pleine, elle échoue immédiatement sans exécuter la rotation de tolérance pour les émetteurs bloquants, ce qui permet aux envois asynchrones et à `try_send` de gérer eux-mêmes leur budget de réessais.
- `unsafe try_pop` et `unsafe try_pop_final` : retirent un élément ; l'appelant doit être un consommateur autorisé pour cette file d'attente. Cette dernière version est destinée à être réexaminée par les chemins d'attente et de sélection.
- `len`, `cap`, `is_empty` et `is_full` interrogent la longueur et la capacité ; pour les files d'attente non bornées, `cap` renvoie `None`.

`RawSelectQueue` ajoute `Token` et `CLAIM_ON_SELECT`, et propose :

- `unsafe try_select` : tente de sélectionner le prochain élément lisible et renvoie un token ; si `CLAIM_ON_SELECT` est true, elle occupe également l'emplacement.
- `unsafe read_token` : retire l'élément correspondant au token.
- `unsafe drop_token` : rejette les tokens de réservation non lus ; doit être appelé lorsque `CLAIM_ON_SELECT` est à true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` et `MpmcShardSeg` ont `CLAIM_ON_SELECT` à true ; les autres implémentations l'ont à false.

`CachePad<T>` aligne les valeurs sur des lignes de cache ; il est construit via `CachePad::new`, et ses champs publics transportent directement les valeurs internes.

### Attente inter-processus

`OsSharedPark` implémente `wait_u32`, `wake_one` et `wake_all` de `hio_trait::SharedPark`. Sur macOS, il résout `os_sync_wait_on_address` via `dlsym` ; sur Linux, il utilise `FUTEX_WAIT_BITSET` avec une échéance tirée de l'horloge monotone ; Miri utilise une table intra-processus. Les autres systèmes renvoient `Unsupported`. La table intra-processus répartit les entrées dans des buckets par hachage d'adresse ; `wake_one` réveille l'ensemble du bucket, et les autres entités en attente du même bucket revérifient leurs propres valeurs avant de se remettre en attente. Les adresses en conflit ne perdent pas leurs réveils.

`ShmParkTable<BUCKET>` est une table de comptage des attentes située en tête de la zone partagée ; elle contient `magic`, `region_hash` et `wait_cnt_li`, et son initialisation est effectuée par `init_in_place(region_hash)`. Pour chaque bucket, l'époque tournante est placée dans les 16 bits supérieurs et le nombre d'attentes de l'époque actuelle dans les 16 bits inférieurs. Sur Windows, l'attente inter-processus alterne entre 16 sémaphores nommés selon `epoch & 15` ; les adresses différentes au sein d'un même bucket ne se volent pas mutuellement leurs réveils.

`ShmParkCtx::new(table, base_addr)` lie la table d'attente à l'adresse de base du mappage du processus courant ; `rel_offset` convertit les adresses atomiques en décalages relatifs au mappage. Sous Windows, ce contexte détient les descripteurs des sémaphores nommés ouverts pour l'attente inter-processus et les ferme tous via `CloseHandle` lors de sa destruction ; il n'y a plus de cache permanent au niveau du processus.

### Anneau de mémoire partagée et structures de pagination

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

La version complète et exécutable se trouve dans `examples/shm_ring.rs`.

L'adresse de base de la zone partagée de `ShmSpscRing` et `ShmMpscRing` doit être alignée sur au moins 128 octets ; `ShmRingHdr`, `ShmProducerLine` et `ShmConsumerLine` se trouvent respectivement aux décalages 0, 128 et 256. Le type des éléments des deux anneaux doit implémenter `Copy` ; `ShmPagedSlab` exige `ShmPlain`, c'est-à-dire un type `Copy` sans padding ni pointeur, valide pour tout motif de bits ; les scalaires et les tableaux sont déjà pris en charge. `usize` et `isize` sont utilisés avec la même largeur de mot des deux côtés ; pour le partage entre architectures, il faut recourir à des types de largeur fixe.

Les structures personnalisées annotées avec `#[repr(C)]` peuvent être implémentées manuellement à condition que leurs champs ne comportent aucun padding :

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY : les champs sont disposés de manière compacte, sans padding, et tous les motifs de bits des entiers sont valides.
unsafe impl ShmPlain for Row {}
```

Construction et attachement :

- `required_byte_len(cap)` renvoie la taille exacte en octets.
- `init_in_slice` initialise dans un slice modifiable.
- `unsafe init_raw` initialise à partir d'un pointeur brut de mappage.
- `unsafe attach_raw` et `unsafe attach_shm` effectuent l'attachement sur un mappage déjà initialisé ; `attach_shm` reçoit un `hio_trait::ShmRegion`.

`ShmSpscRing` fournit `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` et `cap`. `ShmMpscRing` fournit `try_push`, `try_pop`, `len`, `is_empty` et `cap`.

L'anneau SPSC isole les états du producteur et du consommateur, ce qui convient à une utilisation d'un anneau par PID de processus de travail. L'anneau MPSC suppose que les producteurs se font mutuellement confiance : si un producteur plante après avoir réservé `tail` mais avant d'avoir publié `slot.turn`, le consommateur restera bloqué sur cet emplacement inachevé.

`ShmPagedSlab<T: ShmPlain>` alloue des emplacements dans une zone pré-mappée de taille fixe et fournit `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` et `for_each_live`.

Si la closure de `update` panique, l'emplacement est rétabli à son état `TAG_LIVE` antérieur à la mise à jour ; la charge utile n'est pas modifiée et l'ancien descripteur reste valide. Les emplacements déjà alloués font également réparer les bits du bitmap effacés par erreur par un `free` retardé.

Si l'émetteur plante au milieu d'un `alloc` ou d'un `update`, l'emplacement reste définitivement en cours d'écriture : `free`, `update` et `try_read_snapshot` échouent tous sur cet emplacement, qui ne sera plus jamais alloué. Les limites de plantage du côté de l'anneau sont décrites dans la documentation du module `src/shm_ring.rs` ; celle du côté du slab correspond à ce point.

Les états des emplacements sont marqués par `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` et `TAG_RETIRED` ; après avoir atteint `SHM_GEN_MAX`, ils sont définitivement retirés. `ShmHandle` regroupe le numéro de page, le numéro d'emplacement et l'époque, et fournit `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` et `from_u64`.

`ShmError` inclut `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` et `SlabFull`. `ShmSlabHdr` est la structure exportée de l'en-tête du slab ; les structures des emplacements ne sont pas exportées.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
