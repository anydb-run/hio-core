# hio_macro

hio 프로세스 매크로 crate. `async fn`을 바로 실행 가능한 엔트리포인트 또는 테스트로 조립합니다.

매크로는 컴파일 타임에 속성과 함수 서명을 파싱하고 동기 랩 함수로 전개합니다: 내부에는 원래 비동기 함수 본문을 유지하고, 외부에서는 코어 수와 실행 모드에 따라 런타임을 구성하여 구동합니다. 속성 또는 서명이 유효하지 않으면, 매크로가 오류가 발생한 토큰 위치에 `compile_error!`를 생성합니다.

## 핵심 특징

- 외부 매크로 라이브러리를 도입하지 않음: 토큰 분석과 재귀 하향 파싱은 표준 라이브러리 `proc_macro`만 사용하며, `syn`, `quote` 등의 라이브러리에 의존하지 않습니다.
- 파서 독립 테스트 가능: `src/parse/`는 제네릭으로 스팬과 원시 토큰을 추상화하며, 테스트는 `tests/parse.rs`에 위치해 `proc_macro` 서버 없이 실행됩니다.
- 컴파일 타임 속성 파싱: `core_cnt`, `mode`, `mock`, `crate`를 항목별로 검증하며, 중복, 미지, 또는 값이 유효하지 않은 속성은 해당 토큰에서 오류를 보고합니다.
- 싱글코어와 대칭 멀티코어: `master`는 하나의 조정 코어에서 future를 구동하고 결과를 그대로 반환하며, `each`는 각 코어에 future를 하나씩 실행하여 각 코어의 결과를 집계합니다.
- 시뮬레이션 드라이버 테스트: `mock = true`이면 결정론적 `hio_mock::MockDriver`로 대체되어 OS 스케줄러에 영향을 주지 않고 테스트를 실행할 수 있습니다.

## 파일 구조

- `src/lib.rs`: `main`과 `test` 두 개의 속성 매크로 엔트리포인트, 그리고 토큰 보존, 코드 스니펫 출력 및 전개 로직.
- `src/parse/`: 순수 Rust 재귀 하향 파서. `mod.rs`는 토큰 모델과 공용 헬퍼를 정의하고, `attr.rs`는 속성 인자를 파싱하며, `item.rs`는 `async fn`을 파싱합니다. 외부에는 속성 구성 `AttrCfg`, 함수 설명 `FnSpec`, 스팬이 포함된 오류 `ParseErr`를 제공합니다.

## 사용법 및 인터페이스

`#[hio::main]`과 `#[hio::test]`는 [hio](https://docs.rs/hio) 패사드 crate에서 기본 활성화된 `macro` 피처 하에 재수출됩니다. `hio_macro::main`, `hio_macro::test`를 직접 작성해도 됩니다.

두 매크로 모두 `async fn`에만 적용되며, 컨텍스트 인자는 최대 1개만 허용합니다. 제네릭 인자, `where` 절, `self` 리시버, `const`, `unsafe`, `extern` 수정자는 지원하지 않습니다.

`#[hio::test]`는 `#[test]`가 없을 때 자동으로 추가하고, 호출자가 이미 가지고 있는 속성과 가시성은 유지하므로 `#[should_panic]`도 여전히 작동합니다.

### 속성 인자

- `core_cnt = N`：양의 정수 코어 수로, 10진수, `0x`, `0o`, `0b` 접두사와 밑줄 구분자를 지원합니다. `mode = "each"`에서만 사용되며, `master` 모드에서 `N`을 입력하면 바로 오류가 발생합니다.
- `core_cnt = "all"`：플랫폼 토폴로지에서 허용하는 모든 논리 코어를 사용합니다. `mode = "each"`에서만 사용되며, `master` 모드에서는 바로 오류가 발생합니다.
- `core_cnt = "p_core"`: 성능 코어를 우선 사용하며, 성능 코어가 없으면 허용된 모든 코어로 대체합니다. `master`에서는 이를 코어 바인딩에만 사용하며, 코어 수는 항상 1입니다.
- `mode = "master"`: 기본 모드. 하나의 조정 코어가 하나의 future를 구동하고 반환 값을 그대로 반환합니다.
- `mode = "each"`: 각 코어가 future를 하나씩 실행하고 0번 코어의 값을 반환합니다. 반환 유형이 리터럴 `Result<...>`인 경우, 어떤 코어가 `Err`를 반환하면 전체적으로 해당 오류가 반환되며, 타입 별명은 인식에 포함되지 않습니다.
- `mock = true` 또는 단독 `mock`: `#[hio::test]`에만 사용되며, `hio_mock::MockDriver`로 대체됩니다. 테스트 crate는 [hio_mock](https://docs.rs/hio_mock)에 직접 의존해야 합니다. `mode = "each"` 또는 `core_cnt`와 동시에 사용할 수 없습니다.
- `mock = false`: 시뮬레이션 드라이버를 명시적으로 끄고 플랫폼 런타임을 사용합니다.
- `crate = <식별자>`: `hio` 패사드 crate를 별칭으로 가져올 때 실제 식별자를 지정합니다.

### 싱글코어 엔트리포인트

```rust
use std::io;

// 기본 master 모드: 하나의 조정 코어가 future를 구동하고 반환 값을 그대로 전달
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### 대칭 멀티코어

```rust
use std::io;

use hio::CoreCtx;

// 4개 코어가 각각 하나씩 실행; 0번 코어의 값을 반환하고, 어떤 코어가 오류를 발생시키면 전체적으로 오류
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### 시뮬레이션 드라이버 테스트

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// 결정론적 드라이버에서 실행, 인자로 Rc<MockDriver> 사용
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### 코어별 테스트

```rust
use hio::CoreCtx;

// 각 코어가 하나씩 실행; CoreCtx가 core_idx, cpu, driver() 제공
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
