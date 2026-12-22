# hio_chan

hio 채널 라이브러리: 동일한 무록 큐 코어가 블로킹 엔드포인트와 비동기 엔드포인트를 동시에 제공합니다.

채널 생성 시 정적 플레버를 확정하며, 엔드포인트는 제로카피로 방향 전환이 가능합니다. 일시정지 및 재개를 위한 대기 노드는 Future 또는 호출자 스택 프레임에 고정되어 있어, 일반적인 송수신에서는 힙 메모리를 할당하지 않습니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 스택 고정 대기 노드: `SingleWait`는 채널 코어에 인라인되고, `WaitNode`는 `RecvFut`·`SendFut`의 필드로 직접 사용되며, 비동기 일시정지와 블로킹 일시정지가 동일한 상태 머신을 공유하고, 대기 경로에서 박싱이 발생하지 않습니다.
- 정적 종류: `spsc`, `mpsc`, `mpmc`는 컴파일 시에 큐 구현, 생산 및 소비 기수, 대기 레지스트리를 고정하며; `Single`과 `Multi`는 핸들이 클론되고 스레드 간에 공유 가능한지를 나타낸다.
- 블로킹·비동기 엔드포인트 상호 전환: 네 가지 구성 조합으로 블로킹 송수신, 비동기 송수신 및 혼합 송수신을 커버합니다. `into_async`, `into_blocking`은 코어 소유권을 직접 이전하며 데이터를 복제하지 않습니다.
- 단일 원자 읽기-작성-교체 원샷 채널: `oneshot`은 송신자·수신자 각자의 종료 플래그로 코어 소유를 결정하며, 완료된 한 라운드는 수신 측에서 원자 연산이 없습니다. `OneshotPool`은 코어를 재사용하여 반복 할당을 방지합니다.
- 종결 브로드캐스트: `NullQueue`는 메시지를 담지 않고 모든 송신자가 닫혔다는 것만 브로드캐스트합니다. `CloseHandle`은 복제 가능하며, 마지막 핸들이 해제되거나 명시적 `close` 시 수신자를 깨웁니다.
- 컴팩트 웨이트그룹: `WaitGroup`은 대기 비트, 가드 수, 소유자 카운트를 단일 64비트 원자 워드에 묶어 넣으며, `guard`와 가드 소각 시 각각 원자 업데이트를 한 번씩 수행합니다. `InlineWaitGroup`은 구조체에 직접 내장할 수 있습니다.
- 선택 프리미티브: `Select`는 비트맵을 사용해 최대 64개 채널의 도착 이벤트를 등록하고, 이를 초과하면 필요에 따라 오버플로 워드를 연결하며, 블로킹 및 비동기 대기를 지원한다. 활성 슬롯의 타입이 같으면 전체 라운드 스캔을 단형 함수 내에서 수행한다. `TypedSelect`는 시그니처에서 수신기 타입을 고정하고, 런타임에는 `Select`와 동일한 라운드 로빈 선택을 수행하며, 타입 매개변수만으로 컴파일 타임에 타입이 다른 수신기를 거부한다. `Multiplex`는 채널별 가중치에 따라 동형 채널을 비운다.
- 동일 스레드 채널: `*_local_async`는 `!Send` 엔드포인트를 반환하며, 컴파일러가 양쪽이 같은 스레드에 머무르도록 보장하고, 코어는 이에 따라 모든 코어 간 웨이크업 페인스를 비활성화합니다.
- 플랫폼 및 용량에 따라 웨이크업 프로토콜 선택: 스레드 간 엔드포인트 생성 시 `barrier::light_barrier_free()`와 용량에 따라 프로토콜을 결정합니다. Linux에서는 가속용 `membarrier`를 등록하고, Windows에서는 대용량 및 무제한 엔드포인트가 '핫패스 제로 하드웨어 배리어 + 정지 측 단일 프로세스 레벨 리프레시' 비대칭 프로토콜을 사용합니다. 소용량(`cap <= ASYNC_SC_MAX_BOUND`, 256) 및 기타 플랫폼은 대칭 SC를 유지합니다. `shared::async_sc_bounded` 참조.
- 선택적 런타임 통합: `rt`를 활성화하면 동일 코어 웨이크업이 원자 연산 0으로 LIFO 큐에 진입하고, 타임아웃은 4KB 타이머 휠을 재사용하며, 1Hz 훅으로 분할 큐의 유휴 블록을 회수합니다.

## 기능 게이트

- 기본 빌드(특성 없음): 채널, 블로킹 및 비동기 엔드포인트, 라우팅, 웨이트 그룹, 원타임 채널 및 종료 브로드캐스트
- `rt`(기본값 아님): [hio_exec](https://docs.rs/hio_exec)를 도입하고, 비동기 엔드포인트에 `send_timeout`·`recv_timeout`을 추가하며 `select_timeout_async`·`recv_timeout_async`·`bind_ui_wake`·`register_reclaim`·`TrimSpare`와 UI 웨이크업 게이트를 제공합니다
- `spin-stats`(기본값 아님): 스레드 로컬 셀렉터 카운터(`spin_stat::Stats`, `take` 및 `record_*`)를 제공하며 `hio_queue/spin-stats`를 전달합니다. 라우터는 스레드별로 슬롯 프로빙 횟수를 기록하며, 기본적으로 비활성화 시 카운팅 오버헤드는 0입니다

`rt` 모듈 자체가 `pub(crate)`이며 대외적으로 노출되지 않습니다. 활성화 후에는 crate 루트를 통해 `TrimSpare`만 내보내고, UI 웨이크 게이트는 `ui_wake` 모듈과 `ChanUiGate`를 통해 내보냅니다.

비동기 엔드포인트는 `rt`에 의존하지 않습니다: `send`, `recv`는 제로박싱 Future를 생성하며, `send_with_timer`, `recv_with_timer`는 임의의 타이머 Future를 수락합니다.

## 파일 구조

- `src/lib.rs`: 모듈 선언, 엔드포인트 및 오류 타입 재수출, 그리고 `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` 통합 트레이트.
- `src/error.rs`: 채널 연산 및 타임아웃 오류 타입.
- `src/block_tx.rs`: 블로킹 송신 엔드 `Tx`, `MTx` 및 `WeakTx`.
- `src/block_rx.rs`: 블로킹 수신 엔드 `Rx`, `MRx`, `WeakRx` 및 이터레이터 뷰.
- `src/async_tx.rs`: 비동기 송신 엔드 `AsyncTx`, `MAsyncTx` 및 제로박싱 송신 Future `SendFut`.
- `src/async_rx.rs`: 비동기 수신 엔드 `AsyncRx`, `MAsyncRx` 및 제로박싱 수신 Future `RecvFut`.
- `src/local.rs`: 동일 스레드 엔드포인트 `LocalTx`, `LocalRx` 및 `!Send` Future `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: 단일 생산자-단일 소비자 컨스트럭터 및 `Ring`, `One`, `Seg` 플레버 별칭.
- `src/mpsc.rs`: 다중 프로듀서 단일 컨슈머 생성자 및 `Ring`·`One`·`Seg`·`SegFifo`·`Null` 유형 별칭.
- `src/mpmc.rs`: 다중 프로듀서 다중 컨슈머 생성자 및 `Ring`·`One`·`Seg`·`SegFifo`·`Null` 유형 별칭.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` 정적 플레버 정의.
- `src/shared.rs`: `ChanShared` 코어, 128바이트 캐시 라인으로 큐와 콜드 참조 카운트를 격리.
- `src/wait/`: 대기 레지스트리 `WaitReg`, 차단 노드 `BlockNode`, 미래에 고정 가능한 비동기 노드 `WaitNode` 및 인라인 `SingleWait`.
- `src/wait_multi.rs`: 다중 대기자 등록표 `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` 및 `SelectRx`, 비동기 진입점과 슬롯 구현 포함.
- `src/typed.rs`: `Select`의 동형 타입 래퍼인 `TypedSelect`와 `TypedToken`은 타입 매개변수를 사용해 컴파일 타임에 수신기를 고정한다.
- `src/sel_state.rs`: `Select`와 `Multiplex`가 공유하는 무록 도달 비트맵 및 대기 상태.
- `src/mux.rs`: 가중치 배치 드레인의 `Multiplex`, `Mux` 및 `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: 원샷 채널 `OneshotTx`, `OneshotRx` 및 코어 풀 `OneshotPool`.
- `src/null.rs`: 제로 버퍼 종결 브로드캐스트 큐 `NullQueue` 및 `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` 및 `WaitGuard`.
- `src/stream.rs`: 타이머 레이스 보조 및 재사용 가능한 `AsyncStream`, `AsyncSink` 폴링 상태.
- `src/rt.rs`: `rt` 기능의 프라이빗 모듈로, `TrimSpare`와 유휴 블록 회수 후크를 제공하며 crate 루트를 통해 `TrimSpare`만 내보냅니다.
- `src/ui_wake.rs`: `rt` 기능 하의 단변연 UI 웨이크업 게이트 `ChanUiGate`로, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs)의 `SleepGate`를 재사용합니다.
- `src/spin_stat.rs`: `spin-stats` 특성 하의 스레드 로컬 셀렉터 카운팅 모듈(`Stats`, `take` 및 `record_*`).
- `examples/basic.rs`: 블로킹 라우팅 및 블로킹→비동기 전환의 완전한 데모.
- `examples/typed_select.rs`: 동형 채널 `TypedSelect`의 블로킹 라우팅 데모.
- `examples/mem_audit.rs`: 유휴 채널의 상주 메모리를 통계하고, 생성/단일 송신/드레인 후 세 항목으로 할당 이벤트를 보고합니다.

## 사용 및 인터페이스

아래 완전한 예시는 `examples/basic.rs`에 해당합니다:

```rust
//! 블로킹과 비동기 혼합 hio_chan, Select 라우팅 및 rt 타임아웃 데모.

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
  // 1. 블로킹 MPSC 및 OS 스레드 간 다중 채널 Select.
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

  // 2. 블로킹 생산자 -> 비동기 hio_exec 수신 엔드, 4KB 타이머 휠 타임아웃 적용.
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

데모 출력은 두 줄입니다: `blocking select received: ["alpha", "beta"]`(순서는 두 생산자 스레드의 선후에 따라 다름)과 `hybrid async value: 42`. 두 번째 부분은 `rt` 기능 활성화가 필요합니다.

### 컨스트럭터

`hio_chan::spsc`, `mpsc`, `mpmc`는 각각 다음 함수를 내보냅니다:

- `bounded_block(cap)`: 유한 링, 블로킹 송신·수신 엔드.
- `bounded_async(cap)`: 유한 링, 비동기 송신·수신 엔드.
- `bounded_block_async(cap)`: 유한 링, 블로킹 송신 엔드 + 비동기 수신 엔드.
- `bounded_async_block(cap)`: 유한 링, 비동기 송신 엔드 + 블로킹 수신 엔드.
- `one_block()`, `one_async()`: 용량 1 핸드오프 큐.
- `unbounded_block()`, `unbounded_async()`: 무한정 세그먼트 큐.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: 무한정 세그먼트 큐의 글로벌 FIFO 변형(`SegFifo`). 티켓 번호로 모든 생산자 간 및 핸들 스레드 이동 후에도 수신 순서를 보장하며, 대가로 다중 생산자가 하나의 티켓 번호 캐시 라인을 공유합니다. `mpmc`와 `mpsc` 모두 지원합니다.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` 및 `mpsc`의 동일 스레드 채널, `LocalTx`와 `LocalRx` 반환.
- `mpsc` 및 `mpmc`에는 추가로 `null_block()`, `null_async()`가 있습니다: 종결 브로드캐스트 채널, `CloseHandle`과 수신 엔드 반환.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` 및 `new::<F, S, R>()`: 커스텀 `Flavor`로 엔드포인트를 구성합니다. `build_sc`는 양쪽 끝의 웨이크 프로토콜을 강제합니다.

생성기는 엔드포인트 쌍의 별칭을 반환합니다: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` 및 `AsyncBlockPair<F>`. `spsc`와 `mpsc`에는 같은 스레드를 위한 `LocalPair<F>`가 추가로 있습니다.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` 및 `mpsc::unbounded_local_async()`의 `Seg`는 생산자 스레드별로 차등(lane)된 무한정 큐입니다: 동일 생산자 스레드 내의 송신은 엄격한 FIFO이며, 다른 생산자 간에는 순서 보장이 없습니다. 차등 기준은 스레드이지 송신 핸들이 아니므로, `MTx`·`MAsyncTx` 핸들을 다른 스레드로 이동하면 해당 핸들의 이전 메시지가 새 스레드에서 보낸 메시지보다 늦게 수신될 수 있습니다. 스레드 이동 후에도 단일 핸들 순서를 유지하려면 해당 핸들을 한 스레드에 고정하여 송신하거나, 사용자의 송신을 자체 동기화하세요.

글로벌 순서가 필요하면 `mpsc::unbounded_block_fifo()` 또는 `mpsc::unbounded_async_fifo()`(`SegFifo`)로 전환하세요: 단일 티켓 체인을 유지하여 수신 측이 모든 생산자의 메시지를 송신 순서대로 보고, 핸들 스레드 이동 시에도 순서 혼란이 없습니다. 대가로 다중 생산자가 메시지를 하나씩 보낼 때마다 동일한 티켓 번호 캐시 라인을 경합하며, 생산자 수에 따라 처리량이 감소합니다. 처리량 우선이고 단일 스레드 내 순서만 의존하면 기본 `Seg`를 사용하세요.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`의 `Seg`도 생산자 스레드별로 차등됩니다: 16개의 독립 `MpmcSeg` 레인이 각각 다중 생산자와 다중 소비자를 처리하며, 소비자는 레인 간 라운드 로빈으로 스캔합니다. 동일 생산자 스레드 내는 FIFO, 다른 생산자 간에는 무순서이며, 핸들 스레드 이동의 영향은 `mpsc`와 동일합니다. 단일 핸들 스레드 간 순서 또는 글로벌 티켓 번호 순서가 필요하면 `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()`(`SegFifo`)로 전환하세요. 단일 `tail`/`head` 체인으로 돌아가며, 대가로 모든 스레드가 동일한 티켓 번호 라인을 경합합니다.

기본 두 `Seg`의 16개 레인은 필요 시 설치되며, 각 레인은 1/2개의 스페어 블록만 캐시합니다. 빈 채널 상주 메모리는 약 1.2 KB(MPSC) 및 0.9 KB(MPMC), 단일 레인 `SegFifo`는 약 2.0 KB 및 1.4 KB(`u64` 페이로드)입니다. 미사용 레인은 메시지 블록을 할당하지 않으며, 각 생산자 레인은 첫 송신 시에만 쉘을 설치하고 첫 블록을 할당합니다(`u64` 기준 쉘 512바이트, 블록 2072/1024바이트). 소비자는 `used` 비트맵으로 스캔하며, 단일 생산자가 고번호 레인에 있어도 해당 레인 하나만 탐지합니다. 채널이 많고 송신 스레드가 적으면 `Ring` 또는 `SegFifo`를 우선하세요.

### 블로킹 엔드포인트

`Tx`, `MTx`는 `try_send`, `send`, `send_timeout`, `send_batch` 및 `send_batch_vec`를 제공합니다. `Rx`, `MRx`는 `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`를 제공합니다.

양쪽 모두 `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` 상태 쿼리를 제공하며, `into_async`로 비동기 엔드포인트로 전환할 수 있습니다. `MTx`, `MRx`의 `downgrade`로 `WeakTx`, `WeakRx`를 얻으며, 약한 핸들은 채널 수명을 연장하지 않습니다.

### 비동기 엔드포인트

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx`는 `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` 및 `send_with_timer`, `recv_with_timer`를 제공합니다. `rt`를 활성화하면 `send_timeout`, `recv_timeout`, `bind_ui_wake` 및 `register_reclaim`이 추가로 있습니다. `MAsyncTx`, `MAsyncRx`의 `downgrade`는 `WeakAsyncTx`, `WeakAsyncRx`를 반환하며, 약한 핸들은 채널 수명을 연장하지 않습니다.

`AsyncTx`, `AsyncRx`는 단일 대기 슬롯 등록부를 사용하며, `send`, `recv` 및 해당 타이머 변형은 `&mut self`를 독점 빌립니다. 따라서 동일한 엔드포인트에는 중단된 future가 단 하나만 존재할 수 있습니다. `MAsyncTx`, `MAsyncRx`는 다중 대기자 등록부를 사용하며 여전히 `&self`를 사용하므로 동시 대기가 가능합니다.

`AsyncStream`, `AsyncSink`는 생성 시 각각 `AsyncRx`, `AsyncTx`를 독점 빌려(`new(&mut rx)`, `new(&mut tx)`) 폴링 간 future 상태를 저장하며, select 루프에서 송수신을 반복 폴링하는 데 사용합니다.

### 동일 스레드 채널

양쪽 모두 동일한 스레드에서 사용할 경우, 웨이크업 프로토콜의 페인스는 오버헤드일 뿐입니다. `spsc::bounded_local_async`, `mpsc::bounded_local_async` 등 컨스트럭터는 `LocalTx`, `LocalRx`를 반환하며, 그 `PhantomData<Rc<()>>` 덕분에 엔드포인트와 `send`, `recv`에서 생성된 Future 모두 `!Send`가 됩니다. 컴파일러가 스레드 간 이동을 거부하고, 코어는 이에 따라 `sc_fence`, `light_barrier` 및 파킹 엣지 페인스를 스킵합니다.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// 동일 스레드 내에서 비블로킹 송수신이 가능하며, 번갈아 수행하면 절대 일시정지되지 않습니다.
tx.try_send(1).expect("빈 슬롯 있음");
assert_eq!(rx.try_recv().expect("이미 큐에 삽입됨"), 1);

// 링이 가득 차면 send Future가 웨이크업을 등록하고, 동일 스레드 상대방의 큐 제거를 기다립니다.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx`는 `try_send`, `send`, `try_send_batch` 및 상태 쿼리를 제공하며, `LocalRx`는 `try_recv`, `recv`, `try_recv_batch` 및 상태 쿼리를 제공합니다. `mpsc`의 `LocalTx`는 동일 스레드 내에서 `clone`할 수 있고, `spsc`의 것은 복제 불가능합니다.

동일 스레드 엔드포인트는 블로킹 송수신, `into_blocking`, 약한 핸들, `Select` 등록 및 `register_reclaim`을 제공하지 않습니다: 이러한 인터페이스는 코어를 다른 스레드에 넘기거나 스레드 경계를 도입하여, 페인스 프리 전제와 모순됩니다.

### 웨이크업 프로토콜

스레드 간 엔드포인트에는 Dekker 엣지를 닫는 두 가지 경로가 있으며, 생성 시 플랫폼과 용량에 따라 둘 중 하나를 선택합니다(`shared::async_sc` / `shared::async_sc_bounded`. 블로킹 엔드포인트와 비동기 엔드포인트는 동일한 규칙을 따르며, 혼합 생성 시에만 블로킹 엔드포인트가 비대칭 경로로 고정됩니다).

- 비대칭: 핫패스에서 생산자는 `light_barrier`만 수행하며, Linux에서 `MEMBARRIER_CMD_PRIVATE_EXPEDITED`(또는 Windows)가 등록되어 있으면 `compiler_fence`가 되므로 메시지당 하드웨어 페인스 제로입니다. 파킹 측에서는 프로세스 레벨 `heavy_barrier`(`SYS_membarrier` / `FlushProcessWriteBuffers`)를 한 번 수행합니다.
- 대칭 SC: 양쪽이 퍼블리시와 프로브 사이에 각각 `fence(SeqCst)`를 한 번씩 수행하며, 메시지당 약 7.5ns입니다. 단, 파킹 시 프로세스 레벨 플러시가 필요하지 않습니다.

비대칭 방식은 메시지당 펜스 2개를 절약하며, 그 대가는 실제 파킹 시에만 발생한다. 파킹률이 낮을 때는 더 빠르다(처리량 시나리오 −25% −44%)지만, 파킹이 밀집하면 오히려 1.5~1.6배 열세다(용량 1의 핑퐁 형태). 따라서 유계 엔드포인트의 기본값은: `cap <= ASYNC_SC_MAX_BOUND`(256)이면 SC를, `cap > 256` 및 무계 엔드포인트는 플랫폼 기본 비대칭 프로토콜을 사용한다. `Multiplex`는 스트림마다 자신의 용량에 따라 쪽을 선택한다. `chan/rt_*_park` 시나리오에는 `_asym` 대조 행이, `chan/rt_*_b100` 시나리오에는 `_sc` 대조 행이 있으며, `./tool/benchGuard.js`는 해당 대조 행의 중앙값 비율로 이 규칙의 양 끝을 지킨다.

### 라우팅

`Select::new(mode)`로 선택기를 생성하고, `add`는 `Result<usize, SelectError>`를 반환하며 성공 시 슬롯 번호를 포함합니다. `remove`는 등록을 취소하고, `active_cnt`는 등록된 채널 수를 집계합니다. 동일한 수신 엔드포인트는 선택기 내에서 최대 하나의 슬롯만 차지할 수 있으며, 단일 대기자(SPSC/MPSC) 수신 엔드포인트는 한 번에 하나의 선택기에만 바인딩될 수 있습니다. 이 제약 조건 중 하나라도 위반하면 `SelectError::AlreadySelected`가 반환되고 기존 바인딩은 유지됩니다. 다중 대기자(MPMC) 수신 엔드포인트는 여러 선택기에 의해 공유될 수 있습니다. 선택기는 최대 `sel_state::SLOT_CAP`개의 슬롯만 등록할 수 있으며, 초과 시 `add`는 `SelectError::Full`을 반환합니다. 거부된 `add`는 준비 비트맵을 변경하지 않으며, 등록 비용은 이미 등록된 채널 수와 무관합니다.

블로킹 대기에는 `try_select`, `select`, `select_timeout`을 사용하고; 비동기 대기에는 `select_async`, `select_with_timer`를 사용하며, `select_timeout_async`는 `rt`에서 타이머 휠을 재사용합니다. `SelectMode`의 `Rr`, `Rand`, `Bias`는 다중 채널이 동시에 준비되었을 때의 스캔 순서를 결정합니다.

`SelectToken::slot_idx`로 슬롯 번호를 읽고, `recv`로 해당 수신 엔드에서 메시지를 가져옵니다. 토큰이 소모되지 않고 소각되면 예약된 슬롯이 해제됩니다.

`state`는 선택기와 각 채널이 공유하는 `sel_state::SelState`를 반환합니다. 선택기 자체는 스레드 간에 공유되지 않으므로 다른 스레드에서 이를 통해 대기 상태(`is_waiting_sc`)를 관찰할 수 있습니다.

수신 엔드포인트 유형이 모두 동일할 경우 `TypedSelect`를 사용할 수 있습니다: 시그니처에서 수신 엔드포인트 유형을 고정하며, 런타임에는 `SelectMode::Rr`을 사용하는 `Select`와 동일하게 동작합니다. 슬롯, 비트맵, 동일 유형 스캔 및 웨이크업 프로토콜이 완전히 일치합니다. 타입 매개변수는 컴파일 시점에 이질 수신 엔드포인트를 거부하는 역할만 합니다. 인터페이스는 `Select`와 동일합니다: `add`·`remove`·`active_cnt`·`try_select`·`select`·`select_timeout`·`select_async`·`select_with_timer`. `rt` 하에서는 `select_timeout_async`도 제공합니다. `TypedToken::slot_idx`로 슬롯 인덱스를 조회하고, `recv(&R)`으로 메시지를 가져옵니다.

아래 데모는 `examples/typed_select.rs`에 해당합니다:

```rust
//! 동일한 종류의 채널에서 타입 고정 `TypedSelect`를 사용하는 예시를 보여줍니다.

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

`Multiplex::new()`로 동종 다중 스트림 멀티플렉서를 생성하고, `bounded_tx`, `bounded_tx_with_weight`로 송신 엔드를 연결하여 `MTx`를 반환합니다. 블로킹 드레인은 `try_recv`, `recv`, `recv_timeout`을 사용하고, 비동기 드레인은 `recv_async`, `recv_with_timer`를 사용하며, `recv_timeout_async`는 `rt`에서 타이머 휠을 재사용합니다. 각 채널은 라운드당 최대 가중치 개수만큼 메시지를 드레인하며, `DEFAULT_WEIGHT`는 128입니다.

### 원샷 채널

`oneshot::channel()`은 `(OneshotTx, OneshotRx)`를 반환합니다. 송신 측 `send(self, val)`은 한 번만 호출할 수 있으며, 수신 측은 `try_recv`·`recv`·`recv_timeout`으로 블로킹 읽기를 하거나 직접 `Future`로 사용하거나 `recv_with_timer`를 호출해 비동기 대기할 수 있습니다. `rt`를 활성화하면 `recv_timeout_async`와 `bind_ui_wake`를 제공합니다.

`OneshotPool::new(cap)`는 최대 `cap`개 코어를 캐시하며, `channel()`로 차용하고 완료 후 반환합니다. 후속 요청은 캐시된 코어를 우선 재사용합니다.

### 종결 브로드캐스트

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()`은 `CloseHandle`과 수신 엔드를 반환합니다.

`CloseHandle`은 복제 가능하며, `tx_cnt`는 남은 핸들 수를 반환하고, `close`는 현재 핸들을 명시적으로 소모합니다. 송신 측 핸들의 `is_closed`는 모든 수신 측이 종료되었는지 여부를 알려줍니다. 마지막 핸들이 해제되면 수신 측의 `recv`는 종료 오류를 반환합니다.

### 웨이트그룹

`WaitGroup::new`·`with_data`·`with_threshold`로 웨이트 그룹을 생성합니다. `guard`는 `WaitGuard`를 파생하며, 가드 소멸 시 카운트가 1 감소합니다. `set_threshold`로 웨이크업 임계값을 동적으로 조정합니다. `cnt`·`is_ready`·`data`·`wait`·`wait_timeout`·`wait_async`로 조회 및 대기를 수행하며, `rt`를 활성화하면 `bind_ui_wake`도 제공합니다.

`InlineWaitGroup`은 상수 제네릭으로 임계값을 지정하고, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`를 제공하며, 구조체에 직접 임베드할 수 있습니다.

### 메모리 측정

`examples/mem_audit.rs`는 카운팅 할당기를 설치하여, 각 채널 타입별로 세 가지 정확한 힙 할당 이벤트를 출력합니다: 생성 후, 단일 메시지 송신 후, 그리고 드레인 후에도 보유 중인 스페어 블록.

```sh
cargo run -p hio_chan --example mem_audit
```

인라인 부분은 `size_of`로 별도로 출력합니다. 유한 링과 메시지 블록은 힙 부분이 주를 이루고, 핸들과 차등 레인 배열은 인라인 부분이 주를 이룹니다.

### 통합 연산 및 오류

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`는 제네릭 코드가 동일 계열 엔드포인트를 통합 처리할 수 있게 합니다.

오류는 연산별로 구분됩니다: `TrySendErr`에는 `Full`, `Closed`가 있고, `SendErr`는 수신 엔드 전체가 닫혔음을 의미하며, `SendTimeoutErr`에는 `Timeout`, `Closed`가 있고, `TryRecvErr`에는 `Empty`, `Closed`가 있으며, `RecvErr`는 송신 엔드 전체가 닫혔음을 의미하고, `RecvTimeoutErr`에는 `Timeout`, `Closed`가 있습니다. 송신 실패 오류는 모두 `into_inner`로 메시지를 되찾을 수 있습니다.

## 성능 평가 상세

${ ./bench/detail.md }
