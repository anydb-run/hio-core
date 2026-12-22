# hio_queue

hio 실행 시의 락 없는 큐와 프로세스 간 공유 메모리 구성 요소입니다. 경계 있는 링, 용량 1 전달, 경계 없는 세그먼트 큐, 그리고 공유 메모리 매핑상의 링과 페이징 슬랩을 제공합니다. 깨우기 측에서는 3상태 플래그, 토폴로지 인식 회피, 프로세스 내 주소 대기, 그리고 프로세스 간 futex와 wait-on-address 구동을 제공합니다.

큐 자체는 원자 연산만 사용합니다. 정지와 깨우기는 플랫폼 시스템 호출을 거치며, 주소 대기 원시 연산이 없는 시스템에서는 프로세스 내 조건 변수 버킷 테이블로 대체됩니다. 프로세스 내 링, 단일 슬롯, 세그먼트 큐는 모두 `RawQueue` 인터페이스로 통일되어 선택기와 대기 로직이 구체적인 큐 유형을 구분할 필요가 없습니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 캐시 라인 분리: `CachePad`는 대상 아키텍처의 캐시 라인에 맞춰 정렬하며(x86_64, aarch64, arm64ec, powerpc64는 128바이트), 생산자와 소비자 커서가 서로 다른 라인에 위치하여 위조 공유를 방지합니다.
- 경계 있는 링: `SpscRing`, `MpscRing`, `MpmcRing`의 슬롯 배열은 논리적 용량에 따라 구성되며, 티켓 번호는 매 바퀴마다 사용되지 않는 끝부분 위치를 건너뜁니다. 생산자는 빠른 경로에서 소비자 커서를 읽지 않습니다. `SpscRing`과 `LazySpscRing`은 일괄 푸시와 팝을 지원하며, `MpscRing`은 일괄 팝을 지원합니다. `LazySpscRing`은 첫 번째 쓰기 전까지 슬롯 메모리를 할당하지 않습니다.
- 단일 슬롯 전달: `OneSpsc`는 단일 슬롯과 원자 상태 워드를 사용하며, `OneMpsc`, `OneMpmc`는 이중 슬롯과 티켓 번호를 사용합니다. 논리적 용량은 1로 고정되고, 스토리지는 인라인으로 처리되어 힙 메모리를 할당하지 않습니다.
- 세그먼트 큐: `SpscSeg`, `MpscSeg`, `MpmcSeg`의 용량에 상한이 없으며, 메시지는 블록 단위로 구성됩니다. 읽힌 블록은 예비 풀로 들어가므로 안정 상태에서는 할당자를 반복적으로 호출하지 않습니다.

  블록 내 각 슬롯에는 `WRITE`, `READ`, `DESTROY` 상태가 있으며, 마지막 독자가 전체 블록을 회수합니다.

  생산자는 CAS로 티켓 번호를 할당합니다. 블록 내 마지막 사용 가능한 슬롯을 할당한 생산자는 값을 쓰기 전에 다음 블록을 설치하므로, 소비자가 다음 블록을 찾을 때 이미 회수된 블록을 건너뛰지 않습니다.

  `MpscSeg`의 소비자는 이미 게시된 슬롯만 읽습니다. `MpmcSeg`의 소비자는 먼저 티켓 번호를 할당한 후, 해당 생산자가 값을 쓸 때까지 기다립니다.

  경계 없는 MPMC에는 생산자 스레드별로 분기된 `MpmcShardSeg`도 있습니다. 각 차선은 독립적인 세그먼트 큐이며, 자체 회수 프로토콜을 모두 유지합니다. 생산자와 소비자는 더 이상 동일한 티켓 번호 라인을 두고 경쟁하지 않으며, 소비자는 `used` 비트맵에 따라 사용된 차선만 스캔합니다.

  차선은 필요에 따라 설치되며, 각 차선은 소량의 예비 블록만 캐시합니다. 사용되지 않는 차선에는 메시지 블록이 할당되지 않습니다.
- 깨우기 플래그: `AwakeFlag`는 `IDLE`, `NOTIFIED`, `AWAKE` 세 가지 상태를 유지합니다. `mark_notified`는 대상이 이미 깨어 있는 경우 바로 반환하고, 다른 쪽의 깨우기가 아직 진행 중인 것을 발견하면 먼저 할당이 완료될 때까지 기다리며, 철회 시에는 다시 할당하고 시스템 호출을 시작합니다. `reset_to_idle`은 잠자기 경쟁 중인 깨우기를 반환하여 깨우기 누락을 방지합니다.
- 통일된 수면 게이트: `SleepGate`는 게이트 상태, 캐시 라인 패딩, `light_barrier`/`heavy_barrier` 페어를 한 곳에 모아 선택기, 런타임 코어, UI 루프에서 공유합니다. 상태는 `IDLE`, `ARMED`, `PENDING`, `SIGNALED`입니다. 할당 후에는 먼저 `PENDING`에 머물고, 깨우기에 성공하면 `SIGNALED`로 설정하며, 실패하면 `ARMED`로 돌아갑니다. 따라서 진행 중인 할당을 확인한 쪽은 미전달된 깨우기를 이미 통지된 것으로 오인하지 않고 할당이 완료될 때까지 기다립니다. `AwakeFlag`는 깨우기 실패 시 `NOTIFIED` 비트를 철회하므로 재시도 시 이전 마킹에 차단되지 않습니다.
- 일회성 전달: `oneshot`은 한 번의 `fetch_or`로 값과 깨우기를 게시하며, 수신 측은 한 번의 읽기로 가져갈 수 있습니다. 비동기 웨이커는 인라인으로 저장되어 반복 폴링 시 중복 클로닝이 발생하지 않으며, 비동기 폴링, 비차단 수신, 수신 측 취소, drop 기반 종료를 지원합니다.
- 회피와 정지: `Backoff`와 `BackoffCfg`는 스핀과 양보 두 단계 예산에 따라 진행하며, 기본값은 아키텍처와 사용 가능한 CPU 수에 따라 선택됩니다. `set_cfg`로 전역 구성을 덮어쓸 수 있습니다. `park` 모듈은 프로세스 내 `wait`, `wait_timeout`, `wake_one`, `wake_all`과 비대칭 배리어 쌍을 사용하는 `Doorbell`을 제공합니다.
- 원시 큐 인터페이스: `RawQueue`는 푸시, 팝, 길이 및 용량 조회를 통일합니다. `RawSelectQueue`는 `try_select`로 토큰을 가져오고 `read_token`으로 요소를 이동하며, MPMC 구현은 select 단계에서 슬롯을 점유합니다.
- 공유 메모리 헤더의 레이아웃 지문은 로컬 FNV-1a로 계산하며, 공유 링과 슬랩은 해시 라이브러리를 사용하지 않습니다. `ihash`는 Windows 이름 지정 세마포어 대기 테이블 캐시에만 사용됩니다.
- 프로세스 간 대기: `OsSharedPark`는 [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs)의 `SharedPark`을 구현합니다. macOS는 `os_sync_wait_on_address`를 사용하고, Linux는 `FUTEX_WAIT_BITSET`과 단조 클럭 마감 시간을 사용합니다. `ShmParkTable`과 `ShmParkCtx`는 대기 카운터 테이블을 공유 매핑에 넣고, 매핑 기본 주소를 기준으로 오프셋을 계산합니다.
- 공유 메모리 링과 슬랩: `ShmSpscRing`, `ShmMpscRing`은 내부 포인터를 매핑 기본 주소 대비 바이트 오프셋으로 표현하여, 서로 다른 프로세스의 서로 다른 가상 주소에 부착할 수 있습니다. `ShmPagedSlab`은 고정 페이지, 비트맵, 세대별 seqlock을 사용하여 스냅샷 읽기를 제공합니다.

## 기능 게이트

- `default`: `std`와 `shm`을 동시에 활성화합니다.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc`와 (Windows 대상에만) `ihash`를 함께 활성화합니다. 프로세스 내 주소 대기 및 도어벨(`park`, `Doorbell`, `OsSharedPark`), `oneshot` 일회성 전달, `ShmError`에서 `std::io::Error`로의 변환, 그리고 CPU 수에 따른 회피 구성 감지를 추가합니다. Windows의 이름 지정 세마포어 대기 테이블은 `ihash`를 사용합니다.
- `shm`: `thiserror` 도입. `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` 및 `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` 추가.
- `spin-stats`: `std`를 함께 활성화. 스레드 로컬 백오프 및 인플라이트 읽기 카운터(`spin_stat::Stats`, `take` 및 `record_*`) 추가하여 프로파일링 도구가 대기 시간을 스레드에 귀속할 수 있게 함. 셀렉터 카운터는 `hio_chan::spin_stat`에 위치. 기본적으로 비활성화이며, 활성화 시 각 백오프 단계마다 명령어 몇 개가 추가됨.

`std`를 비활성화(`--no-default-features`)하면 전체 패키지가 `#![no_std]` + `alloc`로 컴파일됨: 프로세스 내 링, 단일 슬롯 큐, 세그먼트 큐, `Backoff`, `AwakeFlag` 및 `ShmParkTable`/`ShmParkCtx`는 여전히 사용 가능하고, 백오프의 양보 단계는 `core::hint::spin_loop()`으로 축소되며, 배리어는 순수 하드웨어 `fence`를 사용. `park`, `Doorbell`, `OsSharedPark` 및 `std::io::Error` 변환은 제거됨. 추가로 `shm`을 비활성화하면 공유 메모리 링, 공유 메모리 슬랩, `ShmError` 및 `thiserror` 의존성이 제거되어 의존성 트리에 `std`, `libc`, `windows-sys`가 포함되지 않음.

## 파일 레이아웃

외부가 경로로 참조하는 구현만 `pub mod`를 유지(`backoff`, `barrier`, `park`, `spin_stat`)하고, 나머지 모듈은 private이며 공개 항목은 crate 루트에서 플랫하게 export.

- `src/lib.rs`: 모듈 선언, 기능 게이트 및 공개 export.
- `src/raw.rs`: `RawQueue` 및 `RawSelectQueue` 트레이트.
- `src/pad.rs`: 캐시 라인 정렬 래퍼 `CachePad`.
- `src/lap.rs`: 유계 링의 티켓 번호 연산 및 슬롯 매핑.
- `src/heap.rs`: glibc 환경에서 힙 수납을 배치화하여 매번 deallocate 시 `malloc_trim`이 트리거되지 않도록 함.
- `src/shm_util.rs`: 공유 영역의 정렬, 레이아웃 계산 및 경계 검증 유틸리티.
- `src/spsc_ring.rs`: 유계 SPSC 링 및 지연 할당 변형.
- `src/mpsc_ring.rs`: 유계 MPSC 링.
- `src/mpmc_ring.rs`: 유계 MPMC 링.
- `src/turn_ring.rs`: `MpscRing`과 `MpmcRing`이 공유하는 티켓 번호 링. 내부 타입이며 대외 export 안 함.
- `src/seg_spare.rs`: 세그먼트 큐의 스페어 블록 풀 `SparePool` 및 블록 프로토콜 `SpareBlock`, 내부 타입.
- `src/one.rs`: 용량 1의 SPSC, MPSC, MPMC 큐.
- `src/seg_spsc.rs`: 무계 SPSC 세그먼트 큐.
- `src/seg_mpsc.rs`: 무계 MPSC 세그먼트 큐, 단일 티켓 번호 체인, 프로듀서 간 글로벌 FIFO.
- `src/seg_shard.rs`: MPSC 및 MPMC 샤드 큐가 공유하는 레인 메커니즘: 스레드 레인 캐시, 지연 설치 테이블, 최초 설치 경쟁, 스페어 블록 회수, 비트맵 스캔 및 파괴(`std` 기능).
- `src/seg_mpsc_shard.rs`: 프로듀서 스레드별 샤드 변형의 무계 MPSC, 각 레인에 독립 `MpscSeg` 하나, 동일 스레드 내 FIFO / 스레드 간 무서열(`std` 기능).
- `src/seg_mpmc.rs`: 무계 MPMC 세그먼트 큐, 단일 티켓 번호 체인, 프로듀서 간 글로벌 FIFO.
- `src/seg_mpmc_shard.rs`: 프로듀서 스레드별 샤드 변형의 무계 MPMC, 각 레인에 독립 `MpmcSeg` 하나, 컨슈머가 모든 레인을 스캔; 동일 스레드 내 FIFO / 스레드 간 무서열(`std` 기능).
- `src/awake.rs`: 3상태 웨이크업 플래그.
- `src/sleep_gate.rs`: 슬립 게이트 `SleepGate`, 인플라이트 클레임 상태 `PENDING` 포함.
- `src/oneshot.rs`: 일회성 단일 값 핸드오프 `OneshotTx`, `OneshotRx` 및 `oneshot`(`std` 기능).
- `src/backoff.rs`: 스핀 및 양보 백오프.
- `src/park.rs`: 프로세스 내 주소 대기, 웨이크업 및 도어벨(`std` 기능).
- `src/barrier.rs`: 웨이크업 경계용 메모리 배리어, 4개 그룹으로 나뉨.
  - 비대칭 페어링: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux에서 expedited `membarrier` 등록 시 핫패스에 하드웨어 펜스 0개, Windows는 `compiler_fence` + 콜드패스 `FlushProcessWriteBuffers`; `light_barrier_free`는 로컬 라이트 하프세그먼트가 하드웨어 펜스를 면제하는지 보고하여 호출자가 두 프로토콜 간에 선택할 수 있게 함.
  - 대칭 SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW 이후 프로브 유틸리티: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - 파킹 펜스: `park_fence`.
- `src/park_shared.rs`: 크로스 프로세스 `SharedPark` 드라이버(`std` 기능) 및 `std` 없이 사용 가능한 공유 대기 테이블.
- `src/shm_ring.rs`: 공유 메모리 SPSC 및 MPSC 링(`shm` 기능).
- `src/shm_slab.rs`: 공유 메모리 페이지드 슬랩(`shm` 기능).
- `src/spin_stat.rs`: 스레드 로컬 백오프 및 인플라이트 읽기 카운터(`spin-stats` 기능).
- `src/error.rs`: `ShmError`(`shm` 기능).

## 사용 및 인터페이스

프로세스 내의 링, 단일 슬롯 및 분할 큐는 모두 `hio_queue::RawQueue`를 구현합니다. 푸시·팝 엔드포인트 메서드는 모두 `unsafe`입니다. 호출자는 각 큐에 허용된 프로듀서·컨슈머 수만 존재하도록 보장해야 합니다. SPSC는 프로듀서 1명·컨슈머 1명, MPSC는 다중 프로듀서·컨슈머 1명, MPMC는 임의의 수를 허용합니다. `len`·`cap`·`is_empty`·`is_full`은 읽기 전용 카운터로 안전하게 공유할 수 있습니다. `MultiProducer`와 `MultiConsumer`는 큐가 다중 프로듀서 또는 컨슈머를 허용함을 나타내는 마커이며, 상위 채널은 이를 근거로 엔드포인트 핸들의 복제를 제한합니다. `LazySpscRing`은 `RawQueue`만 구현합니다. 나머지 경계 링·단일 슬롯 큐·분할 큐는 `RawSelectQueue`도 함께 구현하여 선택기가 2단계로 데이터를 가져갈 수 있도록 합니다.

### 경계 링

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: 이 예시는 유일한 프로듀서이자 컨슈머입니다.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

전체 실행 가능 버전은 `examples/queue_basic.rs`를 참조하십시오(단일 슬롯 전달과 분할 큐도 함께 시연합니다).

`SpscRing::new(cap)`·`LazySpscRing::new(cap)`·`MpscRing::new(cap)`·`MpmcRing::new(cap)`는 논리적 용량이 `cap`인 큐를 생성합니다.

`SpscRing`과 `LazySpscRing`은 `unsafe push_batch`와 `unsafe pop_batch`를 제공하며, `MpscRing`은 `unsafe pop_batch`를 제공합니다(호출자는 유일한 컨슈머여야 합니다). SPSC의 `unsafe pop_batch_mapped`는 매핑 클로저가 패닉하더라도 컨슈머 카운터를 계속 진행시키며, 이미 꺼낸 슬롯은 다시 읽히지 않습니다. 매핑 클로저는 동일한 링을 되돌려 호출할 수 없습니다. `LazySpscRing`은 첫 쓰기 전까지 슬롯 배열을 할당하지 않으며, `is_allocated`가 해당 상태를 보고합니다.

`MpscRing`과 `MpmcRing`은 내부 티켓 링 `TurnRing`을 공유하여 티켓 번호로 슬롯 위치를 결정하고, `Release` 슬롯 스탬프로 요소를 게시하며 비대칭 배리어(프로듀서 측 경량 배리어, 정지 측 중배리어)를 적용합니다. 이는 선택기의 빈 큐 탐지와 짝을 이룹니다. `MpscRing`의 소비 측에서는 자신의 캐시 워드만 쓰며 CAS를 수행하지 않습니다.

### 단일 슬롯 전달 및 분할 큐

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: 이 예시는 유일한 프로듀서이자 컨슈머입니다.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`·`OneMpsc::new()`·`OneMpmc::new()`는 용량 인자를 받지 않으며, 논리적 용량은 1로 고정되고 상태와 슬롯은 구조체 내에 인라인으로 포함됩니다.

`SpscSeg::new()`·`MpscSeg::new()`·`MpmcSeg::new()`는 무한 큐를 생성합니다. `push`는 실패를 반환하지 않지만 `unsafe`이므로 호출자는 유일한 프로듀서여야 하며, `try_pop` 역시 유일한 컨슈머를 요구합니다. `trim_spare`는 스페어 풀의 블록을 해제하고 해제된 블록 수를 반환합니다.

### 웨이크업, 백오프 및 파킹

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// 송신 측: 대상이 이미 깨어 있으면 true를 반환하여 시스템 호출이 불필요합니다. 전송 중인 웨이크업이 아직 확정되지 않으면 스스로 시스템 호출을 시작합니다.
let already_awake = flag.mark_notified();
// 대상 루프: IDLE를 게시하고, 이와 경쟁하는 웨이크업이 존재하는지 반환합니다.
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

전체 실행 가능 버전은 `examples/wake_backoff.rs`를 참조하십시오.

`AwakeFlag`의 `new`는 `AWAKE` 상태를 반환합니다. `set_awake`는 처리 대기 중인 알림을 지우며, `reset_to_idle`은 파킹 전에 `IDLE`를 게시합니다. `mark_notified`는 웨이크업을 기록하고 이번 호출에 시스템 호출이 필요한지 보고합니다. 대상이 깨어 있으면 true를 반환합니다. `NOTIFIED` 비트만 설정된 경우 다른 송신 측의 호출이 아직 전송 중임을 의미하므로, 먼저 경계 스핀으로 양보하며 확정되기를 기다립니다. 대상이 `AWAKE`로 전환되면 전달 완료로 간주하고, 클레임이 철회되면 다시 클레임한 뒤 false를 반환하여 호출자가 시스템 호출을 시작하도록 합니다.

`BackoffCfg::new(spin_limit, yield_limit)`는 예산을 지정합니다. `Backoff::new`는 현재 전역 구성을 사용하고, `with_cfg`는 명시적 구성을 사용하며, `with_profile`은 `HardwareProfile`에서 추론된 스핀·양보 깊이를 인자로 받습니다. `for_selector_wait`는 선택기의 블로킹 대기 시 사용합니다. `spin`·`snooze`·`yield_now`는 시퀀스를 진행시키고, `is_done`은 예산 소진 여부를 보고하며, `reset`은 처음부터 다시 시작합니다. `set_cfg`는 프로세스 수준 구성을 덮어쓰고, `active_cfg`는 현재 적용 중인 구성을 반환합니다.

`hio_queue::park` 모듈의 `wait`·`wait_timeout`·`wake_one`·`wake_all`은 `AtomicU32`를 조작합니다. `Doorbell`은 `arm`·`ring`·`disarm`·`is_armed`·`wait_if_armed`·`park_until`를 제공합니다.

### 원시 큐 인터페이스

`RawQueue`는 `Item`과 `IS_BOUNDED`를 정의하고 다음 메서드를 제공합니다.

- `unsafe try_push_ptr`: 포인터에서 요소를 하나 이동하며, 성공 시 소유권이 큐로 이전됩니다.
- `unsafe try_push`·`unsafe try_push_one`: 값을 기준으로 푸시하며, 실패 시 원래 값을 반환합니다. 호출자는 해당 큐에서 허용된 프로듀서여야 합니다. `try_push_one`은 한 번만 탐지합니다. 링이 가득 차면 즉시 실패하며, 블로킹 송신 측의 풀링 스핀을 실행하지 않으므로, 비동기 송신 및 `try_send`가 자체적으로 재시도 예산을 관리할 수 있습니다.
- `unsafe try_pop`·`unsafe try_pop_final`: 요소를 팝합니다. 호출자는 해당 큐에서 허용된 컨슈머여야 하며, 후자는 대기 및 선택 경로에서 재확인하는 데 사용됩니다.
- `len`·`cap`·`is_empty`·`is_full`: 길이와 용량을 조회합니다. 무한 큐의 `cap`은 `None`을 반환합니다.

`RawSelectQueue`는 `Token`과 `CLAIM_ON_SELECT`를 추가하고 다음을 제공합니다.

- `unsafe try_select`: 다음 읽기 가능한 요소를 선택하여 token을 반환합니다. `CLAIM_ON_SELECT`가 true이면 동시에 슬롯을 점유합니다.
- `unsafe read_token`: token에 따라 요소를 꺼냅니다.
- `unsafe drop_token`: 읽지 않은 슬롯 토큰을 버립니다. `CLAIM_ON_SELECT`가 true일 때 호출해야 합니다.

`MpmcRing`, `OneMpmc`, `MpmcSeg`, `MpmcShardSeg`의 `CLAIM_ON_SELECT`는 true이며, 나머지 구현은 false입니다.

`CachePad<T>`는 값을 캐시 라인에 맞춰 정렬하며, `CachePad::new`로 생성합니다. 공개 필드가 내부 값을 직접 포함합니다.

### 프로세스 간 대기

`OsSharedPark`는 `hio_trait::SharedPark`의 `wait_u32`, `wake_one`, `wake_all`을 구현합니다. macOS는 `dlsym`으로 `os_sync_wait_on_address`를 해석하고, Linux는 `FUTEX_WAIT_BITSET`과 단조 클럭 마감 시간을 사용하며, Miri는 프로세스 내 테이블을 사용합니다. 그 외 시스템은 `Unsupported`를 반환합니다. 프로세스 내 테이블은 주소 해시 기반으로 버킷을 나누며, `wake_one`은 버킷 전체를 깨웁니다. 버킷 내 다른 대기자는 각자의 값을 재확인한 후 다시 대기하며, 주소 충돌로 인한 깨우기 누락은 발생하지 않습니다.

`ShmParkTable<BUCKET>`은 공유 영역 헤더에 위치한 대기 카운트 테이블로, `magic`, `region_hash`, `wait_cnt_li`를 포함합니다. `init_in_place(region_hash)`로 초기화를 완료합니다. 각 버킷의 워드는 순환 epoch를 상위 16비트에, 현재 epoch의 대기 카운트를 하위 16비트에 배치합니다. Windows의 프로세스 간 대기는 `epoch & 15`에 따라 16개의 이름 지정 세마포어를 순환하며, 동일 버킷 내 서로 다른 주소 간에 깨우기 가로채기가 발생하지 않습니다.

`ShmParkCtx::new(table, base_addr)`는 대기 테이블과 현재 프로세스의 매핑 기본 주소를 연결합니다. `rel_offset`은 원자 주소를 매핑 내 오프셋으로 변환합니다. Windows에서 이 컨텍스트는 프로세스 간 대기를 위해 연 이름 지정 세마포어 핸들을 보유하며, 컨텍스트 소멸 시 일괄적으로 `CloseHandle`을 호출하므로 프로세스 수준 영구 캐시는 더 이상 없습니다.

### 공유 메모리 링 및 페이징 구조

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

완전하게 실행 가능한 버전은 `examples/shm_ring.rs`를 참조하십시오.

`ShmSpscRing`과 `ShmMpscRing`의 공유 영역 기본 주소는 최소 128바이트 정렬을 충족해야 하며, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine`은 각각 오프셋 0, 128, 256에 위치합니다. 두 링의 요소 타입은 `Copy`를 요구합니다. `ShmPagedSlab`은 `ShmPlain`을 요구하며, 이는 패딩이 없고 포인터가 없으며 모든 비트 패턴이 유효한 `Copy` 타입을 의미합니다. 스칼라와 배열은 이미 구현되어 있습니다. `usize`와 `isize`는 양쪽이 동일한 워드 폭을 전제로 사용하며, 아키텍처 간 공유 시 고정 폭 타입으로 변경해야 합니다.

`#[repr(C)]` 사용자 정의 구조체는 필드에 패딩이 없을 경우 직접 구현할 수 있습니다.

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: 필드는 패딩 없이 밀착 배치되며, 정수의 모든 비트 패턴이 유효합니다.
unsafe impl ShmPlain for Row {}
```

생성 및 연결:

- `required_byte_len(cap)`는 정확한 바이트 수를 반환합니다.
- `init_in_slice`는 쓰기 가능한 슬라이스 내에서 초기화합니다.
- `unsafe init_raw`는 원시 매핑 포인터 위에서 초기화합니다.
- `unsafe attach_raw`와 `unsafe attach_shm`은 이미 초기화된 매핑에 연결합니다. `attach_shm`은 `hio_trait::ShmRegion`을 인수로 받습니다.

`ShmSpscRing`은 `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`을 제공합니다. `ShmMpscRing`은 `try_push`, `try_pop`, `len`, `is_empty`, `cap`을 제공합니다.

SPSC 링은 생산자와 소비자 상태를 분리하므로, 작업 프로세스 PID당 링 하나씩 사용하는 데 적합합니다. MPSC 링은 생산자 간 상호 신뢰를 가정합니다. 생산자가 `tail`을 할당받은 후 `slot.turn`을 게시하기 전에 충돌하면, 소비자는 해당 미완료 슬롯에서 멈춥니다.

`ShmPagedSlab<T: ShmPlain>`은 고정된 사전 매핑 영역 내에서 슬롯을 할당하며, `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot`, `for_each_live`를 제공합니다.

`update`의 클로저가 panic하면 슬롯은 업데이트 전의 `TAG_LIVE` 상태로 복구됩니다. 페이로드는 덮어쓰여지지 않으므로 기존 핸들은 계속 유효합니다. 이미 할당된 슬롯은 늦게 도착한 `free`로 잘못 지워진 비트맵 비트를 복구합니다.

쓰기 측이 `alloc` 또는 `update` 도중에 충돌하면 해당 슬롯은 영구적으로 쓰기 상태에 머물게 됩니다. `free`, `update`, `try_read_snapshot`은 모두 실패하며, 해당 슬롯은 다시 할당되지 않습니다. 링 측의 충돌 경계는 `src/shm_ring.rs`의 모듈 문서에 기술되어 있고, slab 측의 경계는 이 항목입니다.

슬롯 상태는 `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`로 표시되며, 세대 수가 `SHM_GEN_MAX`에 도달하면 영구적으로 은퇴합니다. `ShmHandle`은 페이지 번호, 슬롯 번호, 세대 수를 패키징하며, `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64`, `from_u64`를 제공합니다.

`ShmError`에는 `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap`, `SlabFull`이 포함됩니다. `ShmSlabHdr`는 내보낸 slab 헤더 구조이며, 슬롯 구조는 외부로 내보내지 않습니다.

## 성능 평가 상세

${ ./bench/detail.md }
