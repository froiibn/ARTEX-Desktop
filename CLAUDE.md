# CLAUDE.md

Claude Code가 이 저장소에서 작업할 때 읽는 안내다. 작업 규칙의 기준 문서는 `AGENTS.md`이며 아래에서 그대로 가져온다. 규칙을 바꿀 때는 `AGENTS.md`만 수정하고 이 파일에 같은 내용을 복제하지 않는다.

@AGENTS.md

## 구조 요약

Rust 2024 단일 프로세스 네이티브 데스크톱 앱이다. WebView·HTTP UI 서버·별도 엔진 프로세스가 없다.

| 위치 | 역할 |
| --- | --- |
| `desktop/native` | egui/eframe UI 실행 파일 `artex-native`. 앱 버전의 기준 manifest다. |
| `desktop/native-core` | 한 프로세스 안의 앱 서비스. 단일 writer가 저장 변경을 소유하고 UI는 Rust 채널로 타입 있는 명령을 보내며 불변 조회 세대를 읽는다. |
| `desktop/crates/*` | 공용 workspace: `core`, `domain`, `agent`, `tools`, `rpc`, `store`(SQLite v2), `runtime`(LLM 공급자), `host`·`platform`(프로세스·PTY·MCP·자격 증명), `importer`·`migrate`. |
| `desktop/contracts`, `docs/contracts` | 원본에서 고정한 계약. 생성기(`scripts/generate-desktop-contracts.mjs`, `define-desktop-contracts.mjs`)는 계약 파일을 다시 쓰므로 검증 목적으로 실행하지 않는다. |
| `docs/` | 설계·수락 기록. 날짜가 붙은 파일은 당시 결과이므로 덮어쓰지 않는다. |

Cargo manifest가 세 개(`desktop/Cargo.toml` workspace, `desktop/native/Cargo.toml`, `desktop/native-core/Cargo.toml`)이고 각각 잠금 파일을 가진다. 의존성을 바꾸면 영향받는 잠금 파일을 모두 확인한다. 중간 산출물은 `.cargo/config.toml`에 따라 `desktop/target` 하나에 모인다.

## 명령

모두 저장소 루트에서 실행한다. CI 도구 체인은 Rust 1.98.0이며 시험은 `RUST_TEST_THREADS=1`로 돌린다.

```powershell
# 로컬 실행 파일 빌드 → desktop/dist/ARTEX-Windows/ARTEX.exe
python desktop/native/scripts/build.py

# 계층별 시험 (CI와 같은 네 묶음)
cargo test --locked --manifest-path desktop/native-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml --workspace
cargo test --locked --manifest-path desktop/Cargo.toml -p artex-host --no-default-features
cargo test --locked --manifest-path desktop/native/Cargo.toml

# 시험 하나만 실행 (이름 일부로 필터)
cargo test --locked --manifest-path desktop/native/Cargo.toml <시험_이름>
cargo test --locked --manifest-path desktop/Cargo.toml -p artex-store <시험_이름>

# Windows 전체 검증: 위 묶음 + 실제 창·프로세스 점검 (오래 걸리고 창을 띄운다)
pwsh desktop/native/scripts/verify.ps1 -FullRegression

# 빌드 스크립트 자체 시험
python -m unittest discover -s desktop/native/scripts -p test_build.py -v

# 기능 수락 매트릭스 형식 검사
node scripts/validate-e2e-feature-matrix.mjs

# 원본 계약 비교 (원본 초기 수정본 checkout 필요)
$env:ARTEX_ORIGINAL_ROOT = [Environment]::GetEnvironmentVariable('ARTEX_ORIGINAL_ROOT', 'User')
node scripts/validate-desktop-contracts.mjs
```

저장소에는 clippy·rustfmt 설정이나 CI 단계가 없다. 요청 없이 일괄 포맷이나 lint 수정을 섞지 않는다.

앱을 직접 띄워 확인할 때는 `--self-test --workspace <새 절대 경로>`, `--smoke --workspace <경로> --profile <경로> --screenshot <PNG>`처럼 격리된 작업 공간과 별도 프로필을 쓴다. 사용자의 실제 작업 공간·앱 프로필·OS 자격 증명 저장소를 시험 대상으로 삼지 않는다. 옵션 전체는 `desktop/native/README.md`에 있다.

## Claude Code 작업 메모

- 코드 주석·문서·커밋 설명은 기존 파일의 언어를 따른다. 문서는 대부분 한국어이고 README·소개 문서는 한국어·영어·중국어 세 벌을 함께 맞춘다.
- 커밋·푸시·태그·릴리스는 사용자가 요청한 범위에서만 한다. 원격은 공개 저장소이므로 개인 경로·로그·프로필이 들어가지 않게 한다.
- 임시 fixture·검증 산출물은 저장소 밖이나 이미 무시되는 경로(`desktop/.test-workspaces`, `desktop/native/test-results`, `desktop/target`, `desktop/dist`)에 둔다.
- `panes.rs`, `app.rs`, `service.rs` 등은 수백 KB 크기다. 전체를 읽지 말고 심볼 검색으로 필요한 부분만 연다.
