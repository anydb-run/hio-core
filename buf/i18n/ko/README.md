# hio_buf

hio 런타임의 버퍼 기반 계층으로, 단일 코어 이벤트 루프에 정렬 저장, 컴팩트 뷰, 비원자적 로컬 소유자, 페이지 정렬 페이지 블록 풀, 박싱 없는 읽기/쓰기 컴포저를 제공합니다.

완료형 읽기/쓰기 호출은 커널이 버퍼를 보유하는 동안 사용자 모드는 독점 포인터를 남겨서는 안 되며, 반환 후 버퍼는 원상 그대로 반환되어야 합니다. `hio_buf`는 이러한 제약을 타입으로 고정합니다: 주소는 수명 주기 내 안정적이며, 소유권은 전체적으로 이관 후 재구성되며, 실패나 취소 시에도 할당이 누출되지 않습니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 인계 시 별칭 잔류 없음: 토큰은 전체 블록 소유자를 보유하고, 커널 사용 기간 동안 dangling 참조가 없습니다.
- 주소 안정: 인라인 페이로드를 커널에 넘기기 전 공유 블록으로 승격하고, 토큰을 옮기더라도 포인터가 무효화되지 않습니다.
- 컴팩트 뷰: 오프셋을 `u32`로 저장하여 반복 분할 시 추가 할당이 일어나지 않습니다.
- 원자적이지 않은 카운트: 단일 코어 내 일반 정수로 소유자 수를 관리하여 원자 지시문을 피합니다.
- 컴팩트 가변 소유자: `LocalBufMut`는 마커가 붙은 `Backing`으로 "생 할당"과 "공유 헤더"를 32바이트 이내로 압축하여, 프런티어 회수에 별도 베이스 주소 필드가 더 이상 필요하지 않습니다.
- 단일 할당 동결: `LocalBufMut::with_shared_cap`가 헤더와 페이로드를 직접 할당하고, 이후 `freeze`는 기존 헤더만 이관하여 두 번째 할당을 생략합니다.
- 활성 블록 통계: `BufPool::total_live_block_cnt`가 다섯 개 크기 클래스의 사용 중 블록 수를 집계합니다.
- 풀링 제로 카피: 동결 시 소유권만 이전하며, 블록은 마지막 뷰가 해제될 때 반환됩니다. 헤더는 풀 내에서 캐시되어 재사용되므로 안정 상태에서 동결 시 할당이 발생하지 않습니다.
- 컴팩트 풀링 핸들: `PooledBuf`와 `ManagedBuf`는 고정 24바이트이며, 길이와 등급, 슬롯 마커를 하나의 `u32`에 압축합니다.
- 유휴 회수: 활성 고수위에 따라 매핑을 해제하거나 상주 페이지를 인플레이스로 폐기하는지를 결정합니다.
- 페이지 크기 통일: `page_byte`는 프로세스 기본 페이지를 읽고, `io_align`은 기본 페이지와 `ALIGN_4K` 중 큰 값을 취하며, `page_round_up` / `page_round_down`은 페이지 블록 매핑과 회수 스팬에 사용됩니다. Apple Silicon의 16 KiB 페이지가 4 KiB로 취급되지 않습니다.
- 실패 시 버퍼 손실 없음: 조합기는 오류와 버퍼를 함께 반환합니다.
- 기본 `no_std` + `alloc`: OS 없는 대상에서도 컴파일 가능하고, `std`는 표준 라이브러리 에러 변환만 추가합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 내보내기. 모든 공개 타입은 crate 루트에서 가져옵니다.
- `src/error.rs`: `BufError`와 `io::Error`로의 변환.
- `src/sys.rs`: 비공개 시스템 호출과 페이지 크기 캐시, 대용량 페이지 힌트, 페이지 블록 매핑 및 해제, 상주 페이지 폐기.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K`와 `AlignedBuf`.
- `src/slice.rs`: `Slice` 및 읽기/쓰기 양쪽의 분할 확장 트레이트 `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` 및 토큰 `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` 및 `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool`과 `ManagedBuf`, 네트워크 백엔드의 관리형 수신 버퍼 재사용에 사용됩니다. `new`는 생성 시 `buf_len`을 크기 클래스로 해석하여 캐시하고, `acquire`는 해당 등급으로 바로 블록을 대여하며, 최대 등급을 초과하면 미지지를 보고합니다.
- `src/comb.rs`: 4개의 조합기 트레이트, `copy_managed`와 `copy_managed_pooled`.
- `examples/buf_basic.rs`: 완전한 실행 가능한 데모.

## 사용 및 인터페이스

```rust
//! `hio_buf`의 핵심 검토: 정렬 저장과 컴팩트 뷰, 비원자적 로컬 소유자,
//! 페이지 정렬 페이지 블록 풀, 그리고 대여형 스트림 컴포저,
//! 전체가 샤딩 시뮬레이션 전송 위의 간단한 단일 파일 실행기로 구동됩니다.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// 현재 스레드에서 `fut`를 완료까지 구동합니다.
///
/// 아래 각 시뮬레이션 전송은 웨이크업을 기다리지 않고 종료하므로, 하나의 비바리가 충분합니다.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// 샤딩 소스: 단일 `read`가 최대 `frag` 바이트를 내어줍니다.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: 아래 복사는 정확히 `0..take`를 초기화하며, `set_len`이 동일한 범위를 게시합니다.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: 페이로드 내 `pos`부터 `take`개의 가독 바이트가 있으며,
    // 대상 버퍼가 `buf_cap()`개의 가쓰 바이트를 보유합니다.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: 위의 복사가 정확히 앞의 `take`개 바이트를 초기화했습니다.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// 샤딩 목적지: 단일 `write`가 최대 `frag` 바이트를 수락합니다.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: 분할 후 각 소유 버퍼가 유효한 테이블 항목 하나에 대응하며,
      // `take`가 여전히 해당 가독 구간 내에 있습니다.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw`는 이번 호출에서 유일하게 복원되지 않은 토큰입니다.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// 관리형 소스: `fill_buf`가 최대 `frag` 바이트의 윈도우를 대여합니다.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // 정렬 저장과 컴팩트 뷰. `slice_mut`가 가쓰 윈도우를 열고,
  // `read_exact`가 이를 채우고, `into_inner`가 소유자를 반환한 후 `slice`
  // 는 초기화된 접두사를 읽으며, 2차 할당이 발생하지 않습니다.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // 두 소유 버퍼를 단일 산재-집산 벡터로 병합하여 단일 호출에 사용합니다.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // 로컬 소유자. 동결된 접두사와 동결된 꼬리가 동일한 할당을 공유하며,
  // 슬라이싱은 복사를 생성하지 않고, 블록이 유일한 소유자가 될 때 회수됩니다.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // 페이지 블록 풀. 가장 작은 적합 등급의 블록 하나를 가져와 샤딩 읽기로 채우고 복사 없이 동결합니다.
  // 동결 뷰 해체 시 블록이 반환되며, 유휴 페이지 블록 영역은 다음 트림 시 언매핑됩니다.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // 대여형 컴포저. `read_exact`가 샤딩 소스를 채우고, `write_all`이 샤딩 목적지를 비우고,
  // `copy_managed_pooled`가 관리형 리더의 윈도우가 동일한 풀 블록을 통과하도록 합니다.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

완전한 실행 가능 데모는 [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs)를 참조하세요.

## 인터페이스

### 정렬 저장

`AlignedBuf`의 시작 주소를 `ALIGN_4K`(4096 바이트)에 정렬하고, 구조체는 24바이트를 차지하며 직접 읽기/쓰기에 사용합니다. 전체 블록 할당을 독점하며 스레드 간 이동을 할 수 있지만, 쓰기 가능 바이트를 공유하지는 않습니다.

- `try_with_cap` / `with_cap`: `cap` 바이트를 할당하고, 가시 길이는 0입니다. 레이아웃으로 표현할 수 없는 경우 전자는 `BufError::CapOverflow`를 반환하고, 후자는 직접 패닉합니다.
- `with_zeroed`: `cap` 바이트를 할당하고 제로 초기화하며, 가시 길이는 용량과 같습니다.
- `from_slice`: `src`를 할당하고 복사하며, 가시 길이는 슬라이스 길이와 같습니다.
- `cap` / `len` / `is_empty`: 용량, 가시 길이, 비어 있음 여부 확인.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: 첫 바이트 주소와 가시 접두어.
- `clear` / `truncate` / `set_len`: 모든 바이트를 숨기거나, 잘라내거나, 가시적 길이를 조정합니다. `set_len`은 `unsafe`이므로 호출자는 새 길이가 용량을 초과하지 않도록 보장해야 합니다.

빈 값은 주소가 `ALIGN_4K`인 dangling 포인터를 사용하며, 제로 길이 슬라이스는 여전히 합법적입니다. `Deref`, `AsRef`, `AsMut` 모두 가시 접두어를 가리킵니다. `IoBuf` 토큰은 주소, 용량, 길이이고, `IoBufMut`는 추가로 전체 용량을 커널에 넘깁니다.

### 컴팩트 뷰

`Slice<B>`는 하위 버퍼 위에 `start..end`를 저장하며, 두 오프셋을 `u32`로 압축합니다. `Slice<Vec<u8>>`는 64비트 대상에서 정확히 32바이트, 32비트 대상에서 20바이트이며, 재스라이싱 시 할당이 발생하지 않습니다.

- `Slice::new` / `new_mut`: 각각 초기화된 접두어와 쓰기 가능 용량 기준으로 범위를 검사합니다. 범위를 벗어날 경우 `BufError::SliceOutOfBound`를 반환하고, 끝 오프셋이 `u32`에 들어가지 못하면 `CapOverflow`를 반환합니다.
- `into_inner` / `as_inner` / `as_inner_mut`: 소유자를 가져오거나 빌려옵니다. 후자는 뷰에서 벗어납니다.
- `start` / `end` / `range`: 기반 버퍼에서 뷰의 절대 오프셋.
- `flatten`: 두 레이어 뷰를 한 레이어로 병합하고, 오프셋은 가장 바깥쪽 버퍼 기준입니다.
- `IoBufExt::try_slice` / `slice`: 각 읽기 전용 버퍼에서 뷰를 잘라냅니다. `slice`는 범위를 벗어나면 패닉합니다.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: 각 쓰기 가능 버퍼에서 쓰기 가능 뷰를 잘라냅니다.

`Slice`는 `IoBuf`, `IoBufMut`, `SetLen`을 구현합니다: 분해 시 기반 주소를 가시 시작점으로 전진시키고, 토큰은 전체 블록 할당을 보유하며, 복원 시 토큰으로 동일 뷰를 재구성합니다.

### 이중 세그먼트 벡터

`IoPair<A, B>`는 두 버퍼의 튜플이며, 필드가 공개되어 한 번의 호출로 두 세그먼트를 제출할 수 있습니다.

- `new` / `into_inner`: 두 소유자를 랩핑하거나 가져옵니다.
- `IoVecBuf`: `vec_len`은 항상 2이며, `total_len`은 두 초기화 길이의 합이고, `into_raw_vec`은 최대 두 항목을 작성합니다.
- `IoVecBufMut`: `total_cap`은 두 용량의 합이며, `into_raw_mut_vec`은 최대 두 쓰기 가능 항목을 작성하고, `set_vec_len`은 먼저 첫 번째 세그먼트를 채운 후 두 번째에 할당합니다.

첫 번째 버퍼를 분해한 후 가드가 먼저 토큰을 보유하고, 두 번째 분해 시 패닉이 발생하면 가드가 첫 번째를 복원하여 누출도, 이중 해제도 방지합니다.

### 로컬 소유자

`LocalBuf`와 `LocalBufMut`는 하나의 코어에만 속하며, 참조 카운트는 `Cell<u32>`에 있고, 타입은 `Send`도 `Sync`도 아닙니다.

`LocalBuf`에는 세 가지 저장 방식이 있습니다: `INLINE_CAP`(23바이트)을 넘지 않는 페이로드는 값 내부에 저장됩니다; 정적 페이로드는 `&'static [u8]`을 빌립니다; 더 큰 페이로드는 공유 블록에 들어갑니다. 공유 블록에는 두 가지 헤더가 있습니다: 일반 블록은 16바이트 `RcShared`와 페이로드를 같은 할당에 함께 배치하고, 분리 헤더 `DetachedShared`는 별도로 할당되어 정확한 크기의 원시 블록을 가리킵니다. `LocalBuf`만 `Clone`을 구현합니다: 인라인 페이로드는 바이트 단위로 복사되고, 정적 페이로드는 공유되며, 공유 블록은 하나 증가합니다.

`LocalBuf`는 `Deref<Target = [u8]>`와 `AsRef<[u8]>`를 구현하고, `LocalBufMut`는 추가로 `DerefMut`와 `AsMut<[u8]>`를 구현합니다.

- `INLINE_CAP`: 인라인 페이로드 상한, 상수 23.
- `new` / `from_static`: 빈 값은 할당하지 않고, 정적 페이로드는 복사하지 않습니다.
- `copy_from_slice`: 페일로드를 인라인 값 또는 일반 공유 블록으로 복제한다.
- `from_vec`: `INLINE_CAP`를 초과하지 않는 페일로드는 인라인으로 복제하고, 더 큰 페일로드는 `Vec`의 힙 할당을 직접 인수하며 복제나 재할당하지 않고, 빈 벡터는 일반 복제로 처리한 뒤 자체 해제한다.
- `len` / `is_empty` / `as_slice`: 가시 바이트.
- `slice`: 인라인 페이로드는 새 인라인 값으로 복제하고, 정적 및 공유 블록은 제로 복사 공유하며, 공유 블록은 먼저 증가 후 포인터를 전진시킵니다.
- `split_to` / `split_off`: 지정된 위치에서 가시 바이트를 둘로 나누며, 공유 블록은 참조만 증가하고 포인터를 이동하고, 인라인 페이로드는 인플레이스로 복사합니다.
- `try_into_mut`: 페일로드가 일반 공유 블록 또는 분리 헤드 블록이고 `ref_cnt == 1`일 때만 성공한다; 인라인, 정적, 다른 소유자가 여전히 존재하는 경우, 풀 블록은 모두 원형으로 반환한다. 분리 헤드 블록은 헤드를 동시 탈착하여 원래 베이스 주소와 용량으로 헤드가 없는 가변 버퍼로 복원한다. 성공 시 `len > 0`이면 `ptr`부터 블록 끝까지 모두 쓰기와며, `len == 0`이면 접두부를 즉시 회수한다.

`LocalBuf`의 `IoBuf::into_raw`는 비어 있지 않은 인라인 페이로드를 먼저 공유 블록으로 승격하고, 토큰을 옮기면 커널에 넘긴 주소가 무효화되지 않습니다. 빈 인라인은 길이가 0인 dangling 주소를 반환합니다. 토큰 `LocalRaw`는 원래 값을 전체 보유하며, `from_raw`는 바로 가져옵니다.

`LocalBufMut`에는 인라인 경로가 없고 `Clone`도 구현하지 않는다: `with_cap`는 `cap > 0`일 때 정확히 `cap`바이트의 헤드 없는 raw 블록을 직접 할당하고 어떠한 헤드도 추가하지 않으므로, 4 KiB 요청은 할당기의 4 KiB 크기 클래스를 정확히 명중한다; `cap == 0`은 `new`와 동일하게 할당하지 않는다. 독점 소멸 시 raw 블록을 직접 해제한다.

- `new` / `with_cap` / `with_shared_cap`: 빈 값을 생성하거나, 정확히 `cap` 바이트의 원시 블록을 할당하거나, 공유 헤더와 페이로드를 한 번에 할당해 이후 `freeze`가 바로 인계할 수 있도록 합니다.
- `len` / `cap` / `is_empty` / `remaining_mut`: 가시 길이, 용량, 비어 있음 여부, 남은 쓰기 가능 영역.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: 가시 바이트의 읽기/쓰기 및 길이 조정. `set_len`은 `unsafe`입니다.
- `clear`: 모든 바이트를 숨기고, 유일한 소유자인 경우 블록 앞에 비워진 접두어 분량을 용량에 다시 반영합니다. 분리된 헤드 블록은 동시에 헤더에서 분리되어 헤드 없는 상태로 복원됩니다.
- `reserve`: 남은 용량이 충분하면 할당하지 않습니다. 유일한 소유자이고 전체 블록 용량이 충분하면 접두어를 블록 앞쪽으로 되돌려 접두어를 회수합니다. 그렇지 않으면 새로운 빈 블록을 할당하고, 용량은 `len + additional`, `GROW_MIN`(64), 기존 용량의 2배 중 최대값을 취한 뒤 접두어를 복사합니다.
- `put_slice` / `put_u8`: 먼저 공간을 확보한 후 추가합니다.
- `split_to_frozen` / `freeze`: 앞 `at`바이트 또는 전체 범위를 읽기 전용 `LocalBuf`로 동결하며, 가변 값과 동일한 블록을 공유하되 범위가 겹치지 않는다; 헤드 없는 블록은 첫 공유 시 분리 헤드를 보충하고, `freeze`는 `INLINE_CAP`를 초과하지 않는 페일로드에 대해 인라인 복제로 전환하고 raw 블록을 해제한다.

`LocalMutRaw`는 커널에 넘기는 토큰입니다. `LocalBufMut`의 `into_raw`는 가시 접두어를 넘기고, `into_raw_mut`는 전체 용량을 넘깁니다.

### 페이지 크기와 정렬

`ALIGN_4K`(4096)는 직접 I/O의 최소 정렬일 뿐이며, 커널 기본 페이지와 같지 않습니다. Apple Silicon의 기본 페이지는 16 KiB이고, 일부 arm64 Linux는 64 KiB입니다. `PageArena`의 매핑 길이, `discard_range`의 회수 스팬, 그리고 백엔드의 `F_NOCACHE`/직접쓰기 오프셋은 모두 기본 페이지 기준으로 계산해야 합니다.

- `page_byte`: 현재 프로세스의 기본 페이지. Unix에서는 `sysconf(_SC_PAGESIZE)`로 해석합니다. `feature = "std"` 시 `OnceLock`으로 한 번만 캐시하고, `no_std + alloc` 빌드에서는 매 쿼리마다 조회하며 `OnceLock`을 사용하지 않습니다. Windows, Miri, 베어메탈 대상에서는 `ALIGN_4K`로 폴백합니다.
- `io_align`: `ALIGN_4K.max(page_byte())`. 직접 I/O와 디스크립터 레벨 캐시리스 전송이 동일한 그라눌러티를 사용합니다.
- `page_round_up` / `page_round_down`: 길이를 위로/아래로 기본 페이지 정수 배에 반올림합니다. 위로 반올림 시 오버플로우하면 `usize::MAX`로 포화하고, 할당이 필요할 경우 여전히 레이아웃 체크가 거부합니다.
- `PageArena`: `try_new`는 용량을 위로 기본 페이지 정수 배에 반올림하고, `len`은 항상 기본 페이지의 정수 배입니다. `discard_range`는 안쪽으로만 기본 페이지 정수 배까지 축소하며, 페이지를 넘는 범위가 살아있는 서브페이지 데이터를 손상시키지 않습니다.

### 페이지 블록 풀

`SizeClass`는 5단계 블록 크기이고, `CLASS_CNT`는 5입니다.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size`는 각각 1, 2, 4, 16, 64 KB입니다.
- `block_per_arena`: 앞 세 단계는 페이지 블록 영역당 64블록, `K16`은 32블록, `K64`는 16블록입니다.
- `arena_byte_len`: 블록 크기 × 블록 수, 항상 4KB의 정수배입니다.
- `for_size`: 해당 크기를 담을 수 있는 최소 단계. 0 또는 64KB 초과 시 `None`을 반환합니다.

`PoolCfg`는 회수 정책을 설명하며, `new`의 기본값은 페이지 블록 영역을 보존하지 않고, 연속 두 번의 유휴 틱 후에야 회수합니다.

- `with_min_keep_arena` / `min_keep_arena`: 각 단계의 유휴 상태에서 최소로 유지하는 페이지 블록 영역 수.
- `with_idle_tick_min` / `idle_tick_min`: 회수를 허용하기까지 연속 유휴 상태가 유지되어야 하는 틱 수.

`BufPool`은 단일 코어 내에서 5단계 페이지 블록 영역을 보유하고, 각 페이지 블록 영역은 커널에서 직접 매핑되며, 블록 상태는 `u64` 비트맵에 압축됩니다: 처음 64개 페이지 블록 영역의 가용 비트는 버킷에 인라인되고, 그 외는 보조 비트맵에 배치합니다. 할당과 반환은 인라인 핫 패스이며, 반환 시에는 오직 페이지 블록 영역이 전체 상태에서 빈 블록 포함 상태로 전환될 때만 가용 비트를 기록하고, 그 외에는 비트맵을 건드리지 않습니다. 버킷 상태는 `UnsafeCell`에 보관하며, 각 연산은 동일 호출 내에서 한 번만 배타적 빌로우를 획득한 직후 즉시 종료하므로 빌로우 충돌도 발생하지 않고 `RefCell`의 런타임 검사 비용도 들지 않습니다. `handle_cnt`는 구조체의 첫 필드에 위치하여 `Rc` 카운트와 첫 버킷의 핫 필드와 함께 첫 캐시 라인을 공유하며, 반환 경로는 이를 먼저 읽은 뒤 빈 상태에 접근할지를 결정합니다.

- `new` / `with_cfg` / `cfg`: 풀을 생성하고 정책을 읽거나 설정합니다.
- `alloc` / `alloc_for`: 지정된 단계 또는 최소 수용 가능한 크기의 블록을 빌려줍니다. 후자는 0과 초대형 크기에 대해 `None`을 반환합니다.
- `trim_idle_rss`: 단조 나노초 값을 입력받아 정수 지수 가중 이동 평균으로 고수위를 추정하며, 유휴 페이지 블록 영역의 매핑을 해제하거나 상주 페이지를 제자리에서 폐기하고 캐시된 동결 헤더를 동시에 해제하여 회수된 양을 반환합니다.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: 단일 등급 또는 전체 활성 블록, 매핑된 페이지 블록 영역 및 매핑된 바이트 수.
- 복제는 핸들 카운트만 증가합니다. 마지막 핸들이 해제되면, 완전히 유휴인 페이지 블록 영역은 즉시 매핑이 해제되고, 활성인 페이지 블록 영역은 마지막 블록이 반환될 때 자체 해체됩니다.
- `PoolInner`가 `ReclaimHook`을 구현하며, `BufPool`의 `on_reclaim`은 `trim_idle_rss`로 전달됩니다. `has_reclaim`의 판단 기준은 `trim_idle_rss`의 정상 상태 여유량과 일치합니다. 정상 상태에서 유지되고 이미 폐기된 상주 페이지의 페이지 블록 영역은 회수 가능 대상이 아니므로, 유휴 루프는 장시간 휴면할 수 있습니다.
- `reclaim_weak`: 공유 풀 상태에 바인딩된 `Weak<dyn ReclaimHook>`을 반환합니다. 훅은 페이지 블록 영역과 함께 수명 주기를 가지며, 드라이버가 회수 훅을 등록할 때 `Weak`만을 위해 존재하는 `Rc<BufPool>`을 별도로 유지할 필요가 없습니다.

`PooledBuf`는 빌려준 쓰기 가능 블록입니다. 해체, 동결 또는 토큰 해제는 모두 블록을 페이지 블록 영역으로 반환합니다.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: 가시 길이, 블록 크기, 단계, 길이 조정.
- `as_slice` / `as_mut_slice` / `set_len`: 가시 바이트 및 `unsafe` 길이 조정.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: 전체 블록의 초기화되지 않은 뷰와 첫 바이트 주소를 제공하며, `len`에 의한 절단에 영향을 받지 않습니다. headroom/tailroom을 유지하는 호출자는 `len`이 0일 때도 기본 주소를 자체 캐시하지 않고 임의 오프셋에 직접 접근할 수 있습니다. `as_uninit_mut`는 `unsafe` 메서드이므로 호출자는 가시적 접두사가 초기화된 상태를 유지해야 합니다.
- `open_mut`: 필요에 따라 가시 길이를 `offset + need`까지 확장하고 쓰기 가능한 슬라이스를 반환하며, 이미 전체 블록으로 초기화된 블록의 중복 제로화를 건너뜁니다. 오직 미초기화 뷰를 통해 전체 블록 쓰기 의미를 손상시킨 적 있을 때에만 필요에 따라 말미의 미작성 영역을 제로화합니다.
- `freeze`: 가시적 바이트를 `LocalBuf`로 동결하고, 헤더를 사용자 정의 해제 콜백을 가진 블록 헤더로 교체합니다. 헤더는 풀 캐시에서 가져오며, 마지막 뷰가 소멸될 때 반환되어 캐시에 저장되므로 안정 상태에서 동결 및 해제 시 모두 할당이 발생하지 않습니다. 풀 핸들이 모두 해제되더라도 블록은 올바른 페이지 블록 영역으로 반환되며, null 값은 즉시 반환됩니다.
- `IoBuf`, `IoBufMut`, `SetLen`을 구현합니다. 토큰 `PooledRaw`는 전체 블록을 보유합니다.

### 조합기

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt`는 모든 해당 스트림에 대해 자동 구현되며, 네이티브 `impl Future`를 반환하고 박싱하지 않습니다.

- `read_exact`: `0..buf_cap()`을 채운다; 첫 패스에서 버퍼를 스트림에 직접 전달하고 `Slice`를 감싸지 않으며, 채우면 즉시 반환하고, 부분 읽기 또는 `Interrupted`일 때만 재계속 루프로 들어간다; 용량이 0이면 즉시 성공하고, `u32::MAX`를 초과하면 전달 전 거부한다; 소스가 미리 종료되면 `UnexpectedEof`를 보고, 스트림이 버퍼를 축소하면 `InvalidData`를 보고한다.
- `write_all`: 초기화된 접두부 전체를 쓴다; 첫 패스도 동일하게 버퍼를 직접 전달하고 한 번에 쓰면 즉시 반환한다; 수신 측이 한 바이트도 받지 않으면 `WriteZero`를 보고한다.
- `write_vec_all`: `total_len`에 따라 전체 벡터를 작성하고, 부분 작성 후 내부 커서가 수락된 바이트를 숨겨 다음 라운드에서 올바른 위치에서 이어서 작성합니다. `(결과, 수락 바이트 수, 원 벡터)`를 반환하며, 실패 시에도 작성된 접두사를 제공하여 호출자가 전체 구간을 재실행할 수 있는지 판단합니다.
- `write_pair_all`: `IoPair`를 통해 두 개의 버퍼를 한 번에 제출합니다. 전송 계층에서 바이트를 전혀 수용하지 않고 `Unsupported`로 분산·집결 쓰기를 거부하면, 자동으로 두 번의 순차적 `write_all`로 대체하여 두 버퍼를 원상대로 반환합니다.
- `read_exact_at`: `&self`로 `off`부터 연속 위치 지정 읽기를 수행하고, 오프셋은 진행에 따라 전진합니다. 오프셋 합산이 `u64`를 초과하면 `BufError::OffsetOverflow`를 보고합니다.
- `write_all_at`: `&self`를 기준으로 위치를 지정해 초기화된 전체 프리픽스에 쓰며, 동일한 핸들에서 서로 겹치지 않는 구간에 동시 쓰기를 허용합니다.

각 메서드가 오류를 발생하면 버퍼가 오류와 함께 반환됩니다.

### 관리형 복사

`copy_managed`와 `copy_managed_pooled`는 관리형 리더가 각 빌림 창을 쓰기 측에 쓰는 것을 처리합니다. 창은 먼저 임시 영역으로 복사한 후 `consume`으로 폐기하고, 그 다음에 쓰기를 제출하므로, 쓰기는 리더의 링 버퍼를 빌리지 않습니다.

- 둘은 동일한 루프를 공유합니다: 스테이징 용량이 현재 윈도우에 부족할 때만 재획득하고, 그렇지 않으면 재사용합니다. 윈도우는 먼저 스테이징에 raw 복사 후 `set_len`을 하고, `consume`으로 퇴역합니다.
- `copy_managed`: 첫 라운드에서 고정 64 KB의 헤더리스 `LocalBufMut` 스테이징을 할당합니다.
- `copy_managed_pooled`: 첫 라운드에서 창 크기에 따라 풀에서 최소 수용 가능한 블록을 받고, 창이 커지면 `K64`까지 상승하며, 모든 단계를 초과하면 `InvalidInput`을 보고합니다. 임시 블록은 풀에서 왔고, 실패나 취소 시 즉시 반환됩니다.
- 둘 다 쓰기 측가 받아들인 바이트 총 수를 반환하며, 카운트가 `u64`를 초과하면 `InvalidData`를 보고합니다.

두 메서드의 차이는 임시 영역의 출처에 있습니다: 전자는 자체 힙 블록을 생성하고, 후자는 풀 블록을 재사용합니다.

### 특성과 컴파일 게이팅

기본적으로 `std` 활성화. 비활성화 시 `#![no_std]` + `alloc`로 컴파일하여 `aarch64-unknown-none`, `x86_64-unknown-none` 등 OS 없는 대상에서 사용할 수 있습니다.

- `default = ["std"]`: 호스트 동작을 유지합니다.
- `std`: `std::io::Error` 변환만 추가하고, `hio_trait/std`와 `thiserror/std`를 그대로 전달합니다.
- Unix의 `libc` 의존성은 기본 특성을 비활성화하므로, `--no-default-features`의 `#![no_std]` 빌드가 사용 가능합니다.

`std`가 없어도 `BufError`는 `hio_trait::IoError`로 변환할 수 있으며, `std::io::Error` 변환만 게이팅됩니다. 베어메탈 대상의 페이지 블록 할당은 글로벌 할당기의 `alloc_zeroed`를 사용하고, 해제는 `dealloc`을 사용하며, `discard_chunk`는 `false`를 반환합니다.

### 오류

`BufError`에는 `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` 세 가지 변종이 있습니다. `std` 활성화 시 `io::Error` 변환은 모두 `InvalidInput`으로 매핑되며, 어떤 특성 조합에서든 `hio_trait::IoError`로 변환 가능합니다.

## 성능 평가 상세

${ ./bench/detail.md }
