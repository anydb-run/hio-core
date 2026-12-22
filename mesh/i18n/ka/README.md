# hio_mesh

hio-ის runtime-ის ბირთვებსშორისი კომუნიკაციის ფენა, განკუთვნილი საერთო მეხსიერების მრავალბირთვიანი და ნაკადზე მიბმული runtime-ებისთვის. ის ყოველი წყვილი ბირთვისთვის ინახავს მიმართულ ერთმწარმოებლიან-ერთმომხმარებლიან არხს, ყოველი ბირთვისთვის — შემომავალ ყუთს, რომელშიც გარე მწარმოებლებს შეუძლიათ კონკურენტულად ჩაწერონ, და ძილის კიდის მეშვეობით ახდენს ბირთვებსშორისი გაღვიძების კოორდინაციას.

არხებისა და მისაღები ყუთების ზემოთ მოცემულია სამი ქვესისტემა: `SockDispatcher` მონიტორინგის მხარეს მიღებულ დაუკავშირებელ სოკეტებს დატვირთვის მიხედვით ანაწილებს ბირთვებზე; `SpawnHub` ბირთვების მიხედვით ქმნის მისაღებ ყუთებს და ყოფს worker-ად და client-ად, `SpawnClient::spawn_on` კი `!Send` future-ს მითითებულ ბირთვზე ასრულებს; `Sharded<T>` თითოეული ბირთვისთვის გამოყოფილ ნაკადში ინახავს `!Send` სერვისის ერთ ინსტანსს და უზრუნველყოფს ბირთვთაშორისი გამოძახების შესასვლელს. `Sharded` უშუალოდ იყენებს თითოეული ნაწილის შიდა `SpawnInbox`-სა და გაღვიძების სლოტს `WakeSlot`, `SpawnHub`-ისა და `WakeMatrix`-ის გარეშე. ეს ბილიკები მხოლოდ საკუთრებას გადასცემს და დავალების მდგომარეობას არ იზიარებს.

## ძირითადი თავისებურებები

- ლაზი განაწილების მიმართული SPSC მატრიცა: `MeshSpscMatrix::new(core_cnt, ring_cap)` მხოლოდ `core_cnt²` `CachePad<LazySpscRing<T>>` სათაურს ანაწილებს, სლოტების მასივი პირველი წერისას იანაწილება. ნაკომუნიკირებ მიმართულ წყლებთან და გამოუყენებ დიაგონალებთან სლოტების მემორია არ იკავება. `CachePad` x86_64-ზე და aarch64-ზე 128 ბაიტზეა გასწორებული, მომდრახველი მიმართული წყლები ერთმანეთს კეშ-ლაინებისთვის არ ებრძოლებიან. მატრიცა `!Sync`-ია, `split` კერნოების მიხედვით ამოკვეთს ერთადერთ `CoreEndpoint`-ს; endpoint-ი `Send`-ია, მაგრამ `!Sync`, რაც უზრუნველყოფს, რომ თითოეულ რინგს მხოლოდ ერთი პროდუცენტის ტრედი და ერთი კონსუმენტის ტრედი აქვს.
- სეგმენტირებული, ყუთების გარეშე MPSC მისაღები ყუთი: `MpscInbox<T>` მნიშვნელობებს უშუალოდ `hio_queue::MpscSeg<T>`-ში ინახავს, პირველ რიგში დგომამდე არ ანაწილებს მეხსიერებას, სტაბილური დინებისას 64-სლოტიან ბლოკებს ხელახლა იყენებს და ორ სათადარიგო ბლოკს იტოვებს, აღარ ახდენს თითოეული შეტყობინების ყუთში ჩასმას. რიგში დგომისას ჯერ `pending_cnt.fetch_add(1, Release)` შესრულდება და შემდეგ მნიშვნელობა იწერება; ძილის ზღვარზე განმეორებითი შემოწმება მიმდინარე გამოქვეყნებულ ელემენტებს არ გამოტოვებს; `try_pop`-ის ამოღების შემდეგ `fetch_sub(1, Release)` სრულდება, უკვე დაკავებულ, მაგრამ გამოუქვეყნებელ ელემენტთან უკან იხევს და ტყუილად არ ტრიალებს, `trim_spare` სათადარიგო ბლოკებს დააბრუნებს. პროდიუსერის სახელურები `MpscPush<'_, T>` და `InboxTx<T>` ახორციელებს `Sync`-ს მრავალი პროდიუსერის საერთო ჩაწერის მხარდასაჭერად, `InboxRx<T>` და `MpscInbox` ერთბაიტიანი უსაკეტო გაღვიძების სლოტის `InboxWaker` მეშვეობით უზრუნველყოფს ნულოვანი გამოკითხვის `recv_async` და `drain_async`-ს.
- ძილის კიდის გაღვიძება: `CoreWakeGate<R>` ორ მხარეს ათანხმებს ოთხი მდგომარეობით — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; მდგომარეობათა მანქანა იმეორებს `hio_queue::SleepGate`-ს და executor-სა და hio-ს სხვა კომპონენტებთან ერთად ხურავს ერთსა და იმავე Dekker-ის კიდეს. მწარმოებელი ჯერ აქვეყნებს შეტყობინებას, ასრულებს `light_barrier`-ს და შემდეგ კითხულობს მდგომარეობას; მხოლოდ ამ ვიწრო კიდეზე — `CORE_SLEEPING -> CORE_PENDING` — იწოდება `RemoteWake` ბირთვში შესვლისთვის, და მხოლოდ backend-ის მიღების შემდეგ ინიშნება `CORE_NOTIFIED`. `CORE_PENDING`-ზე მოხვედრილი მწარმოებელი დაელოდება ამ მოთხოვნის დასრულებას და მიუწოდებელ მოთხოვნას არ ჩათვლის უკვე შეტყობინებულად; გაღვიძების წარუმატებლობისას კიდე უბრუნდება `CORE_SLEEPING`-ს, და შემდეგი მწარმოებელი (ან გამომძახებლის ხელახალი ცდა) ხელახლა იწყებს გაღვიძებას. მომხმარებელი `prepare_sleep`-ით ჯერ გადადის ძილის მდგომარეობაში (ეს ოპერაცია თან ახლავს მთელი პროცესის ჩაწერის ბუფერის გადატენას), შემდეგ ხელახლა ამოწმებს რიგს, და მხოლოდ მაშინ, როცა ნამდვილად არ არის სამუშაო, უშვებს შეჩერებას; შეჩერებიდან დაბრუნების შემდეგ იძახებს `finish_sleep`-ს. `WakeMatrix<R>` ყოველი ბირთვისთვის ინახავს დამოუკიდებელ, ქეშის ხაზზე გასწორებულ კარიბჭეს; მისი დამოუკიდებელი მდგომარეობის შექმნა შესაძლებელია `new`-ით, ხოლო executor-ის `CoreState`-ის გაზიარებით — `new_with_state`-ით.
- `!Send` future-ის დისტანციური შესრულება: `SpawnClient::spawn_on`-ის შეზღუდვებია `F: AsyncFnOnce() -> T + Send + 'static` და `T: Send + 'static`; კლოჟურის გარემო და გამოსავალი ნაკადთაშორისი უნდა იყოს, კლოჟურის მიერ სამიზნე ბირთვში აგებული future შეიძლება იყოს `!Send` და შეიძლება შეიცავდეს `Rc`, `Cell`, `RefCell`-ს. სამიზნე ბირთვი ნაკადის `CoreContext`-ში შესვლის შემდეგ ასრულებს კლოჟურას და `try_spawn_local`-ით გეგმავს future-ს; panic-ი იჭერება და გარდაიქმნება `MeshError::TaskPanicked`-ად. შედეგი ბრუნდება `RemoteJoinHandle<T>`-ის მეშვეობით; ეს სახელური ეფუძნება `hio_queue::Oneshot`-ის უსაკეტო ერთმნიშვნელოვან არხს, სამიზნე ბირთვი შედეგის გამოქვეყნებისას არ ბლოკავს, მისი დალოდება შესაძლებელია საწყის ბირთვზე, მესამე ბირთვზე ან გარე ექსეკუტორში; სახელურის გადაგდება მხოლოდ დალოდებას წყვეტს და დავალებას არ აუქმებს. დავალება ჯერ რიგში დგება და შემდეგ იღვიძებს, ამიტომ `spawn_on` ბრუნდება `(RemoteJoinHandle<T>, Result<()>)`-ით: გარე ნაწილი მხოლოდ რიგში არდგომას ნიშნავს, შიდა ნაწილი კი უკვე რიგში ჩასული დავალების გაღვიძების შედეგს აცნობს. გაღვიძების წარუმატებლობისას ბრუნდება `MeshError::WakeFailed`, დავალება კვლავ მისაღებ ყუთშია, სახელური კვლავ ძალაშია, გამომძახებელი `SpawnClient::notify`-ით ხელახლა ცდის გაღვიძებას და შემდეგ ჩვეულებისამებრ await-ს უკეთებს სახელურს შედეგის მისაღებად, ხელახლა გაგზავნა არ სჭირდება და შედეგიც არ დაიკარგება.
- სიმეტრიული ნაწილების კონტეინერი: `Sharded<T>` თითოეული ბირთვისთვის გამოყოფილ ნაკადში აგებს `!Send` სერვისის ინსტანსს, `invoke_on` / `invoke_on_all` / `map_reduce` ბირთვთაშორისად იძახებს და აერთიანებს შედეგებს, `stop` ჯერ აცარიელებს დავალებებს და შემდეგ თითოეულს აბრუნებს. `invoke_on` მხოლოდ ერთ გაღვიძებას აგზავნის: დავალების ამ ნაწილის `SpawnInbox`-ში ჩაწერის შემდეგ, თავად ნაწილის ძირეული გამღვიძებელი ერთდროულად აღნიშნავს სამიზნე Future-ს და აღვიძებს ციკლს; ნაწილის ციკლი და გაჩერების სიგნალი იზიარებს ერთსა და იმავე შიდა უსაკეტო გაღვიძების სლოტს `WakeSlot`, ძველი გამღვიძებლის ჩანაცვლებისას მხოლოდ ძველი ყუთი ეკიდება საპენსიო სიას და გათავისუფლდება სლოტის განადგურების შემდეგ. გაშვების შესასვლელები სამ დონედ იყოფა: `start_with` ერთეული პარამეტრით იწყებს, `start_with_arg` თითოეული ბირთვის პარამეტრს იღებს, `start_with_enter` დრაივერის შექმნის შემდეგ ამონტაჟებს სამუშაო ნაკადთან ერთად გასვლამდე მცხოვრებ შესვლის გუშაგს, რომელიც ფარავს `init`-ს და ყველა გამოძახებას; `start_with_enter_tick` ნაწილის ექსეკუტორს აიძულებს გამოიყენოს გამომძახებლის runtime-ის ტაიმერის ტიკი. `core_cnt`, `stop` და `stop_blocking` შესაბამისად იკითხავს ნაწილების რაოდენობას და ასინქრონულ ან სინქრონულ დახურვას.
- სოკეტების განაწილება: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` აფიქსირებს ბირთვების რაოდენობას, რგოლის ტევადობას, გაღვიძების მატრიცასა და არჩევის სტრატეგიას, `split` კი თითოეულ ბირთვზე გასცემს `SockCorePort`-ს, საერთო `Arc<CoreLoadTable>`-სა და `Arc<WakeMatrix<R>>`-ს. `CoreLoadTable` თითოეული ბირთვისთვის ინახავს ქეშის ხაზით გასწორებულ `AtomicU32`-ს; `SelectPolicy::PowerOfTwo` მხოლოდ ორ მოდუნებულ წაკითხვას აკეთებს და მუდმივ დროში ირჩევს სამიზნეს, `RoundRobin` პორტის პირად კურსორს იყენებს, `LeastLoaded` წრფივად სკანირებს; შემთხვევითობის წყაროა `fastrand::Rng`, თესლს გამომძახებელი აძლევს. ყოველი განაწილებისას ჯერ `OwnedConnGuard::acquire` იკავებს სამიზნე დატვირთვის სლოტს, რგოლის ავსების, გაუქმების ან დახურვისას კონვერტის განადგურებასთან ერთად ავტომატურად უკან იბრუნებს. სამიზნე ბირთვი `try_recv_from`-ით ან `drain_inbox`-ით იღებს `AdoptedSock<S>`-ს, სოკეტის სიცოცხლის განმავლობაში დატვირთვის მრიცხველი ნარჩუნდება, გუშაგის გათავისუფლების შემდეგ ამ ბირთვის მრიცხველი ერთით მცირდება და სხვა კავშირების არარსებობისას ნულამდე ეშვება. `dispatch_to` უშუალოდ მითითებულ ბირთვზე აგზავნის, `try_recv_envelope_from` კი გუშაგიან `SockEnvelope<S>`-ს იბრუნებს; `new_from_remote_li` თითოეული ბირთვის გაღვიძების სახელურით უშუალოდ ქმნის გამანაწილებელს, `load_table` / `wake_gate` / `has_pending` კი სამუშაო ნაკადების კითხვისთვისაა.

## ფაილების განლაგება

- `src/lib.rs`: მოდულების დეკლარაციები, crate root-ის რე-ექსპორტი, crate-ის დონის დოკუმენტაცია და გლობალური lint შეზღუდვები.
- `src/error.rs`: `MeshError`-ის შეცდომის ვარიანტები და `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` და per-core endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` და producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate`-ის ოთხმდგომარეობიანი კიდე და `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` და `hio_queue::Oneshot`-ზე დაფუძნებული `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` სიმეტრიული ნაწილების კონტეინერი, მოიცავს თითოეული ნაწილის მისაღებ ყუთს, გაღვიძების სლოტს, გაშვების ხელის ჩამორთმევას, გაჩერების სიგნალსა და სამუშაო ნაკადის სიცოცხლის ციკლს; სამუშაო ნაკადის სტეკის ქვედა ზღვარი runtime-ის შესაბამისია.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` და `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future-ის REMOTE შესრულებისა და per-core სოკეტების dispatch-ის სრული დემონსტრაცია.

## გამოყენება და ინტერფეისი

ქვემოთ სრულად შესრულებადი მაგალითი შეესაბამება `examples/spawn_dispatch.rs`-ს:

```rust
//! სამუშაო ბირთვზე ვუშვებთ `!Send` future-ს და ვანაწილებთ სოკეტებს mesh-ის ბირთვებს შორის.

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

/// დისტანციურად წარმოქმნილი სამუშაო ბირთვის მიმღები.
const SPAWN_CORE: usize = 0;

/// გამანაწილებლისთვის გადაცემული სოკეტების რაოდენობა.
const CONN_CNT: usize = 16;

/// გამანაწილებლის მიერ დაფარული ბირთვების რაოდენობა.
const CORE_CNT: usize = 3;

/// რგოლის ტევადობა: ყოველი განაწილებული სოკეტი ეტევა, და რიგის სავსეობის გამო უკან დაბრუნება არ მოხდება.
const RING_CAP: usize = CONN_CNT;

/// თითოეულ რაუნდში სამუშაო ნაკადის მიერ დამუშავებული სამუშაოებისა და დავალებების ბიუჯეტი.
const BUDGET: usize = 32;

/// ხაზოვანი სოკეტის სიმულაცია: არ არის `Copy`, ამიტომ განაწილებისას რეალური descriptor-ივით გადაადგილდება.
struct MockUnboundSock {
  /// ფაილის descriptor-ის შემცვლელი უნიკალური იდენტიფიკატორი.
  fd_id: usize,
}

/// სოკეტის იდენტიფიკატორიდან წარმოებული დეტერმინისტული თანამოსაუბრის მისამართი.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// უსაზღვრო არხით მხარდაჭერილი გაღვიძების handle.
///
/// ძილის ხელახალ შემოწმებასა და შეჩერებას შორის გაგზავნილი გაღვიძება რჩება რიგში, ამიტომ
/// სამუშაო ნაკადი არ დაიბლოკება უკვე მომხდარ შეტყობინებაზე.
#[derive(Clone)]
struct ParkWake {
  /// აღვიძებს უკვე შეჩერებულ სამუშაო ნაკადს.
  tx: Sender<()>,
}

impl ParkWake {
  /// ქმნის სამუშაო ნაკადისთვის კუთვნილ მიმღებ ბოლოსა და შესაბამის handle-ს.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ქმნის handle-ს ბირთვისთვის, რომელიც არასდროს იჩერებს თავს.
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

/// ლოკალური დავალების waker, რომელიც ხსნის მოსაცდელი ნაკადის შეჩერებას.
struct ThreadWake {
  /// ნაკადი, რომელიც დაბლოკილია `block_on`-ში.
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

/// გამომძახებელ ნაკადზე `fut`-ს ამუშავებს დასრულებამდე.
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

/// ერთი ბირთვისთვის აცლის წარმოქმნილ სამუშაოებსა და ლოკალურ დავალებებს, სანამ `stop` დაყენდება.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ჯერ რიგში მდგომ სამუშაოებს ასრულებს, შემდეგ კი ძილის კარიბჭის სრული ბარიერის ქვეშ
    // ხელახლა ამოწმებს შემომავალ ყუთსა და ლოკალურ რიგს, და მხოლოდ ამის შემდეგ უშვებს შეჩერებას.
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

/// `SPAWN_CORE`-ზე უშვებს `!Send` future-ს და ელოდება შედეგს.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // შიდა შედეგი აცნობს უკვე რიგში ჩასული დავალების გაღვიძების შედეგს; გაღვიძების ხელახლა ცდის საჭიროების შემთხვევაშიც კი სახელური ძალაში რჩება.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ორი ლოკალური ცვლადი `Rc<Cell>` ამ future-ს ხდის `!Send`; ორივე მხოლოდ
      // სამუშაო ბირთვზე იქმნება და გამოიყენება, არასდროს — გამომძახებელ ნაკადზე.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ათავისუფლებს შეჩერებულ სამუშაო ნაკადს, რათა მისმა ციკლმა დაინახოს გაჩერების დროშა.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ორმაგი შემთხვევითი არჩევანის სტრატეგიით ანაწილებს სიმულირებულ სოკეტებს და ამოწმებს დატვირთვის გათავისუფლებას.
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

  // ბირთვი 0 მოქმედებს როგორც მიმღები: ყოველი სოკეტი ორმაგი შემთხვევითი
  // სტრატეგიით შეირჩევა და მოძრაობს სამიზნე ბირთვის მიმართულ რგოლში.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ყოველი პორტი აცლის თავისი ბირთვისთვის გამიზნულ სოკეტებს.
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

  // მიღებული სოკეტების გაუქმება ათავისუფლებს ყველა გუშაგს და დატვირთვის ცხრილს ნულამდე აყვანს.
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

## დიზაინის კონტექსტი

ბირთვებსშორისი კომუნიკაციის ორი გავრცელებული მიდგომა არსებობს: საერთო გლობალური რიგის გაზიარება ან ყოველი წყვილი ბირთვისთვის ცალკე არხის შექმნა. გაზიარებული რიგი მოითხოვს გლობალურ სინქრონიზაციას და რაც მეტია ბირთვი, მით უფრო იზრდება კონკურენცია; ცალკე არხები კონკურენციას ერთ წყვილ ბირთვამდე ზღუდავს, მაგრამ `core_cnt²` რგოლის სლოტების მეხსიერება შეიძლება ბევრად აღემატებოდეს ფაქტობრივ კომუნიკაციის მოცულობას. `hio_mesh` ინარჩუნებს ცალკე არხების უსაკეტო თვისებებს და ამავდროულად სლოტების გამოყოფას პირველ ჩაწერამდე გადებს: ფიქსირებული ღირებულებაა მხოლოდ `core_cnt²` რგოლის თავი და `core_cnt` გაღვიძების კარიბჭე, ხოლო ფაქტობრივი ღირებულება იზრდება აქტიურ მიმართულ წყვილებთან ერთად. უსაქმური ბირთვების წყვილები არც სლოტებს გამოყოფენ და არც ქეშის ხაზის კონკურენციას წარმოქმნიან.

ძილის კიდის დიზაინი გამომდინარეობს ორი მხარის ასიმეტრიული ხარჯებიდან. მწარმოებელი ყოველ შეტყობინებაზე მხოლოდ ერთხელ ასრულებს `light_barrier`-ს და ერთხელ კითხულობს მდგომარეობას; `CORE_RUNNING` ან `CORE_NOTIFIED` სამიზნე სისტემურ გამოძახებას არ იწვევს; მომხმარებელი ყოველი შეჩერებისას მხოლოდ ერთხელ ასრულებს `heavy_barrier`-ს და ძილის მდგომარეობაში შესვლის შემდეგ რიგის ხელახალი შემოწმებით ფარავს გამოტოვებული გაღვიძების ფანჯარას. მხოლოდ ის მწარმოებელი იძახებს backend-ის გაღვიძებას, რომელიც `CORE_SLEEPING`-იდან `CORE_PENDING`-მდე აცხადებს მოთხოვნას, და backend-ის მიღების შემდეგ მხოლოდ მაშინ ქვეყნდება `CORE_NOTIFIED`; წარუმატებლობისას უბრუნდება `CORE_SLEEPING`, და შემდგომი მწარმოებლის შეტყობინება ხელახლა იწყებს ამ გაღვიძებას. მწარმოებელი, რომელიც მოხვდება `CORE_PENDING`-ში მიმდინარე მოთხოვნაზე, დაელოდება მის დასრულებას და მერე გადაწყვეტს, ამიტომ არ არსებობს „მოთხოვნილი, მაგრამ არასოდეს მიწოდებული“ კიდე, რომელიც უკვე შეტყობინებულად ჩაითვლება. კარიბჭე თითო ბირთვისთვის დამოუკიდებლად ივსება ქეშის ხაზის ზომამდე, და ერთი მწარმოებლის შეტყობინება არ აუქმებს მეზობელი ბირთვის ძილის მდგომარეობას.

სოკეტების განთავსება two-choice random selection-ს იყენებს: ყოველ საშუალოდ ორი კერნოს relaxed count-ის read-ს აკეთებს და უფრო მსუბუქს ირჩევს, გლობალური lock არ არის საჭირო, არც ყველა კერნოს atomic snapshot-ი. `CoreLoadTable`-ის counters ერთმანეთისგან დამოუკიდებია, არჩევის შედეგი მხოლოდ placement hint-ია და არა sync point; რეალური სისწორე `OwnedConnGuard` უზრუნველყოფს, ring full, cancel და close envelope-ის destruct-ისას ზუსტად ერთი occupation-ის rollback-ს აკეთებს. selector-ის state port-თან ერთად საკუთარ კერნოზე რჩება, `PowerOfTwo` და `RoundRobin` constant time-ია, `LeastLoaded` ხარისხული სკანისაა.
