[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio:n yksiytimiset synkronointiprimitiivit, jotka kattavat mutexit, luku-kirjoituslukot, semaforit, ilmoitukset ja kaksi kanavatyyppiä.

Ajonaikana jokainen käyttöjärjestelmän säie omistaa yksinomaan yhden suoritusytimen, eikä primitiivejä koskaan jaeta säikeiden kesken; siksi kaikki tila hoidetaan tavallisilla soluilla eikä kuumalla polulla ole atomikäskyjä. Mutexien, luku-kirjoituslukkojen, semaforien, ilmoitusten ja monituottajakanavan odottajat sijoittavat solmun kutsujan pinoon ja liittävät sen intrusiiviseen linkitettyyn listaan; keskeyttäminen, herättäminen ja peruuttaminen eivät varaa muistia. Yhden arvon kanava varaa `Rc`:n vain yhtä jaettua tilaa varten. Resurssia vapautettaessa omistajuus siirretään suoraan jonon kärjelle; näin ei aiheuteta thundering herd -ilmiötä eikä herätyksiä menetetä.

## Suunnittelun pääkohdat

- Peruutusturvallinen: kun `select` tai aikakatkaisu hylkää odottavan Futuren, se irrotetaan listasta täsmällisesti; odottaja, joka on jo saanut omistajuuden, palauttaa resurssin ja jatkaa seuraavien odottajien herättämistä.
- Kirjoittajien etusija: heti kun luku-kirjoituslukon jono ei ole tyhjä, uudet lukijat eivät enää kiilaa jonon ohi, jotta jatkuva lukijavirta ei nälkiinnittäisi kirjoittajia.
- Osittainen täyttö: semaforin yksi vapautus voi ensin tyydyttää osittain jonon kärjessä olevan odottajan pyynnön, ja loput luvat jäävät seuraavalle kierrokselle; järjestys ja luvat eivät häviä.
- Viivytetty puskuri: monituottaja-yksikuluttajakanava varaa puskurin vasta ensimmäisellä lähetyksellä, kasvaa pyydettyyn kapasiteettiin asti ja kutistuu automaattisesti pitkän alhaisen käytön jälkeen.

## Tiedostorakenne

| Tiedosto                | Sisältö                                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paketin yleiskatsaus, julkiset exportit ja jaetut odotussolmut.            |
| `src/error.rs`          | Lukituksen, lupien ja kanavien virhetyypit.                                |
| `src/mutex.rs`          | Mutex, mutex-vahti ja odottava Future.                                     |
| `src/rwlock.rs`         | Luku-kirjoituslukko, lukuvahti, kirjoitusvahti ja kaksi odottavaa Futurea. |
| `src/sem.rs`            | Laskurisemafori, lupavuokra ja odottava Future.                            |
| `src/notify.rs`         | Yksittäis- ja joukkoilmoitus.                                              |
| `src/oneshot.rs`        | Yhden arvon kanava.                                                        |
| `src/mpsc.rs`           | Rajattu monituottaja-yksikuluttajakanava.                                  |
| `examples/sync_core.rs` | Esittely, joka ajaa kaikki kuusi primitiiviä yksiydinkontekstissa.         |

## Käyttö ja rajapinta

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

Esittely ajetaan deterministisessä yksiydinympäristössä; tuloste on `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Rajapinta

### Mutex

`Mutex<T>` tarjoaa `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ja `into_inner`. `lock` palauttaa `MutexLockFut`; odottajat jonottavat FIFO-järjestyksessä. `MutexGuard` toteuttaa `Deref` ja `DerefMut` sekä luovuttaa lukon jonon kärjelle tuhoutuessaan. `Mutex` toteuttaa myös `Default`, `From<T>` ja `Debug`.

### Luku-kirjoituslukko

`RwLock<T>` tarjoaa `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ja `into_inner`. `RwLockReadFut` ja `RwLockWriteFut` tuottavat vastaavasti `RwLockReadGuard` ja `RwLockWriteGuard`. Kun jono ei ole tyhjä, uudet lukijat eivät enää ohita jonoa; kirjoituslukon vapautuessa yhdellä kertaa päästetään läpi jonon kärjessä olevat peräkkäiset lukijat.

### Semafori

`Semaphore::new` luo semaforin, jonka lupien yläraja on `MAX_PERMIT`. `acquire(n)` palauttaa `AcquireFut`; odottajat saavat luvan FIFO-järjestyksessä. `try_acquire(n)` palauttaa välittömästi `SemaphorePermit` tai `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ja `close` hallinnoivat lupien määrää ja sulkeutumistilaa. `SemaphorePermit` tarjoaa `cnt`, `forget`, `split` ja `merge`; lupa palautetaan automaattisesti sen tuhoutuessa.

### Ilmoitus

`Notify` tarjoaa `new`, `notified`, `notify_one` ja `notify_waiter_li`. `notify_one` herättää jonon ensimmäisen odottajan; jos odottajia ei ole, se tallentaa yhden luvan. `notify_waiter_li` herättää yleislähetyksenä kaikki kutsun hetkellä jo jonossa olleet odottajat. `Notified` toteuttaa `Future<Output = ()>`; `enable` voi rekisteröityä etukäteen ilman, että herättäjää annetaan.

### Yhden arvon kanava

`oneshot::channel::<T>()` palauttaa `(Sender<T>, Receiver<T>)`. `Sender::send` kuluttaa itsensä ja kirjoittaa ainoan arvon; `is_closed` ja `closed` tarkistavat tai odottavat vastaanottopään sulkeutumista. `Receiver` on itse `Future<Output = Result<T, RecvError>>`, ja `try_recv` ja `close` muodostavat synkronisen polun.

### Monituottaja-yksikuluttajakanava

`mpsc::channel::<T>(cap)` palauttaa kloonattavan `Sender<T>` ja ainoan `Receiver<T>`; `cap` on oltava suurempi kuin nolla.

`Sender` tarjoaa `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ja `max_capacity`. Puskuri varataan vasta ensimmäisellä lähetyksellä, ja se kasvaa tarpeen mukaan `cap`-arvoon asti; kun vapaat paikat loppuvat, `send` palauttaa `SendFut`, joka asettaa lähettäjän odottamaan FIFO-järjestyksessä.

`Receiver` tarjoaa `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ja `max_capacity`. `recv_many(out, limit)` siirtää kerrallaan enintään `limit` arvoa ja palauttaa määrän; paluuarvo `0` tarkoittaa, että kanava on suljettu ja tyhjentynyt, tai että `limit` itsessään on nolla. `close` lopettaa uusien arvojen vastaanottamisen ja herättää estetyt lähettäjät `SendError`-virheellä.

### Virheet

`TryLockError::WouldBlock` tarkoittaa, että ei-estävä lukitus epäonnistui. `TryAcquireError` erottaa `Closed` ja `NoPermit`; `ClosedError` tarkoittaa, että semafori on suljettu. `TryRecvError` erottaa `Empty` ja `Closed`; `RecvError` tarkoittaa, että yhden arvon kanava on suljettu. `SendError<T>` ja `TrySendError<T>` säilyttävät arvon, jota ei voitu lähettää; jälkimmäinen erottaa `Full` ja `Closed` sekä tarjoaa `into_inner`.
