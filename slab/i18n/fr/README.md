[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

La couche de base à faible consommation de mémoire du runtime hio fournit trois structures pour une boucle d'événements monocœur : une liste d'attente intrusive, des fentes en cours à gestion paginée, et une table mettant en cache l'état de préparation des descripteurs.

Les appels système à complétion détiennent le tampon et la structure de plateforme jusqu'à leur retour, mais la tâche peut être annulée en amont ; le planificateur doit également vider les réveilleurs dans l'ordre FIFO, et conserver côté utilisateur les événements de front que le noyau signale une seule fois. Les trois structures appartiennent à un seul cœur et ne sont pas partagées entre threads.

## Caractéristiques principales

- Liste d'attente intrusive : `LinkNode` occupe 16 octets, localisé par des pointeurs avant/arrière et un décalage fixe ; la liste ne détient pas les éléments, `DrainGuard` utilise une sentinelle pour un drainage FIFO réentrant, et le rappel peut continuer à enqueuer après la sentinelle.
- Fentes en cours : `InFlightSlot` fait exactement 64 octets, `SlotCtx` est à l'offset 0, et la structure de surcharge plateforme peut remettre directement l'adresse de la fente au noyau.
- Chargement orphelin : lors d'une annulation, une charge de taille ≤ 24 octets et d'alignement ≤ 8 octets est stockée en ligne, les autres étant boxées ; les deux ne sont libérées qu'à l'arrivée de la complétion, et la destruction reste sur le cœur propriétaire.
- Planche paginée : chaque page fait 4 Ko et contient 64 fentes ; deux bitmaps `u64` utilisent chacun un `trailing_zeros` pour trouver une page et une fente libres.
- Récupération adaptative : `PagedSlab::reclaim_idle` estime le nombre de fentes actives avec une EWMA entière, et libère seulement les pages dont le masque est entièrement plein.
- Protection ABA : le maximum des générations des pages recyclées élève de façon monotone `gen_floor` ; une nouvelle page démarre à une génération plus haute, de sorte qu'une complétion tardive n'atteint pas une fente réutilisée.
- Cache prêt : `ReadySlot` ne dépasse pas 48 octets, il conserve `ReadyMask`, le nombre d'octets lisibles et les réveilleurs des côtés lecture/écriture ; la récupération de segment exige aussi que les fentes soient entièrement libres.
- Détermination de survie par une seule comparaison : la fente place la génération telle quelle dans les 32 bits bas d'un mot de 64 bits, le bit le plus haut étant réservé au marquage libre ; les clés supérieures à `GEN_MAX` sont refusées en amont, et une seule comparaison suffit pour décider de la survie ; les fentes libres, les fentes retirées et les entrées de catalogue vides ne correspondent à aucune clé, donc les événements tardifs et les clés forgées ne peuvent pas entrer.
- Cache de fente récente : la fente récemment délivrée ou libérée, avec son adresse et sa clé, reste dans la table ; son enregistrement et son désenregistrement n'accèdent ni au catalogue ni au bitmap ; lors de la fermeture d'une connexion, la ligne de cache préchauffée lors de l'acceptation de cette connexion est exactement celle qui est touchée.
- Aucune dépendance externe : seules la bibliothèque standard et les assertions de disposition de `hio_trait` sont utilisées, sans introduction de verrous, d'atomes ou de types partagés entre cœurs.
- Disposition à la compilation : les structures critiques sont figées en taille et alignement par `assert_size!` et `assert_align!`.

## Disposition des fichiers

- `src/lib.rs` : exports des modules ; les types publics sont tous importés depuis la racine du crate.
- `src/list.rs` : `LinkNode`, `IntrusiveList` et `DrainGuard`.
- `src/slot.rs` : `InFlightSlot` de 64 octets, clé de génération et contexte de charge orphelin.
- `src/paged.rs` : pages de 4 Ko, bitmaps à deux niveaux et récupération au niveau des pages.
- `src/ready.rs` : fentes prêts d'au plus 48 octets, catalogue de segments et cache prêt.
- `examples/slab_basic.rs` : démonstration complète et exécutable.

## Utilisation et interface

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Voir la démonstration complète dans [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interface

### Liste intrusive

`LinkTarget` indique le décalage d'octets `NODE_OFFSET` du `LinkNode` intégré ; une fois qu'une valeur est insérée dans la liste, son adresse doit rester fixe, ce que la démonstration obtient avec `Box` et une épingle.

`IntrusiveList<T>` ne possède pas les éléments, elle réécrit seulement les pointeurs de nœuds.

- `new` / `is_empty` : création d'une liste vide et test de vide.
- `push_back` / `push_front` : insertion en queue ou en tête ; l'appelant garantit que la cible est fixe et n'est pas liée à une autre liste.
- `peek_front` / `peek_back` : lecture de la cible en tête ou en queue sans détacher.
- `pop_front` / `pop_back` : détachement et retour de la cible.
- `remove` : détachement en temps constant de la cible spécifiée ; retourne `false` si elle n'est pas dans la liste.
- `detach_all` : prend toute la liste en temps constant, la liste originale est vidée.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel` : la sentinelle marque en queue la limite de cette passe de drainage ; seuls les éléments avant la sentinelle sont dépouillés.

`DrainGuard::new` place une sentinelle en queue ; `pop_next` renvoie successivement les éléments avant la sentinelle ; le garde détruit retire la sentinelle. Pendant le drainage, le rappel ne peut que `push_back` ou `remove`, les nouveaux éléments tombent après la sentinelle et n'étendent pas cette passe.

### Fentes en cours

`SlotState` est `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` et `OrphanNotif`.

`InFlightSlot` est fixe à 64 octets ; l'état et le marquage orphelin sont condensés dans un même octet.

- `new` : création d'une fente libre avec la génération spécifiée.
- `arm` : la fente passe de libre à `Submitted`, enregistrant le type d'opération et les marques auxiliaires.
- `register_waker` / `complete` / `complete_notif` : enregistrement du réveil, application de la complétion ; une opération en deux phases entre d'abord dans `PendingNotif`, et le réveil n'a lieu qu'à la complétion de la seconde phase.
- `take_result` : après complétion, extrait le code de résultat et le drapeau de complétion.
- `abandon` : lors de l'abandon de la tâche, cède la charge ; les charges de taille ≤ 24 octets et d'alignement ≤ 8 octets sont stockées en ligne, les autres sont boxées ; la destruction n'a lieu qu'à l'arrivée de la complétion ; retourne `true` si la fente peut être libérée immédiatement.
- `abandon_keep_ctx` : lorsque le noyau détient encore la structure de surcharge de contexte, ne modifie que l'état et n'écrit pas la charge.
- `reset_free` : nettoie la fente et fait avancer la génération ; lorsque la génération est épuisée, signale qu'elle n'est pas recyclable.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen` : lecture de l'état, des marques et de la génération.
- `ctx_raw_ptr` / `raw_ctx_ptr` : obtention de l'adresse brute du contexte ; `gen_raw` / `is_free_raw` lisent la génération et l'état libre sans former de référence.

`SlotCtx` est une union de 32 octets, son offset 0 coïncide avec l'adresse de la fente.

- `empty` / `is_inline` : création d'un contexte vide, détermination de la possibilité de stocker la charge en ligne.
- `raw_ptr` : vue brute de 32 octets remise à la plateforme.
- `store_orphan` / `drop_orphan` : écrit la charge orphelin et installe la destruction, ou la libère sur le cœur propriétaire.

`SlotKey` se compose de `idx` et `r#gen` ; `encode` / `decode` convertissent entre un mot de 64 bits et la clé. `CompleteAction` est `None`, `Wake` ou `ReleaseSlot`.

### Planche paginée

`PagedSlab` gère 64 fentes en cours par pages de 4 Ko ; `SLOT_PER_PAGE` est le nombre de fentes par page ; `Page` est le type de disposition de page, avec une assertion à la compilation de 4096 octets et un alignement de 4096.

- `new` / `with_min_keep_page` : création de la table, et définition du nombre minimum de pages à conserver.
- `alloc` / `free` : allocation d'une fente chargée et retour de la clé, ou libération par clé ; une fente dont la génération est épuisée est retirée et ne retourne pas au bitmap des fentes libres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut` : obtention par clé d'un pointeur brut, d'une vue partagée ou d'une vue exclusive ; une clé expirée retourne `None`.
- `reclaim_idle` : reçoit une horloge monotone en nanosecondes, libère les pages entièrement vides selon un objectif EWMA et retourne le nombre de pages.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor` : nombre de fentes actives, nombre de pages actives, octets occupés et point de départ de génération pour les nouvelles pages.

### Table prête

`ReadyTable` conserve l'état des descripteurs par segments de 64 fentes ; `READY_PER_SEG` est le nombre de fentes par segment.

- `new` / `with_min_keep_seg` : création de la table, et définition du nombre minimum de segments à conserver.
- `register` / `unregister` : enregistrement d'un descripteur avec retour de `ReadyKey`, ou désenregistrement par clé avec avancement de la génération ; la fente récemment libérée est délivrée en priorité, les autres prennent la fente libre la plus basse.
- `mark_ready` : fusionne les bits de préparation et l'indicateur de nombre d'octets lisibles, et retourne les réveilleurs réveillés des côtés lecture et écriture.
- `take_rd_hint` / `peek_rd_hint` : récupère ou lit l'indicateur de nombre d'octets lisibles ; une clé expirée retourne `None`.
- `poll_read` / `poll_write` : si déjà prêt, retourne le masque en cache ; sinon, enregistre le réveil actuel et retourne `Pending` ; une clé expirée retourne `Ready(None)`.
- `clear_ready` : retire le bit de préparation spécifié ; lorsque le bit de lecture est clairé, l'indicateur d'octets est également discardé.
- `reclaim_idle` : libère les segments entièrement vides et retourne le nombre de segments ; les segments contenant des fentes retirées sont conservés.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor` : pointeur brut et statistiques d'activité.

`ReadyMask` est un ensemble fermé de 4 bits (stocké en `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` et `ERR` sont des bits fixes ; `from_raw` discarde les bits inconnus ; `raw`, `is_empty`, `has`, `has_any`, `union` et `without` fournissent des opérations bit à bit ; `BitOr`, `BitOrAssign` et `BitAnd` sont également implémentés.

`ReadyKey` se compose de `idx` et `r#gen` ; `encode` / `decode` convertissent entre un mot de 64 bits et la clé. La génération ne dépasse pas `GEN_MAX` (2³¹ − 1) ; une fente ayant atteint la limite est retirée et n'est plus délivrée. `ReadySlot` fournit `new`, `r#gen`, `rd_hint` et `ready_mask`.
