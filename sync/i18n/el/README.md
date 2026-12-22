[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Μονόπυροι συνταχτικοί αρχαίοι του hio, καλύπτουν αμοιβαίους αποκλεισμούς, κλειδιά ανάγνωσης-γράφησης, σημάλα, ειδοποιήσεις και δύο τύπους καναλιών.

Στο runtime, κάθε νήμα ΛΣ αποκλειστικά αφιερώνει έναν πυρήνα εκτέλεσης· οι αρχαίοι δεν μοιράζονται ποτέ μεταξύ νημάτων, οπότε ολόκληρη η κατάσταση διαχειρίζεται από απλά κελιά και στον θερμό δρόμο δεν υπάρχουν ατομικές εντολές. Οι αναμονείς στους αμοιβαίους αποκλεισμούς, τα κλειδιά ανάγνωσης-γράφησης, τα σημάλα, τις ειδοποιήσεις και τα κανάλια πολλαπλών παραγωγών τοποθετούν κόμβους στο σωστό του κλητή και τους ενσωματώνουν σε αναδυόμενες λίστες· η αναστολή, η αφύπνιση και η ακύρωση δεν επιλέγουν μνήμη. Τα μονοτιμικά κανάλια επιλέγουν μόνο ένα κοινό `Rc` για την κατάσταση. Κατά την απελευθέρωση πόρων, η κυριότητα παραδίδεται απευθείας στην αρχή της ουράς, χωρίς θύελλα δειλών και χωρίς απώλεια αφύπνισης.

## Βασικά σημεία σχεδιασμού

- Ασφάλεια ακύρωσης: κατά το `select` ή την απορρίψη της αναμονής Future μετά από χρονισμό, ο κόμβος αφαιρείται ακριβώς από τη λίστα· ο αναμονεύς που έχει λάβει κυριότητα επιστρέφει τον πόρο και συνεχίζει να αφυπνίζει τους επόμενους αναμονείς.
- Προτεραιότητα γράφοντα: μόλις η ουρά του κλειδιού ανάγνωσης-γράφησης γίνει μη κενή, οι νέοι αναγνώστες δεν διατάσσονται πριν, αποφεύγοντας η συνεχής ροή αναγνώσεων να λιποψυχάσει τον γράφοντα.
- Μερική εκπλήρωση: μία απελευθέρωση σήμαλου μπορεί πρώτα να ικανοποιήσει μερικό αίτημα του αναμονέα στην αρχή της ουράς, αφήνοντας τα υπόλοιπα άδεια για τον επόμενο γύρο· ούτε η σειρά ούτε τα άδεια δεν χάνονται.
- Εκκαθαρτικό φερέγγυο: τα κανάλια πολλαπλών παραγωγών/μονού καταναλωτή επιλέγουν μνήμη μόνο στην πρώτη αποστολή, αυξάνονται ανά ανάγκη μέχρι τον ζητηθέντα όγκο και συστέλλονται αυτόματα μετά από μακροχρόνια χαμηλή πληρότητα.

## Δομή αρχείων

| Αρχείο                  | Περιεχόμενο                                                                             |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Επισκόπηση επιπέδου πακέτου, δημόσιες εξαγωγές και κοινός κόμβος αναμονής.              |
| `src/error.rs`          | Τύποι σφαλμάτων κλειδώματος, άδειας και καναλιών.                                       |
| `src/mutex.rs`          | Αμοιβαίος αποκλεισμός, φύλακας αμοιβαίου αποκλεισμού και Future αναμονής.               |
| `src/rwlock.rs`         | Κλείδιο ανάγνωσης-γράφησης, φύλακας ανάγνωσης, φύλακας γραφής και δύο Futures αναμονής. |
| `src/sem.rs`            | Μετρητής σημάλου, μίσθωση άδειας και Future αναμονής.                                   |
| `src/notify.rs`         | Μονοσήμαντη και ραδιοφωνική ειδοποίηση.                                                 |
| `src/oneshot.rs`        | Κανάλι μονοτιμίας.                                                                      |
| `src/mpsc.rs`           | Περιορισμένο κανάλι πολλαπλών παραγωγών/μονού καταναλωτή.                               |
| `examples/sync_core.rs` | Demo εκτέλεσης και των έξι αρχαίων σε μονόπυρο πλαίσιο.                                 |

## Χρήση και διεπαφή

```rust
//! Runs cooperative tasks on one core context and exercises every primitive:
//! mutex, reader/writer lock, semaphore, notify, one-shot and mpsc.

use std::{cell::Cell, rc::Rc};

use hio_exec::{CoreContext, spawn_local, yield_now};
use hio_sync::{Mutex, Notify, RwLock, Semaphore, mpsc, oneshot};

fn main() {
  let ctx = CoreContext::new();
  let _guard = ctx.enter();

  // Mutex: four tasks add one while holding the lock across a yield.
  let counter = Rc::new(Mutex::new(0_u32));
  for _ in 0..4 {
    let counter = Rc::clone(&counter);
    spawn_local(async move {
      let mut val = counter.lock().await;
      let seen = *val;
      // The guard stays held, so the next task observes the updated value.
      yield_now().await;
      *val = seen + 1;
    })
    .detach();
  }

  // RwLock: three readers share a lease while a writer waits for the last one.
  let rw = Rc::new(RwLock::new(5_u32));
  let live_reader = Rc::new(Cell::new(0_u32));
  let peak_reader = Rc::new(Cell::new(0_u32));
  let read_sum = Rc::new(Cell::new(0_u32));
  for _ in 0..3 {
    let rw = Rc::clone(&rw);
    let live = Rc::clone(&live_reader);
    let peak = Rc::clone(&peak_reader);
    let sum = Rc::clone(&read_sum);
    spawn_local(async move {
      let read = rw.read().await;
      live.set(live.get() + 1);
      peak.set(peak.get().max(live.get()));
      yield_now().await;
      sum.set(sum.get() + *read);
      live.set(live.get() - 1);
    })
    .detach();
  }
  {
    let rw = Rc::clone(&rw);
    spawn_local(async move {
      let mut write = rw.write().await;
      *write += 10;
      yield_now().await;
      *write += 1;
    })
    .detach();
  }

  // Semaphore: a batch request is filled partially, then completely.
  let sem = Rc::new(Semaphore::new(0));
  let sem_held = Rc::new(Cell::new(0_usize));
  let sem_left = Rc::new(Cell::new(0_usize));
  {
    let sem = Rc::clone(&sem);
    let held = Rc::clone(&sem_held);
    let left = Rc::clone(&sem_left);
    spawn_local(async move {
      let mut permit = sem.acquire(3).await.expect("the semaphore stays open");
      held.set(permit.cnt());
      let one = permit
        .split(1)
        .expect("the lease holds at least one permit");
      // The split lease returns its permit as soon as it drops.
      drop(one);
      held.set(permit.cnt());
      drop(permit);
      left.set(sem.available_permit());
    })
    .detach();
  }
  {
    let sem = Rc::clone(&sem);
    spawn_local(async move {
      yield_now().await;
      // Two permits only fill part of the queued request.
      sem.add_permit(2);
      yield_now().await;
      // Two more complete it and leave one spare.
      sem.add_permit(2);
    })
    .detach();
  }

  // Notify: a stored one-shot permit plus one broadcast wake every waiter.
  let notify = Rc::new(Notify::new());
  let notify_cnt = Rc::new(Cell::new(0_u32));
  notify.notify_one();
  for _ in 0..3 {
    let notify = Rc::clone(&notify);
    let cnt = Rc::clone(&notify_cnt);
    spawn_local(async move {
      notify.notified().await;
      cnt.set(cnt.get() + 1);
    })
    .detach();
  }
  {
    let notify = Rc::clone(&notify);
    spawn_local(async move {
      yield_now().await;
      notify.notify_waiter_li();
    })
    .detach();
  }

  // Oneshot: a request and a reply travel over two single-value channels.
  let (req_tx, req_rx) = oneshot::channel::<u32>();
  let (rsp_tx, rsp_rx) = oneshot::channel::<u32>();
  let answer = Rc::new(Cell::new(0_u32));
  {
    let answer = Rc::clone(&answer);
    spawn_local(async move {
      req_tx.send(21).expect("the worker is waiting");
      answer.set(rsp_rx.await.expect("the worker replies"));
    })
    .detach();
  }
  spawn_local(async move {
    let req = req_rx.await.expect("the request arrives");
    rsp_tx.send(req * 2).expect("the caller waits");
  })
  .detach();

  // mpsc: two senders block on a channel of two slots while one receiver
  // drains in batches.
  let (tx, mut rx) = mpsc::channel::<u32>(2);
  let recv_cnt = Rc::new(Cell::new(0_usize));
  let batch_cnt = Rc::new(Cell::new(0_usize));
  let mpsc_cap = Rc::new(Cell::new(0_usize));
  {
    let tx = tx.clone();
    spawn_local(async move {
      for val in 0..4 {
        tx.send(val).await.expect("the receiver stays open");
      }
    })
    .detach();
  }
  spawn_local(async move {
    for val in 4..8 {
      tx.send(val).await.expect("the receiver stays open");
    }
  })
  .detach();
  {
    let cnt = Rc::clone(&recv_cnt);
    let batch_n = Rc::clone(&batch_cnt);
    let cap = Rc::clone(&mpsc_cap);
    spawn_local(async move {
      let mut out = Vec::new();
      loop {
        let n = rx.recv_many(&mut out, 3).await;
        if n == 0 {
          break;
        }
        batch_n.set(batch_n.get() + 1);
      }
      cnt.set(out.len());
      cap.set(rx.max_capacity());
    })
    .detach();
  }

  ctx.drive_until_idle();

  println!(
    "sync: mutex {}, read sum {}, reader peak {}, rw {}, sem held {}, sem left {}, notify {}, oneshot {}, mpsc {} in {} batch, mpsc cap {}",
    *counter.try_lock().expect("the mutex is free"),
    read_sum.get(),
    peak_reader.get(),
    *rw.try_read().expect("the rwlock is free"),
    sem_held.get(),
    sem_left.get(),
    notify_cnt.get(),
    answer.get(),
    recv_cnt.get(),
    batch_cnt.get(),
    mpsc_cap.get(),
  );
}
```

Η demo εκτελείται σε καθορισμένο μονόπυρο, η έξοδος είναι `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Διεπαφή

### Αμοιβαίος αποκλεισμός

Το `Mutex<T>` παρέχει `new`, `try_lock`, `lock`, `is_locked`, `get_mut` και `into_inner`. Η `lock` επιστρέφει `MutexLockFut`, οι αναμονείς διατάσσονται σε σειρά FIFO. Το `MutexGuard` υλοποιεί `Deref` και `DerefMut`, κατά την εκδέσμευση παραδίδει το κλείδιο στην αρχή της ουράς. Το `Mutex` υλοποιεί επίσης `Default`, `From<T>` και `Debug`.

### Κλείδιο ανάγνωσης-γράφησης

Το `RwLock<T>` παρέχει `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` και `into_inner`. Τα `RwLockReadFut` και `RwLockWriteFut` παράγουν αντίστοιχα `RwLockReadGuard` και `RwLockWriteGuard`. Όταν η ουρά δεν είναι κενή, οι νέοι αναγνώστες δεν διατάσσονται πριν. Κατά την απελευθέρωση του γραφικού κλειδιού, απελευθερώνονται ταυτόχρονα οι συνεχόμενοι αναγνώστες στην αρχή της ουράς.

### Σήμαλο

Το `Semaphore::new` δημιουργεί σήμαλο, με ανώτατο όριο άδειας `MAX_PERMIT`. Το `acquire(n)` επιστρέφει `AcquireFut`, οι αναμονείς αποκτούν σε σειρά FIFO. Το `try_acquire(n)` επιστρέφει άμεσα `SemaphorePermit` ή `TryAcquireError`. Τα `add_permit`, `forget_permit`, `available_permit`, `is_closed` και `close` διαχειρίζονται τον αριθμό των αδειών και την κατάσταση κλεισίματος. Το `SemaphorePermit` παρέχει `cnt`, `forget`, `split` και `merge`, κατά την εκδέσμευση επιστρέφεται αυτόματα το άδεια.

### Ειδοποίηση

Το `Notify` παρέχει `new`, `notified`, `notify_one` και `notify_waiter_li`. Το `notify_one` αφυπνίζει τον αναμονέα στην αρχή της ουράς, όταν δεν υπάρχει αναμονεύς αποθηκεύει την επόμενη άδεια. Το `notify_waiter_li` ραδιοφωνικά αφυπνίζει τους αναμονείς που έχουν ήδη διατεθεί κατά την κλήση. Το `Notified` υλοποιεί `Future<Output = ()>`, το `enable` μπορεί να προ-καταχωρήσει χωρίς να παρέχει αφυπνωτή.

### Κανάλι μονοτιμίας

Το `oneshot::channel::<T>()` επιστρέφει `(Sender<T>, Receiver<T>)`. Το `Sender::send` καταναλώνει τον εαυτό του και γράφει τη μοναδική τιμή, τα `is_closed` και `closed` ερωτούν ή περιμένουν το κλείσιμο της πλευράς λήψης. Το `Receiver` είναι από μόνο του `Future<Output = Result<T, RecvError>>`, τα `try_recv` και `close` σχηματίζουν το συγχρονιστικό μονοπάτι.

### Κανάλι πολλαπλών παραγωγών/μονού καταναλωτή

Το `mpsc::channel::<T>(cap)` επιστρέφει αντέγραψιμο `Sender<T>` και μοναδικό `Receiver<T>`, το `cap` πρέπει να είναι μεγαλύτερο του μηδενός.

Το `Sender` παρέχει `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` και `max_capacity`. Το φερέγγυο διαμετακόπισης επιλέγεται μόνο στην πρώτη αποστολή, αυξάνεται ανά ανάγκη μέχρι `cap`· όταν οι θέσεις εξαντληθούν, το `send` επιστρέφει `SendFut`, αναστέλλοντας τον παραγωγό σε σειρά FIFO.

Το `Receiver` παρέχει `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` και `max_capacity`. Το `recv_many(out, limit)` μεταφέρει ταυτόχρονα έως `limit` τιμές και επιστρέφει τον αριθμό· επιστροφή `0` σημαίνει ότι το κανάλι έχει κλειστεί και αποκενωθεί, ή ότι το `limit` είναι ίδιο μηδέν. Το `close` διακόπτει τη λήψη νέων τιμών και αφυπνίζει τους μπλοκαρισμένους παραγωγούς με `SendError`.

### Σφάλματα

Το `TryLockError::WouldBlock` δηλώνει αποτυχία μη-απασχημομένου κλειδώματος. Το `TryAcquireError` διακρίνει `Closed` και `NoPermit`, το `ClosedError` δηλώνει ότι το σήμαλο έχει κλειστεί. Το `TryRecvError` διακρίνει `Empty` και `Closed`, το `RecvError` δηλώνει ότι το μονοτιμικό κανάλι έχει κλειστεί. Τα `SendError<T>` και `TrySendError<T>` διατηρούν την τιμή που δεν αποστέλλτηκε, το τελευταίο διακρίνει `Full` και `Closed` και παρέχει `into_inner`.
