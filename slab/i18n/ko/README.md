# hio_slab

hio 런타임의 저메모리 기반 계층으로, 단일 코어 이벤트 루프에 침입형 대기 체인, 페이징 관리 중인 슬롯, 엣지 백엔드 공유 준비 키, 시그널 구독 슬롯 테이블을 제공합니다.

완료형 시스템 호출은 반환 전까지 버퍼와 플랫폼 구조를 계속 보유하지만, 태스크는 그보다 먼저 취소될 수 있습니다. 스케줄러는 선입선출 순서에 따라 워커를 비우고, 커널이 한 번만 보고한 엣지 이벤트를 사용자 측에 남겨둡니다. 이러한 구조는 모두 단일 코어에 속하며 스레드를 공유하지 않습니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 인트루시브 대기 체인: `LinkNode`는 16바이트를 차지하며, 앞뒤 포인터와 고정 오프셋으로 위치를 찾는다. 리스트는 요소를 소유하지 않으며, `DrainGuard`는 센티널을 사용해 재진입 안전한 FIFO 드레인을 구현한다. 콜백은 센티널 뒤에 계속 enqueue할 수 있다.
- 인플라이트 슬롯: `InFlightSlot`은 정확히 64바이트이고, `SlotCtx`는 오프셋 0에 위치하며, 플랫폼 오버레이 구조는 슬롯 주소를 커널에 직접 전달할 수 있다.
- 고아 페이로드: 취소 시 크기가 24바이트 이하이고 정렬이 8바이트 이하인 페이로드는 인라인으로 저장하고, 나머지 페이로드는 박싱한다. 둘 다 완료가 도착할 때만 해제하며, 소멸은 여전히 소유 코어에서 수행한다.
- 페이징 슬랩: 페이지당 4KB이며 64개의 슬롯을 수용합니다. `hio_trait::BitDir`은 첫 번째 비트맵 워드를 인라인으로 포함하며, 각각 `trailing_zeros`를 한 번씩 사용해 빈 페이지와 빈 슬롯을 찾습니다.
- 적응형 회수: `PagedSlab::reclaim_idle`은 `hio_trait::EwmaWatermark`를 사용해 활성 슬롯 수를 추정하고, 마스크가 모두 채워진 페이지만 해제합니다.
- ABA 방지: 페이지 회수 시 회선 규칙에 따라 `gen_floor`를 진행하고, 새 페이지는 업데이트된 세대에서 시작하므로 지연된 완료는 재사용 슬롯에 영향을 미치지 않습니다.
- 세대별 밀집 슬롯 테이블: `GenSlab<T>`는 `entry_li`로 값을 밀집 저장하며, 빈 인덱스는 연결 리스트로 빈 슬롯 자체에 연결됩니다. `u64` 페이로드 시 슬롯당 16바이트만 사용; 키별 O(1) 파싱. `iter` / `iter_mut`는 키와 함께 순회; 세대가 상한에 도달하면 1로 회선되어 슬롯은 항상 재사용 가능하며, `reset` / `drain`은 각 인덱스마다 독립적인 다음 세대를 유지하고 재건 시 기존 키는 무효화됩니다.
- 플랫 슬롯 테이블: `Slab<T>`는 `u32` 인덱스 기반 주소 지정으로 값을 연속 저장하며, 빈 인덱스는 빈 슬롯 자체에 연결되고, 삽입 시 가장 최근의 빈 공간을 재사용합니다. 핸들은 세대를 포함하지 않으며, 기존 참조 카운트로 보호되는 소유자에게 넘겨지고, 정상 상태에서는 할당이 이루어지지 않습니다.
- 약한 후크 테이블: `WeakHookList<T>`는 약한 후크를 재사용 가능한 강한 핸들 버퍼로 업그레이드하며, 정상 상태 라운드에서는 할당이 이루어지지 않습니다. `take_live` / `give_back`은 콜백이 빌림 범위 외부에서 실행되도록 하고, `has_reclaim`은 빈 루프가 여전히 깨워야 할지 판단하게 합니다.
- 버퍼 복구 가드: `RawGuard`와 각 유형화된 가드는 `hio_trait`에 위치하며, 소멸 시 또는 명시적 복구 시 토큰을 재건합니다. 슬롯 테이블 자체는 버퍼 계약 구현에 의존하지 않습니다.
- 지연 작업 큐: `DeferQueue<O, T>`는 `RefCell`로 해당 코어의 실행 대기 항목을 저장합니다. 핸들이 루프 빌림 중 소멸되면 해제 작업을 다음 라운드로 미룹니다. 비우기 시 먼저 큐 전체를 가져오고, 콜백은 재진입하여 큐에 추가할 수 있습니다.
- 준비 키: `ReadyKey`는 슬롯 인덱스와 세대를 64비트 워드에 압축합니다. `encode` / `decode`는 epoll `udata`, kqueue `udata` 및 완료 키가 공유하는 ABI입니다. `GEN_MAX`와 `READY_PER_SEG`는 세대 상한과 세그먼트별 슬롯 수를 고정합니다.
- 신호 슬롯 테이블: `SignalTable`은 8바이트 `ReadyKey`로 슬롯을 재사용하고, 신호 종류별로 해당 코어의 arm 카운트를 유지하며, 전달 대기 신호·오류·웨이크러를 캐시합니다. 해제는 단 한 번의 조회만으로 가능합니다.
- 이식 가능한 베이스: `#![no_std]` + `alloc`으로 컴파일하며, `hio_trait`를 제외하고 잠금·원자적·코어 간 공유 타입을 일절 도입하지 않습니다. Unix와 Windows에서만 플랫폼 할당과 가상 메모리 커밋을 사용하며, 운영 체제 대상이 없는 경우 전역 할당기로 회귀합니다.
- 페이징 세대 객체 슬롯 테이블: `PagedGenSlab<T>`는 `[MaybeUninit<T>; 64]`, 64비트 점유 비트맵 `occ`, 계층 비트맵 `hole`(`BitDir`)으로 임의의 값 `T`를 저장하여 `Option<T>` 판별자 오버헤드를 제거합니다. `reclaim_idle`과 `PagedSlab`은 EWMA 수위를 공유하며, 급증 부하 후에도 페이지를 즉시 반복적으로 켜고 끄는 대신 유지합니다.
- 컴파일 타임 레이아웃: 핵심 구조체는 `assert_size!`와 `assert_align!`로 바이트 크기와 정렬을 고정한다.

## 기능 게이트

- `std`(기본값): `hio_trait/std`만 전달하며, 호스트 빌드 동작은 변경되지 않습니다.
- 기본 기능을 비활성화하면 crate는 `#![no_std]` + `alloc`으로 컴파일되어 `target_os = "none"`에서도 재사용할 수 있습니다. 플랫폼 가상 메모리 커밋은 전역 할당기로 퇴화합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 내보내기, 공개 타입은 모두 crate 루트에서 임포트한다.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, `DrainGuard`.
- `src/slot.rs`: 64바이트 `InFlightSlot`, 세대 키, 고아 페이로드 컨텍스트.
- `src/paged.rs`: 4KB 페이지, 2단계 비트맵, 페이지 수준 회수.
- `src/paged_gen.rs`: 64슬롯 `[MaybeUninit<T>; 64]` 페이징 세대 슬롯 테이블 `PagedGenSlab<T>` 및 `SlabKey`.
- `src/gen_slab.rs`: 세대 밀집 슬롯 테이블 `GenSlab<T>`.
- `src/slab.rs`: `u32` 인덱스로 주소 지정하는 플랫 슬롯 테이블 `Slab<T>`.
- `src/defer.rs`: 해당 코어의 지연 작업 큐 `DeferQueue` 및 소유자 판별 `DeferOwner`.
- `src/weak_hook.rs`: 약한 훅 테이블 `WeakHookList` 및 유휴 용량 임계값 `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` 및 `READY_PER_SEG`.
- `src/signal.rs`: 신호 구독 슬롯 테이블 `SignalTable` 및 폴링 결과 `SignalPoll`.
- `src/waker.rs`: 단일 슬롯 웨이커 `WakerSlot`, 순수 안전 `Cell<Option<Waker>>`로 스택 상 대기 노드가 빌림 외에서 웨이커를 교체하고 회수합니다.
- `src/weak_hook.rs`: `WeakHookList<T>` 약한 훅 등록 테이블, 트리밍·비우기·유휴 용량 회수 지원.
- `examples/slab_basic.rs`: 전체 실행 가능 데모.

## 사용법과 인터페이스

```rust
//! `hio_slab`의 기본 구성 요소 시연: 침입형 대기 체인 및 페이징 중 슬롯.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// 페이로드가 24바이트를 초과하는 인라인 고아 상한값, `Rc`를 통해 `!Send`로 만듦.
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

/// 고정 오프셋에 링크 노드를 내장한 대기자.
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

// SAFETY: `Waiter`의 전체 수명 주기 동안 `node`는 해당 바이트 오프셋을 유지하고,
// 각 링크된 대기자는 고정된 `Box`에 배치되어 이동하지 않습니다.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // 침입형 체인: 고정된 대기자가 꼬리에서 큐에 추가되고, 가드는 선입선출 순서로 비웁니다.
  // 소멸 시 센티넬을 체인에서 분리합니다.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: 박스화된 대기자는 전체 비우기 기간 동안 고정된 상태를 유지하고,
    // 이 체인에 단 한 번만 링크됩니다.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: 센티넬은 가드가 살아있는 동안 고정된 상태를 유지하며, 초기에는 링크되지 않고,
  // 가드 소멸 시 링크드 리스트가 빌림되지 않습니다.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: 팝된 대기자는 여전히 `waiter_li`가 보유하고 있으며, 그 수명이 루프보다 길어
    // 고정된 상태를 유지합니다.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // 페이징 중 슬롯: 독립 슬롯으로 `arm` 시연. 페이징 슬롯 테이블은 세대 보호 키를 발급하고,
  // 완전히 유휴인 페이지를 회수합니다.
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

  // 버려지는 future는 인라인 버퍼보다 큰 페이로드를 넘깁니다. 슬롯이 이를 박싱하고,
  // 커널이 완료를 알릴 때에만 해제합니다.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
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
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

전체 예시는 [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs)를 참조하세요.

## 인터페이스

### 인트루시브 연결 리스트

`LinkTarget`은 내장된 `LinkNode`의 바이트 오프셋 `NODE_OFFSET`을 표시한다. 값은 한 번 리스트에 들어가면 고정 주소를 유지해야 하며, 데모에서는 `Box`에 pin을 적용해 이를 구현한다.

`IntrusiveList<T>`는 요소를 소유하지 않고 노드 포인터만 다시 쓴다.

- `new` / `is_empty`: 빈 리스트를 생성하고 비어 있는지 판정한다.
- `push_back` / `push_front`: 꼬리 또는 머리에 연결하며, 호출자는 대상이 고정되어 있고 다른 리스트에 연결되어 있지 않음을 보장한다.
- `peek_front`: 체인의 첫 번째 요소를 제거하지 않고 읽습니다.
- `pop_front` / `pop_back`: 리스트에서 분리하고 대상을 반환한다.
- `remove`: 상수 시간에 지정한 대상을 분리하며, 리스트에 연결되어 있지 않으면 `false`를 반환한다.
- `detach_all`: 상수 시간에 전체 리스트를 떼어 가고, 원래 리스트는 비운다.

`DrainGuard::new`는 리스트 꼬리에 센티널을 매단다. `pop_next`는 센티널 앞의 요소를 차례로 반환하고, 가드가 소멸할 때 센티널을 떼어낸다. 드레인 중 콜백은 `push_back` 또는 `remove`만 할 수 있으며, 새 요소는 센티널 뒤에 놓이므로 이번 라운드를 연장하지 않는다.

### 인플라이트 슬롯

`SlotState`는 `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, `OrphanNotif`이다.

`InFlightSlot`은 64바이트로 고정되며, 상태와 고아 표시가 같은 바이트에 압축되어 있다.

- `new`: 지정된 세대 번호의 유휴 슬롯을 생성한다.
- `arm`: 슬롯을 유휴 상태에서 `Submitted`로 전환하고, 작업 유형과 보조 표시를 기록한다.
- `register_waker` / `complete` / `complete_notif`: 웨이커를 등록하고 완료를 적용한다. 2단계 작업은 먼저 `PendingNotif`로 진입하고, 두 번째 단계가 완료되면 웨이크한다.
- `take_result`: 완료 후 결과 코드와 완료 플래그를 꺼낸다.
- `abandon`: 작업이 버려질 때 페이로드를 넘깁니다. 크기가 24바이트 이하이고 정렬이 8바이트 이하인 페이로드는 인라인으로 저장하고, 나머지는 박싱하여 완료가 확인된 후에만 소멸합니다. `(즉시 해제 가능 여부, 정지된 웨이커)`를 반환하며, 웨이커는 호출자에게 반환되어 외부에서 빌린 상태로 소멸됩니다.
- `abandon_keep_ctx`: 커널이 여전히 컨텍스트 덮어쓰기 구조를 보유하고 있을 때 상태만 변경하고 페이로드는 쓰지 않습니다. 마찬가지로 `(즉시 해제 가능 여부, 정지된 웨이커)`를 반환합니다.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: 상태, 표시, 세대 번호를 읽는다.
- `ctx_raw_ptr` / `raw_ctx_ptr`: 컨텍스트의 원시 주소를 가져옵니다. `gen_raw`는 참조를 생성하지 않고 값을 읽습니다.

`SlotCtx`는 32바이트 유니언으로, 오프셋 0은 슬롯 주소와 일치합니다. 페이로드 쓰기, 소멸 및 플랫폼 덮어쓰기 뷰는 모두 `InFlightSlot` 내부에서 처리됩니다.

- `is_inline`: 페이로드를 인라인으로 저장할 수 있는지 판단합니다.

`SlotKey`는 `idx`와 `r#gen`으로 구성되며, `encode` / `decode`는 64비트 워드와 키 사이를 변환한다. `CompleteAction`은 `None`, `Wake`, `ReleaseSlot`이다.

### 페이징 슬래브

`PagedSlab`은 4KB 페이지로 64개의 인플라이트 슬롯을 관리한다. `SLOT_PER_PAGE`는 페이지당 슬롯 수이고, `Page`는 페이지 레이아웃 타입이며, 컴파일 타임에 4096바이트이고 4096 정렬임을 단언한다.

- `new` / `with_min_keep_page`: 테이블을 생성하고 최소 유지 페이지 수를 설정한다.
- `alloc` / `free` / `free_take_waker`: 이미 로드된 슬롯을 할당하여 키를 반환하거나, 키를 기준으로 해제합니다. 취소 경로는 `free_take_waker`를 사용해 정지된 웨이커를 가져와 외부에서 빌린 상태로 소멸시킵니다. 해제 후 키는 순환하며 증가하고, 슬롯은 항상 비어 있는 비트맵으로 돌아옵니다.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: 키로 원시 포인터, 공유 뷰, 독점 뷰를 얻는다. 만료된 키는 `None`을 반환한다.
- `reclaim_idle`: 단조 나노초 시계를 받아 EWMA 목표에 따라 완전히 빈 페이지를 해제하고 페이지 수를 반환한다.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: 활성 슬롯 수, 활성 페이지 수 및 새 페이지 키 시작값입니다.

### 페이징 세대 객체 슬롯 테이블

`PagedGenSlab<T>`는 `[MaybeUninit<T>; 64]`와 비트맵 `occ`, `Page::drop` 소멸 가드, 계층 비트맵 `hole`(`BitDir`)을 결합하여 임의의 객체 `T`를 관리하며, 페이지 단위 회수 시 완전히 비어 있는 페이지를 자동으로 해제합니다.

- `new`: 빈 테이블을 생성합니다.
- `insert` / `try_insert_with`: 슬롯을 할당하고 세대 보호 키 `SlabKey`를 생성합니다. 후자는 생성 기간 동안 미리 정해진 키로 외부 리소스를 바인딩할 수 있으며, 실패 시 리소스 누수 없이 롤백합니다.
- `remove` / `get` / `get_mut`: 키로 세대를 확인한 후 값을 제거하거나 빌립니다. 오래된 세대 키는 `None`을 반환합니다.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: EWMA 수위에 따라 평활화된 필요량을 초과하는 완전히 비어 있는 페이지를 해제하고, 순환 규칙에 따라 `gen_floor`를 진행하여 ABA를 방지합니다. 후자는 추가로 호출자에게 반환된 페이지 인덱스를 알립니다.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: 활성 값을 순회하고, 규모와 하위 페이지 수를 조회합니다.

### 세대별 밀집 슬롯 테이블

`GenSlab<T>`는 인덱스 순서대로 값을 밀집 저장하고, 비어 있는 인덱스는 빈 슬롯 자체로 연결합니다. 검색 시 키 상한 확인과 상태 비교를 한 번씩만 수행합니다.

- `new` / `with_gen` / `with_gen_max`: 테이블을 생성하며, 새 슬롯의 세대 하한 또는 순환 상한을 설정할 수 있습니다. 하한이나 상한이 `1..=GEN_MAX` 범위에 없거나 하한이 상한보다 높으면 호출 지점에서 panic하고, 상수 호출 시에는 컴파일 시점에 오류가 발생합니다.
- `insert` / `remove`: 값을 삽입하고 키를 반환하거나, 키로 값을 가져옵니다. 키의 세대 번호가 일치하지 않으면 `remove`는 `None`을 반환합니다.
- `get` / `get_mut` / `contains`: 키로 활성 값을 파싱합니다. 만료된 키와 테이블 외부 인덱스는 모두 `None`을 반환합니다.
- `iter` / `iter_mut`: 키와 함께 활성 값을 순회합니다.
- `len` / `is_empty` / `slot_cnt`: 활성 값의 개수, 비어 있는지 여부 및 할당된 슬롯 수입니다.
- `reset` / `drain`: 슬롯 배열을 비우고 해제하며, 각 인덱스에 대해 독립적인 다음 세대를 기록합니다(인덱스별로 사용되며, 아직 재건되지 않은 후면부는 해당 인덱스가 재건될 때까지 유지됨). 재설정 전까지 유효했던 키는 해당 인덱스가 처음 재건될 때 무효화됩니다.

키가 `GEN_MAX`에 도달하면 1로 순환하므로, 슬롯은 항상 재사용 가능하며 세대가 고갈되어 누수되지 않습니다.

### 플랫 슬롯 테이블

`Slab<T>`는 `u32` 인덱스 순서대로 값을 밀집 저장하고, 비어 있는 인덱스는 빈 슬롯 자체로 연결합니다. 핸들은 세대를 포함하지 않으며, 소유자 자신의 참조 카운트로 재사용 안전성을 보장합니다.

- `new`: 빈 테이블을 생성합니다.
- `insert` / `remove`: 값을 바인딩하여 인덱스를 반환하거나, 인덱스로 값을 가져옵니다. 무효화된 인덱스는 `None`을 반환합니다.
- `get` / `get_mut`: 인덱스로 활성 값을 파싱합니다.
- `clear`: 모든 값을 해제하고 슬롯을 비어 있는 테이블로 반환합니다.
- `len` / `is_empty` / `slot_cnt`: 활성 값의 개수, 비어 있는지 여부 및 할당된 슬롯 수입니다.

### 지연 작업 큐

`DeferOwner`는 큐 항목의 소유자를 판정합니다. `Weak<T>`는 강 참조 카운트가 0이 되면 무효화되고, `Rc<T>`는 항상 활성 상태이며, `()`는 소유자를 구분하지 않음을 의미합니다. `is_alive` / `same_owner`는 항목 제거 및 비우기 시 사용됩니다.

`DeferQueue<O, T>`는 `(소유자, 항목)`을 저장하며, `Cell<bool>`로 비어 있지 않은 상태를 복제하여 큐를 빌리지 않고도 비어 있는지 확인할 수 있습니다.

- `new`: 할당 없이 빈 큐를 생성합니다.
- `push`: 지정된 소유자에게 항목을 추가합니다.
- `is_empty` / `len`: 큐가 비어 있는지 여부 및 실제 항목 수입니다.
- `retain_other`: 지정된 소유자의 항목을 버리고, 동일한 스레드의 다른 루프에 있는 항목은 유지합니다. 루프 종료 시 사용됩니다.
- `drain_with`: 큐 전체를 꺼내어 활성 소유자에 대해 항목별로 콜백을 실행합니다. 콜백 내에서 다시 `push`할 수 있으며, 새 항목은 다음 라운드에 처리됩니다.
- `take_all`: 모든 항목(소유자가 이미 무효화된 항목 포함)을 가져옵니다.

### 약한 훅 테이블

`WeakHookList<T: ?Sized>`는 `Weak`로 훅을 등록하며, `Weak<dyn Trait>`를 지원합니다. 소유자의 수명을 연장하지 않으며, 강 참조 버퍼는 라운드를 넘어 재사용됩니다. 목록이 비어 있고 용량이 `IDLE_CAP`(8)을 초과할 때만 해제됩니다.

- `new`: 할당 없이 빈 테이블을 생성합니다.
- `register` / `register_rc`: 각각 `Weak<T>` 또는 `&Rc<T>`로부터 등록합니다.
- `is_empty` / `len`: 등록된 항목 수(이미 무효화된 항목 포함).
- `take_live` / `give_back`: 활성 훅을 임시 버퍼로 업그레이드하고 빌림이 종료되면 반환합니다. 콜백은 이 두 단계 사이에서 안전하게 루프에 재진입할 수 있습니다.
- `drain_with`: 내부에서 업그레이드, 실행 및 반환을 일괄 처리하며, 콜백 실행 중에는 재진입을 허용하지 않습니다.
- `has_reclaim`(`T: ReclaimHook` 요구): 활성 훅 중 하나라도 회수 가능한 메모리를 보유하고 있는지 확인하여 유휴 루프가 회수 작업을 계속할지 결정하는 데 사용합니다.
- `has_idle_capacity` / `reclaim_idle`: `IDLE_CAP` 기준 초과 버퍼를 보고하고 해제합니다. `has_idle_capacity_with`와 `reclaim_idle_with`는 사용자 지정 임계값을 허용합니다.
- `clear`: 모든 훅과 버퍼를 폐기합니다.

### 준비 키

`ReadyKey`는 `idx`와 `r#gen`으로 구성되며, `encode` / `decode`는 64비트 워드와 키 간에 변환합니다. epoll의 `udata`, kqueue의 `udata` 및 완료 키에서 공유되는 ABI입니다.

- `new`: 슬롯 인덱스와 코드를 패키징합니다.
- `encode` / `decode`: `u64`와 키 간에 변환하며, 코드는 상위 32비트에 배치됩니다.
- `GEN_MAX`: 코드 상한(2³¹ − 1)입니다. 도달하면 1로 되돌려 전달을 이어가며, 슬롯은 폐기되지 않습니다.
- `READY_PER_SEG`: 세그먼트당 64개 준비 슬롯으로, 백엔드가 슬롯 배열을 직접 할당할 때 사용합니다.

`SignalTable`은 신호 구독 슬롯을 저장하며, `open` / `release` / `poll_next` / `clear_waker`는 모두 8바이트 `ReadyKey`를 사용합니다. `release`는 한 번의 조회로 검증 및 해제를 완료하고, `poll_next`는 먼저 캐시된 신호를 전달한 뒤 오류를 전달하며, 마지막으로 워커를 등록하고 `Pending`을 반환합니다.

## 성능 평가 상세 정보

${ ./bench/detail.md }
