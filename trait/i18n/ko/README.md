[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio 런타임의 순수 계약 레이어로, 버퍼 이관, 분산-집중, 데이터 배치 처리, 하드웨어 토폴로지, 크로스 코어 웨이크업 및 플랫폼·프로토콜·파일 드라이버 인터페이스를 포괄한다.

완료형 시스템 콜 진행 중에도 버퍼를 계속 보유해야 하므로 `IoBuf`는 버퍼를 소유권 토큰과 커널이 필요한 주소·길이에 분해하고, 콜 반환 후 토큰으로 원상복원한다.

동일 레이아웃 토큰은 기존 힙 버퍼를 직접 재작성하며, 분해와 복원에 추가 할당이 발생하지 않는다. 토큰 레이아웃이 다르면 독립 토큰 테이블로 전환하고, 전개 시 분해된 요소를 복원한다.

## 핵심 특징

- 외부 의존성 제로: 표준 라이브러리만 사용하며, 오류와 진단은 직접 구현하여 상위 레이어에 투명하게 전달한다.
- 단일 버퍼 추가 할당 제로: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` 및 사용자 정의 고정 길이 프레임의 분해는 소유권 이관만 수행한다.
- 컨테이너 인플레이스 재작성: `Vec<B>`와 `Box<[B]>`는 토큰과 요소가 동일 레이아웃일 때 기존 힙 버퍼를 직접 재작성하고, 레이아웃이 다르면 별도 토큰 테이블을 할당한다. 분해 도중 패닉 전개 시 이미 생성된 토큰을 복원하며, 요소가 누출되지 않는다.
- 플랫폼 분기 제로: 플랫폼 조건 컴파일이 어디에도 나타나지 않으며, 탐지·코어 바인딩·웨이크업은 각 시스템 백엔드가 구현한다.
- 단일 경로 내보내기: 모든 공개 타입은 crate 루트에서 직접 임포트하며, 예: `hio_trait::UdpBatch`.
- 컴파일 타임 레이아웃 어셜전: `assert_size!`와 `assert_align!`로 주요 구조의 바이트 크기와 정렬을 고정한다.

## 사용법과 인터페이스

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

완전한 예제는 [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) 참고.

## 인터페이스

버퍼, 분산-집중 및 배치 처리 트레이트는 모두 `unsafe`: 구현자는 참조 기간 중 주소가 안정적이어야 하고, 토큰이 할당 소유권을 완전히 보유해야 한다.

### 버퍼 이관

`IoBuf` 읽기 전용 버퍼.

- `as_init`: 초기화된 접두사.
- `buf_ptr` / `buf_len` / `is_empty`: 접두사의 주소, 길이 및 빈 확인.
- `into_raw`: 소유권 토큰, 주소, 길이에 분해.
- `from_raw`: 토큰으로 버퍼를 복원하며, 읽기/쓰기 두 분해 경로에서 생성된 토큰 모두 수용.

`IoBufMut` 쓰기 가능 버퍼, `IoBuf`와 `SetLen` 상속.

- `as_uninit`: 전체 용량의 미초기화 뷰.
- `buf_mut_ptr` / `buf_cap`: 쓰기 가능 주소와 총 용량.
- `into_raw_mut`: 토큰, 쓰기 가능 주소, 전체 용량에 분해.

`SetLen` 가시적인 초기화 길이를 조정.

- `set_len`: 새 길이가 용량을 초과할 수 없으며, 해당 바이트는 이미 초기화되어 있어야 한다. 여유 용량이 없는 버퍼는 전체가 가시 상태를 유지.

`IoBuf`는 `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]`, `&'static str`에 구현; `IoBufMut`와 `SetLen`은 앞 세 가지만 구현.

### 분산-집중

`IoSliceRaw`와 `IoSliceMutRaw`는 대응하는 `iovec`의 `#[repr(C)]` 테이블 엔트리이며, 각자 빈 엔트리 상수 `EMPTY`를 제공; `WSABUF` 레이아웃은 다르므로 필드별 변환 필요.

`IoVecBuf` 읽기 전용 버퍼 벡터.

- `vec_len` / `total_len`: 요소 수와 초기화 길이 합계.
- `into_raw_vec`: `min(vec_len, dst_li.len())`개 엔트리를 작성하고, 작성 수를 반환.
- `from_raw`: 토큰으로 컨테이너를 복원.

`IoVecBufMut` 쓰기 가능 버퍼 벡터.

- `vec_len` / `total_cap`: 요소 수와 용량 합계.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())`개 쓰기 가능 엔트리를 작성.
- `from_raw`: 토큰으로 컨테이너를 복원.
- `set_vec_len`: 순서대로 총 길이를 배정하고, 이후 요소를 영으로 설정.

`[B; N]`은 토큰을 스택에 배치; `Vec<B>`와 `Box<[B]>`는 토큰과 요소가 동일 레이아웃이면 인플레이스 재작성, 레이아웃이 다르면 별도 토큰 테이블 생성.

### 데이터 배치 처리

`UdpBatch` 단일 호출에 전송되는 데이터그램 배치.

- `batch_len` / `batch_cap`: 현재 데이터그램 수와 최대 슬롯 수.
- `into_raw_batch`: 페이로드 엔트리와 대상 주소를 동시에 작성하며, 작성 수는 `batch_len`, 페이로드 테이블, 주소 테이블 세 값 중 최솟값.
- `from_raw_batch`: 토큰으로 배치를 복원.

`UdpBatchMut` 단일 호출에 수신되는 데이터그램 배치.

- `batch_len` / `batch_cap`: 슬롯 수와 최대 슬롯 수.
- `into_raw_mut_batch`: 쓰기 가능 페이로드 엔트리를 작성.
- `from_raw_mut_batch`: 토큰으로 배치를 복원.
- `set_batch_len`: 순서대로 메타데이터를 적용하고, 미보고 꼬리 슬롯은 영으로 설정, `batch_len`은 변경하지 않음.

`UdpPktMeta` 개별 데이터그램의 완료 메타데이터.

- `addr`: 수신 시 소스 주소 또는 전송 시 대상 주소.
- `len`: 페이로드 길이.
- `gso_seg`: 수신 사이드 오프로드가 보고한 세그먼트 바이트 크기이며, 세그먼트 수가 아님.
- `ecn`: 데이터그램의 명시적 혼잡 알림 비트.

### 하드웨어 토폴로지와 코어 바인딩

`Topology`는 프로세스가 사용할 수 있는 논리 코어를 설명하고, 배치 전략에 따라 바인딩 대상 코어를 선택.

- `probe`: 로컬 토폴로지 탐지.
- `allowed_cpu_li`: 프로세스가 실행 가능한 코어 부분집합, 컨테이너 `cpuset`과 `taskset` 제한 반영 완료.
- `select_core_li`: `Placement`에 따라 최대 `cnt`개 코어를 선택; `cnt`가 0이거나 가용 집합이 비면 빈 테이블 반환.
- `pin_current` / `pin_verify`: 현재 스레드를 지정 코어에 바인딩하고, 다시 읽어서 검증.

`Placement` 기본값 `PerfCoreFirst`: 먼저 전체 성능 코어의 주 스레드를 채택하고, 다음 효율 코어의 주 스레드를 채택, 마지막으로 두 유형 코어의 SMT 형제 스레드를 보충; `Auto`는 물리 코어를 먼저 채우고 형제 코어를 사용하며, 성능/효율 코어 구분 없음; `PinList`는 호출자 순서를 유지하고 가용 집합 외의 번호는 제거, 중복 번호는 최초 출현만 유지.

`CpuInfo`는 `id`, `kind`(`Perf` / `Eff`), `numa`, `smt_group` 기록; 동일 물리 코어의 스레드는 `smt_group` 공유. `CoreId`와 `NumaId`는 대응하는 식별자 타입.

### 크로스 코어 웨이크업과 소멸 티켓

각 코어가 자신의 `!Send` 작업 상태를 독점하며, 이종 코어와 외부 스레드는 이를 해제할 수 없음. `DropTicket`은 포인터와 해제 함수를 생성 코어로만 회송하고, 해당 코어 스레드가 실행.

- `RemoteWake`: `wake`가 대상 코어 이벤트 루프를 중단; `wake_from_core`는 기본 `wake`로 전달되며, 백엔드는 직접 전달 경로로 특화 가능.
- `DropReturn::send_ticket`: 프로듀서가 티켓을 대상 코어로 회송; 실패 시 티켓을 되받아 재시도하거나 소유자 코어가 도달 가능할 때까지 해제 보류.
- `WakeSink`: 대상 코어 측 티켓 큐, `drop_return`이 프로듀서 핸들을 취득, `drain_ticket_li`가 개별 실행 후 수량 반환, `has_pending`이 메인 루프가 배출 필요 여부 판단에 사용; 클로저는 반드시 티켓을 실행하거나 보유해야 하며, 버리면 해당 티켓이 보호하는 할당이 누출됨.
- `DropTicket`: 불안전한 `new`로 포인터와 해제 함수를 포장, `exec_on_owner`가 소유자 코어에서 실행; `Copy`도 `Drop`도 아니며, 동일 티켓 두 번 실행 불가, 버림은 명시적 누출이며, 잘못된 스레드에서 조용히 해제하는 게 아님.

### 플랫폼과 공용 네트워킹

`Platform`은 백엔드를 한 번 선택하고, `Topo`, `Wake`, `Driver`를 연관.

- `probe_topo`: 하드웨어 토폴로지 탐지.
- `new_driver`: `DriverCfg`에 따라 이벤트 루프 드라이버와 웨이크 핸들 생성, 드라이버는 `Rc`로 반환되고 생성 스레드에 잔류.

`IoDriver`는 단일 코어 스레드가 구동.

- `flush_submit`: 대기열 조작을 제출하고 커널에 전달한 수량 반환; 매 라운드 제출량은 `submit_all`이 결정.
- `submit_wait`: 먼저 제출 후 완료 대기, `None`은 완료·웨이크업·신호까지 대기, `Some`은 대기 시간 제한.
- `reclaim_idle`: 유휴 회수 훅, 약 1초 간격, 기본 구현은 빈.
- `local_wake`: 해당 루프의 웨이크 핸들 취득.

`DriverCfg`는 링 용량을 기술하며, 백엔드 간 공용.

- 기본값: `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult`는 완료 큐가 제출 큐 대비 배수이며, 1 초과 시 루프 혼잡 시 도달하는 완료 흡수.
- `fixed_fd_cap`가 0이면 설명자 고정 등록이 비활성화되고, 백엔드는 조작별 설명자 제출로 회귀.
- `submit_all`이 true면 매 라운드 대기 조작 전부 제출, 아니면 분할 제출.

`NetDriver`는 `IoDriver` 위에서 핸들과 버퍼 풀만 약정.

- 연관 타입: 스레드 간 이동 가능한 `UnboundSock`, 드라이버가 보유하는 `Sock`와 `BufPool`, 풀에서 꺼낸 `ManagedBuf`.
- `sock_open` / `sock_adopt`: 전자는 드라이버 스레드에서 미등록 핸들을 열어 설정하고 `UnboundSock` 반환, 스레드 간 이동 가능; 후자는 대상 코어 스레드에서 인수하며, 각 핸들은 단 한 번만 인수.
- `sock_from_std_tcp` / `sock_from_std_udp`: 이미 연결 또는 바인딩된 표준 라이브러리 핸들을 인수하며, 설명자를 다시 열지 않음.
- `buf_pool_new`: `buf_cap`개의 `buf_len` 바이트 버퍼 풀 생성.
- `sock_close`: 핸들 닫기, 커널이 설명자를 해제한 후 완료.
- `sock_drop`：동기 해체 계약, 기본적으로 핸들을 직접 폐기. 상층 해체는 이를 통해 호출 스레드에서 할당 없이 해제하며, 태스크를 대기열에 넣지 않고 이벤트 루프 실행을 요구하지도 않음; 백엔드는 오버라이드하여 등록표 또는 준비 슬롯을 즉시 반환할 수 있음.

`Domain`은 `V4` / `V6`, `from_addr`는 주소로 패밀리 판별. `SockType`은 `Stream` / `Dgram`. `SockCfg`는 열기 시 옵션 기술: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf`, `v6_only`, 기본 모두 끄거나 `None`이며 시스템이 결정.

### 직교 프로토콜과 파일 드라이버

`TcpDriver`는 `NetDriver` 위에서 바이트 스트림 조작 제공.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: 미등록 핸들과 대당 주소 반환, 핸들은 나중에 `sock_adopt`로 인수.
- `tcp_connect` / `tcp_connect_with`: 후자는 핸드셰이크 중 첫 페이로드 구간을 포함할 수 있으며, 포함 불가한 백엔드는 연결 완료 후 전송.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: 마지막은 풀에서 직접 `ManagedBuf`를 회수하며, 바이트 수를 반환하지 않음.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: 제로카피 불가 시 일반 전송으로 회귀하며, 커널에 전달한 바이트 수를 반환, 미복사 보장 없음.
- `tcp_shutdown`: `Shutdown`으로 반쪽 닫기 또는 전체 닫기.

`AsDriverSock<D>`는 소켓 래핑에서 드라이버와 핸들 노출: `driver`는 `&Rc<D>` 반환, `driver_sock`는 `&D::Sock` 반환.

`KtlsKey`는 커널 TLS 오프로드의 키 자료 저장: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt`, `seq`; `key_slice` / `iv_slice`는 유효 바이트만 반환; `Debug`는 키를 숨김; 소멸 시 volatile write로 영화. `KtlsVersion`은 `Tls12` / `Tls13`, `KtlsCipher`은 `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd`는 선택적 오프로드 제공: 기본 `ktls_raw_fd`는 `None` 반환, `install_ktls`는 미지원 반환, `&T`와 `&mut T` 자동 전달.

`UdpDriver`는 비동기와 논블로킹 두 경로 동시 제공.

- `udp_bind` / `udp_connect` / `udp_local_addr`; 연결 후 더 저렴한 연결형 데이터그램 호출 사용 가능.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: 백엔드가 수용 후 무시 가능; `gso_max_seg`는 세그먼트당 페이로드 바이트 수이며, 1이면 사용 불가.
- `udp_recv_from` / `udp_send_to`: 단일 데이터그램.
- `udp_recv_batch` / `udp_send_batch`: 데이터그램 수를 반환하며, 바이트 수가 아님.
- `udp_send_gso`: `seg_size`로 연속 세그먼트 분할하며, 페이로드 총 바이트 수 반환, 세그먼트 수가 아님.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: 한 번만 시도하며, `WouldBlock` 또는 `EAGAIN`에서만 `None` 반환.

`UdsDriver`는 경로로 로컬 스트림 통일.

- `uds_bind`: 리스닝 핸들 생성·바인딩, 드라이버가 직접 보유.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: 메시지를 송수신할 때 네이티브 핸들 목록을 원자적으로 전달합니다.

`WatchDriver`와 `MountWatchDriver`는 시스템 모니터링과 볼륨 마운트 변경을 동일한 이벤트 루프에 통합합니다.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit`, `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close`와 `mount_list`(`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver`와 `TtyDriver`는 크로스 플랫폼 프로세스 스폰 및 터미널 모드 계약을 제공하며, 이 중 `ProcSignal`은 `Interrupt`, `Terminate`, `Kill`, `Suspend`, `Resume`을 포함합니다.

`FsDriver`는 `IoDriver` 위에서 파일과 디렉터리 조작 제공.

- `direct_supported`: 기본 `false`; true면 호출方才가 `OpenOpt::direct` 시도.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: 핸들 소모, 닫고 다시 사용하면 컴파일 오류.
- `file_drop`：동기 해체 계약, 기본적으로 핸들을 직접 폐기. `File` 해체 시 이를 통해 호출 스레드에서 할당 없이 해제하며, `file_close`와 이중 트랙을 구성; 백엔드는 오버라이드하여 설명자와 잠금 상태를 동기적으로 반환할 수 있음.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt`는 열기 옵션 기술: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache`, `mode`, 기본 권한 요청 없음, `mode` 기본 `0o666`. 백엔드가 `direct` 미충족 시 열기 실패, 조용히 버퍼링하지 않음; `no_cache`는 무시 가능.

`SyncMode`은 `Data`, `Barrier`, `Full`이며, 후자가 가장 강력, 장치가 약하면 얻을 수 있는 가장 강력한 플러시를 실행하고 성공 보고. `Advise`은 `DontNeed`, `Sequential`, `Random`.

`FileStat`은 `size`, `is_file`, `is_dir`, `mtime_ns` 포함, 수정 시간은 부호 있는 나노초로, 시초 이전일 수 있음. `DirEntry`은 `name`, `is_file`, `is_dir` 포함, `name_str`은 이름이 UTF-8이 아니면 `None` 반환.

`AsDriverFile<D>`은 `driver`와 `driver_file` 노출. `SendFileDriver`는 `TcpDriver`와 `FsDriver` 동시 요구하며, `send_file_raw`는 파일 구간을 스트림 핸들로 전송, 전송 바이트 수 반환.

### 스트림 트레이트와 스케줄링 훅

스트림 트레이트는 소유권만 대여하며, 반환하는 future는 모두 `Send` 제약이 없고, `use<..>`이 빌로우를 정확히 포착하므로 래핑 타입이 `.await`를 넘겨 `&mut` 보유 가능.

`AsyncReadRent`는 소유 버퍼에 순차 읽기.

- `read`: 성공 시 `Ok(n)`은 `0..=buf_cap()`에 위치하며, 버퍼는 이 `n` 바이트를 초기화 접두사로 가짐; `Ok(0)`은 입력 종료 또는 용량 미제공.
- `read_vec`: 요소 간 순서대로 작성, 연결된 버퍼에 한 번 `read` 수행과 동등.
- `&mut T` 자동 전달.

`AsyncWriteRent`는 소유 버퍼에서 순차 쓰기.

- `write`: 한 호출에 최대 1회 제출, 짧은 카운트는 정상; `Ok(0)`은 버퍼 빈 또는 수신 측이 더 이상 수락하지 않음.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` 자동 전달.

`AsyncReadAtRent`는 `&self`로 오프셋에서 읽기, 파일 커서를 진행하지 않음; `&T`와 `&mut T` 모두 전달.

`AsyncWriteAtRent`는 `&mut self`로 오프셋에서 쓰기, 교차 방지 위해 독점; `&mut T` 전달.

`AsyncReadManaged`는 읽기 전용 윈도우 대여, 바이트별 복사 회피.

- `fill_buf`: 즉시 읽을 수 있는 윈도우 반환, 빈 윈도우는 입력 종료, 대여 기간 중 스트림 재이동 불가.
- `consume`: 이전 윈도우 머릿부분에서 `amt` 바이트 소진; 해당 윈도우 길이를 초과할 수 없으며, 구현은 절단 또는 패닉 가능.
- `&mut T` 자동 전달.

`LocalSpawn`은 소속 코어에 박싱 작업 대기열 등록, 작업은 `Send` 제약 없음, `Rc`와 `RefCell` 등 싱글스레드 상태 포착 가능; `&T`와 `Rc<T>` 전달.

`Clock`은 소속 코어에서 단조 나노초 읽기, 기점이 임의이며, 동일 시계와만 비교 가능; `&T`와 `Rc<T>` 전달.

`ReclaimHook`은 루프의 저주파 유휴 회수 구독, `on_reclaim`이 `now_ns` 수신 후 훅이 해제 상태량 결정; 메서드는 `&self` 채택, `Rc<dyn ReclaimHook>`로 직접 등록 가능; `&T`와 `Rc<T>` 전달.

### 오류와 결과

`BufResult<T, B>`는 `(io::Result<T>, B)`이며, 실패해도 버퍼를 함께 반환, `let (res, buf)`로 직접 구조체 분해 가능.

`TraitError`는 `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }`, `InvalidArg`를 커버하며, `io::Error`로 변환 가능: `Io`는 원통 전달, 나머지 변형은 각각 `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData`, `InvalidInput`으로 매핑.

`assert_size!`는 컴파일 타임에 바이트 크기 고정: `assert_size!(T, 64)`은 정확히 64, `assert_size!(T <= 24)`은 24 초과만 금지.

`assert_align!`는 컴파일 타임에 정렬 고정: `assert_align!(T, 64)`은 정렬이 정확히 64 바이트 요구.
