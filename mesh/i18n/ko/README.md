# hio_mesh

hio 런타임의 코어 간 통신 레이어로, 공유 메모리 멀티코어 및 스레드 바인딩 런타임을 대상으로 한다. 각 코어 쌍에 대해 방향성이 있는 단일 프로듀서 단일 컨슈머(SPSC) 채널을 유지하고, 각 코어에 대해 외부 프로듀서가 병렬로 쓸 수 있는 수신함을 유지하며, 슬립 엣지로 코어 간 웨이크업을 조정한다.

채널과 인박스 위에 세 가지 하위 시스템을 제공합니다. `SockDispatcher`는 리스닝 측에서 수신한 바인딩되지 않은 소켓을 부하 분산 방식으로 각 코어로 분배합니다. `SpawnHub`는 코어별로 인박스를 생성하고 이를 worker와 client로 분할하며, `SpawnClient::spawn_on`은 `!Send` future를 지정된 코어로 전달하여 실행합니다. `Sharded<T>`는 각 코어 전용 스레드에 `!Send` 서비스 인스턴스를 하나씩 보유하며, 코어 간 호출 진입점을 제공합니다. `Sharded`는 각 조각 내부의 `SpawnInbox`와 웨이크 슬롯 `WakeSlot`을 직접 사용하며, `SpawnHub`나 `WakeMatrix`를 거치지 않습니다. 이러한 경로는 모두 소유권만 전달할 뿐, 태스크 상태를 공유하지 않습니다.

## 핵심 특징

- 지연 할당 방향성 SPSC 매트릭스: `MeshSpscMatrix::new(core_cnt, ring_cap)`은 `core_cnt²`개의 `CachePad<LazySpscRing<T>>` 헤더만 할당하고, 슬롯 어레이는 최초 쓰기 시점에 비로소 할당됩니다. 통신되지 않은 방향성 쌍과 사용되지 않은 대각선은 슬롯 메모리를 차지하지 않습니다. `CachePad`는 x86_64와 aarch64에서 128바이트 정렬되며, 인접 방향성 쌍 간에 캐시 라인 경쟁이 발생하지 않습니다. 매트릭스는 `!Sync`이며, `split`은 코어별로 유일한 `CoreEndpoint`를 분리합니다. 엔드포인트는 `Send`이지만 `!Sync`이므로, 각 링에는 프로듀서 스레드와 컨슈머 스레드가 각각 하나씩만 존재합니다.
- 분할된 무박스 MPSC 인박스: `MpscInbox<T>`는 `hio_queue::MpscSeg<T>`로 값을 직접 저장하며, 첫 번째 인큐잉 전에는 할당하지 않습니다. 안정적인 트래픽에서는 64개 슬롯 블록을 재사용하고 예비 블록 두 개를 남겨두어, 더 이상 메시지마다 박스를 감싸지 않습니다. 인큐잉 시 먼저 `pending_cnt.fetch_add(1, Release)`를 수행한 후 값을 쓰며, 수면 경계에서의 재확인 시에도 게시 중인 요소를 놓치지 않습니다. `try_pop`은 값을 꺼낸 후 `fetch_sub(1, Release)`를 수행하고, 자리만 차지하고 아직 게시되지 않은 요소를 만나면 공회전하지 않고 물러섭니다. `trim_spare`는 예비 블록을 반납할 수 있습니다. 프로듀서 핸들 `MpscPush<'_, T>`와 `InboxTx<T>`는 `Sync`를 구현하여 여러 프로듀서가 공유하여 쓸 수 있도록 지원하며, `InboxRx<T>`와 `MpscInbox`는 단일 바이트 잠금 없는 웨이크 슬롯 `InboxWaker`를 통해 폴링 없는 `recv_async`와 `drain_async`를 제공합니다.
- 수면 엣지 웨이크업: `CoreWakeGate<R>`는 `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` 네 가지 상태로 양쪽을 조율하며, 상태 머신은 `hio_queue::SleepGate`를 재사용하고 실행기 및 기타 hio 컴포넌트와 동일한 Dekker 엣지를 형성합니다. 프로듀서는 먼저 메시지를 게시하고 `light_barrier`를 실행한 뒤 상태를 읽습니다. `CORE_SLEEPING -> CORE_PENDING`이라는 좁은 엣지만에서 `RemoteWake`를 호출하여 커널로 진입하며, 백엔드가 수락한 후에야 `CORE_NOTIFIED`로 설정합니다. `CORE_PENDING`에 부딪힌 프로듀서는 이번 인수가 완료될 때까지 대기하며, 미전달된 인수를 이미 통지된 것으로 간주하지 않습니다. 웨이크업이 실패하면 엣지를 `CORE_SLEEPING`으로 되돌리고, 다음 프로듀서(또는 호출 측 재시도)가 다시 웨이크업을 시작합니다. 컨슈머 `prepare_sleep`는 먼저 수면 상태로 진입합니다(이 작업은 자체적으로 전체 프로세스 쓰기 버퍼 플러시를 포함하며), 이후 큐를 재조회하고 실제로 작업이 없을 때만 대기를 허용합니다. 대기가 반환되면 `finish_sleep`을 호출합니다. `WakeMatrix<R>`는 각 코어에 대해 독립적인 캐시 라인 정렬 게이트를 하나씩 유지하며, `new`로 독립 상태 생성이 가능하고 `new_with_state`로 실행기의 `CoreState`를 공유할 수도 있습니다.
- 원격에서 `!Send` future 실행: `SpawnClient::spawn_on`의 제약은 `F: AsyncFnOnce() -> T + Send + 'static`과 `T: Send + 'static`으로, 클로저 환경과 출력이 스레드 간 이동을 필요하며, 클로저가 대상 코어 내에서 생성하는 future는 `!Send`일 수 있고 `Rc`, `Cell`, `RefCell`을 보유할 수 있습니다. 대상 코어는 스레드가 `CoreContext`에 진입한 후 클로저를 실행하고 `try_spawn_local`로 future를 스케줄링하며, panic은 포착되어 `MeshError::TaskPanicked`로 변환됩니다. 결과는 `RemoteJoinHandle<T>`를 통해 반환되며, 이 핸들은 `hio_queue::Oneshot` 무장 단일 값 채널에 기반합니다. 대상 코어가 결과를 게시할 때 잠금을 사용하지 않으며, 원 코어, 제3 코어 또는 외부 실행기에서 대기할 수 있습니다. 핸들을 폐기하는 것은 대기 해제만을 의미하며 작업을 취소하지 않습니다. 작업은 먼저 큐에 투입된 뒤 웨이크업되며, `spawn_on`은 이 때문에 `(RemoteJoinHandle<T>, Result<()>)`를 반환합니다: 외층 Result는 큐 투입 실패만 나타내고, 내층은 큐에 투입된 작업의 웨이크업 결과를 보고합니다. 웨이크업 실패 시 `MeshError::WakeFailed`를 반환하며, 작업은 여전히 수신함에 남아 있고 핸들은 유효합니다. 호출 측이 `SpawnClient::notify`로 웨이크업을 재시도한 뒤 그대로 핸들을 await하여 결과를 얻으면 되며, 반복 투입이 불필요하고 결과도 유실되지 않습니다.
- 대칭 샤드 컨테이너: `Sharded<T>`는 각 코어에 대해 전용 스레드에서 `!Send` 서비스 인스턴스 하나를 생성합니다. `invoke_on` / `invoke_on_all` / `map_reduce`는 코어 간에 호출하고 결과를 집계하며, `stop`은 먼저 작업을 비운 뒤 하나씩 회수합니다. `invoke_on`은 깨우기 신호를 한 번만 발생시킵니다: 작업이 해당 샤드의 `SpawnInbox`에 기록된 후, 샤드 자체의 루트 웨이크업기가 대상 Future를 표시하고 루프를 깨우는 작업을 동시에 수행합니다. 샤드 루프와 중단 신호는 동일한 내부 잠금 없는 웨이크 슬롯 `WakeSlot`을 공유하며, 기존 웨이크업기를 교체할 때는 기존 박스를 은퇴 링크드 리스트에 연결만 한 뒤 슬롯 소멸 시 해제합니다. 시작 진입점은 세 단계로 나뉩니다: `start_with`는 단위 파라미터로 시작하고, `start_with_arg`는 코어별 파라미터를 수신하며, `start_with_enter`는 드라이버가 생성된 후 워커 스레드가 종료될 때까지 유지되는 진입 가드를 설치하여 `init`과 모든 호출을 포함합니다. `start_with_enter_tick`은 샤드 실행기가 호출 측 런타임의 타이머 틱을 그대로 사용하도록 합니다. `core_cnt`, `stop`, `stop_blocking`은 각각 샤드 수와 비동기 또는 동기 종료를 조회합니다.
- 소켓 분배: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`가 코어 수, 링 용량, 웨이크 매트릭스 및 선택 정책을 고정하고, `split`은 각 코어당 `SockCorePort` 하나와 공유 `Arc<CoreLoadTable>` 및 `Arc<WakeMatrix<R>>`를 반환합니다. `CoreLoadTable`은 각 코어당 캐시 라인 정렬된 `AtomicU32` 하나를 가집니다. `SelectPolicy::PowerOfTwo`는 두 번의 릴랙스드 리드만 수행하여 상수 시간 안에 대상 코어를 선택하고, `RoundRobin`은 포트별 전용 카운터를, `LeastLoaded`는 선형 스캔을 사용합니다. 난수 소스는 `fastrand::Rng`이며 시드는 호출자가 제공합니다. 매 분배 시 먼저 `OwnedConnGuard::acquire`로 대상 부하 슬롯을 점유하며, 링 포화·취소·닫힘 시 엔벨로프 소멸과 함께 자동으로 롤백됩니다. 대상 코어는 `try_recv_from` 또는 `drain_inbox`로 `AdoptedSock<S>`를 획득하며, 소켓 수명 동안 부하 카운터는 유지됩니다. 가드 해제는 해당 코어 카운터를 1 감소시키고, 다른 연결이 없으면 0으로 회귀합니다. `dispatch_to`는 지정 코어로 직접 전달하고, `try_recv_envelope_from`는 가드 포함 `SockEnvelope<S>`를 회수합니다. `new_from_remote_li`는 코어별 웨이크 핸들로 디스패처를 직접 생성하며, `load_table` / `wake_gate` / `has_pending`은 워커 스레드 조회용입니다.

## 파일 구성

- `src/lib.rs`: 모듈 선언, crate 루트 재수출, crate 레벨 문서 및 전역 lint 제약.
- `src/error.rs`: `MeshError`의 각 실패 분기 및 `Result<T>` 별칭.
- `src/spsc.rs`: `MeshSpscMatrix` 및 코어별 엔드포인트 `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` 및 프로듀서 핸들 `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` 4상태 엣지 및 `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` 및 `hio_queue::Oneshot` 기반 `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` 대칭 샤드 컨테이너. 각 샤드별 인박스, 웨이크 슬롯, 시작 핸드셰이크, 중지 신호 및 워커 스레드 생명 주기를 포함합니다. 워커 스레드 스택 하한은 런타임과 일치합니다.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` 및 `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future 원격 실행 및 코어별 소켓 디스패치의 완전한 데모.

## 사용 및 인터페이스

아래 완전한 실행 가능 예제는 `examples/spawn_dispatch.rs`에 해당합니다:

```rust
//! 워크 코어에서 `!Send` future를 실행하고, 메시의 각 코어에 소켓을 분배한다.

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

/// 원격 생성된 워크 코어를 수신한다.
const SPAWN_CORE: usize = 0;

/// 디스패처에 전달할 소켓 수.
const CONN_CNT: usize = 16;

/// 디스패처가 커버하는 코어 수.
const CORE_CNT: usize = 3;

/// 링 용량: 각 분배 소켓을 수용할 수 있어 큐 만조로 롤백되지 않는다.
const RING_CAP: usize = CONN_CNT;

/// 워크 스레드가 라운드당 처리할 작업 및 태스크 예산.
const BUDGET: usize = 32;

/// 선형 소켓 시뮬레이션: `Copy`가 아니므로 분배 시 실제 디스크립터처럼 이동한다.
struct MockUnboundSock {
  /// 파일 디스크립터를 대신하는 고유 식별자.
  fd_id: usize,
}

/// 소켓 ID에서 유도된 결정적 피어 주소.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 무한 채널로 뒷받침되는 웨이크업 핸들.
///
/// 슬립 재조회와 일시정지 사이에서 발행된 웨이크업은 큐에 남으므로,
/// 워크 스레드가 이미 발생한 알림에서 차단되지 않는다.
#[derive(Clone)]
struct ParkWake {
  /// 일시정지된 워크 스레드를 웨이크업한다.
  tx: Sender<()>,
}

impl ParkWake {
  /// 워크 스레드가 보유한 수신 엔드 및 대응 핸들을 생성한다.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 절대 일시정지하지 않는 코어용 핸들을 생성한다.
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

/// 대기 스레드에서 일시정지된 로컬 태스크 웨이커를 해제한다.
struct ThreadWake {
  /// `block_on`에서 차단된 스레드.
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

/// 호출 스레드에서 `fut`을 완료할 때까지 드라이빙한다.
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

/// 단일 코어에 대해 스폰된 작업과 로컬 태스크를 `stop` 플래그가 설정될 때까지 비운다.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step`은 먼저 대기 중인 작업을 실행한 후, 슬립 게이트의 전체 배리어 아래
    // 수신함과 로컬 큐를 재조회하고, 그때서야 일시정지를 허용한다.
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

/// `SPAWN_CORE`에서 `!Send` future를 실행하고 결과를 대기한다.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // 내층 결과는 이미 큐에 등록된 작업의 웨이크 결과를 보고합니다. 웨이크 재시도가 필요하더라도 핸들은 유효합니다.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // 두 개의 `Rc<Cell>` 로컬 변수가 이 future를 `!Send`로 만들며, 둘 다
      // 워크 코어에서만 생성 및 사용되고, 절대 호출 스레드에서 사용하지 않는다.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // 일시정지된 워크 스레드를 해제하여 루프가 스톱 플래그를 감지하게 한다.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 2차 무작위 선택으로 시뮬레이션 소켓을 분배하고 로드 릴리스를 확인한다.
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

  // 코어 0이 수신자 역할을 수행: 각 소켓은 2차 무작위
  // 정책으로 선택되고, 대상 코어의 방향성 링을 통해 이동한다.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 각 포트는 자기 코어로 향하는 소켓을 비운다.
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

  // 채택된 소켓을 폐기하면 모든 가드가 해제되고 로드 테이블이 제로로 복귀한다.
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

## 설계 배경

코어 간 통신에는 두 가지 일반적인 접근법이 있다: 하나의 전역 큐를 공유하거나, 각 코어 쌍에 독립 채널을 만들거나. 전역 큐는 전역 동기가 필요하고, 코어가 많을수록 경합이 심해진다. 독립 채널은 경합을 한 쌍의 코어 사이에 제한하지만, `core_cnt²`개 링의 슬롯 메모리가 실제 통신량보다 훨씬 클 수 있다. `hio_mesh`는 독립 채널의 무ロック 특성을 유지하면서도 슬롯 할당을 첫 번째 쓰기 시점으로 지연시킨다: 고정 비용은 `core_cnt²`개 링 헤더와 `core_cnt`개 웨이크업 게이트뿐이며, 실제 비용은 활성 방향성 쌍에 따라 증가한다. 유휴 코어 쌍은 슬롯을 할당하지도, 캐시 라인 경합을 유발하지도 않는다.

수면 에지 설계는 양측 비용 비대칭을 고려한 것입니다. 프로듀서는 각 메시지당 `light_barrier` 한 번과 상태 읽기 한 번만 수행하며, `CORE_RUNNING` 또는 `CORE_NOTIFIED` 상태의 대상은 시스템 콜을 트리거하지 않습니다. 컨슈머는 각 수면 진입 시 `heavy_barrier`를 한 번만 수행하고, 수면 진입 후 큐 재검증으로 웨이크 유실 윈도우를 차단합니다. `CORE_SLEEPING`에서 `CORE_PENDING`으로 인수를 받은 프로듀서만 백엔드 웨이크를 호출하며, 백엔드가 수락한 후에야 `CORE_NOTIFIED`를 게시합니다. 실패 시 `CORE_SLEEPING`으로 복귀하며, 이후 프로듀서 알림이 이번 웨이크를 재개시합니다. `CORE_PENDING` 진행 중 인수를 만난 프로듀서는 확정 후 판단하므로, '인수되었으나 전달되지 않았음'이 알림 완료로 오인되는 에지가 발생하지 않습니다. 게이트는 코어별 독립 캐시 라인으로 채워져, 한 프로듀서 알림이 인접 코어의 수면 상태를 무효화하지 않습니다.

소켓 배치에 2차 무작위 선택을 사용합니다. 매번 두 코어의 릴랙스 카운트만 읽고 더 가벼운 쪽을 선택하며, 전역 잠금도, 모든 코어의 원자 스냅샷도 필요하지 않습니다. `CoreLoadTable`의 카운터는 각자 독립적이고, 선택 결과는 배치 힌트일 뿐 동기화 지점이 아닙니다. 실제 정확성은 `OwnedConnGuard`가 보장하며, 링 만료·취소·클로즈 시 엔벨로프 파기 시점마다 점유가 정확히 한 번 롤백됩니다. 선택기 상태는 포트와 함께 해당 코어에 머물며, `PowerOfTwo`와 `RoundRobin`은 상수 시간, `LeastLoaded`는 선형 스캔입니다.
