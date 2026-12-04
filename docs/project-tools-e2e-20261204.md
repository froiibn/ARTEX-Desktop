# 프로젝트·분석 대상 구조의 81개 도구 종단 검증

2026-12-04 · 기준 commit `a3d93230e162fa56fefecc7c23a0acf7b329d9cd`와 요청 전부터 있던 로컬 변경을 보존한다. 이 문서는 새 구조의 검증 근거다. 과거 작업 단위의 339행 수락표와 별도로 관리한다.

## 검증 상태

**Windows 격리 native 프로젝트에서 정본 81개 도구 모두 종단 경로를 통과했다.** 최종 소스의 27개 시나리오에서 실제 입력·정책·실행·SQLite 저장·결과 표시·읽기 전용 재열기를 확인했다. 등록 개수나 실패한 실행의 일부 성공 행으로 집계하지 않는다. [도구별 입력·실행/대상 ID·결과 해시·시험 함수](project-tools-e2e-20261204.json)를 보존한다. 아래 수치는 서로 겹치므로 합산하지 않는다.

## 검증한 경로

격리된 format 3 프로젝트에서 분석 대상과 대화를 만든다. 실제 egui 대화 입력과 보내기 버튼 → typed Prepare/CAS → Service → 모델의 도구 요청 → 정책·대상 경계 → 도메인 또는 NativeGateway → SQLite 결과·계보 → 실제 도구 결과 펼치기 → 프로젝트 읽기 전용 재열기 → 같은 결과의 화면 표시까지 연결한다. 모델 연결·선택도 실제 설정 명령을 사용한다.

- 로컬 HTTP 공급자는 도구 **요청**과 최종 문장만 보낸다. 도구 결과, 성공 상태, 화면 투영을 주입하지 않는다. 반환 결과를 다음 모델 요청에서 확인한다.
- 자기 작업을 종료하는 `pause_task`와 `goal_met`은 결과를 저장·표시하고 추가 모델 요청 없이 끝나는 것이 정상이다. 이를 모델 후속 수신으로 가장하지 않는다.
- 파일·Python 프로세스·Monitor·PTY·사용자 명령·스킬 파일은 실제 호스트에서 실행한다. PID·실행/세션 ID는 실제 응답에서 받고, 중지 수락과 자원 정리 완료를 구분한다.
- WebFetch는 실제 로컬 HTTP 응답을 읽는다. 다른 호스트는 호스트 호출 전에 거부되며 추가 접속이 없음을 확인한다. 검색 도구는 메모리 시험 키를 사용하는 실제 인증 HTTP 요청과 SSE 파서를 확인한다.
- 그래프·트래픽의 과거 기록은 조회 도구의 **입력 자료**다. 현재 실행의 사실·목표·의도·발견은 실제 도구로 생성한다. 자식의 요약 확장과 워커 이력 조회는 `spawn_task(source_task_ids, seed_first_intent)`로 시작한 실제 워커에서 읽기 전용 상속을 확인한다. 자식의 도구 결과는 작업 전사 뷰에서 확인하고 원래 대화 ID와 구분해 기록한다.
- 다른 분석 대상의 원본 레코드, 별도 중지 작업, 무관한 파일과 대상별 발견 연결을 대조군으로 보존한다. 동일 finding의 한 대상 재검증은 다른 대상의 상태와 canonical finding을 바꾸지 않아야 한다.
- 비활성 기본 옵션은 시험용 초기 설정에서 명시적으로 켠다. 명시적 다른 작업 조회는 원본의 오케스트레이션 역할 제한을 유지한다. 기본 설정에서 81개가 모든 에이전트에 항상 노출된다는 뜻이 아니다.

## 발견 결함과 수정

| ID | 재현된 문제 | 원인과 수정 | 재검증 |
|---|---|---|---|
| PTT01 | 새 대상에서 `list_assets`가 기존의 같은 대상 자산을 비워 반환하고, `list_untested_assets`는 범위 밖 발견 자산을 분모에 포함 | `assets::declared_scope`와 `asset_graph_ui::scoped_coverage`가 legacy task_scope/anchor만 사용. 신뢰된 taskcontext의 scope_snapshot으로 조회·분모를 계산하고 범위 밖 anchor를 제외. 과거 기록만으로 현재 검사를 완료 처리하지 않음 | `project_tools_global_queries`, `project_tools_assets_and_child_scope`; 수정 전 `native-project-first.log` |
| PTT02 | 명시적 작업 제어 또는 스키마의 추가 `task_id`로 다른 분석의 작업·사실 등을 변경 | `guard_tool`에서 모든 도메인 변이의 task override가 같은 대상·배치·대화·범위 digest인지 검사. frozen 입력과 legacy 역할 정책은 유지. SDK ExecutionId와 구분 | 14개 변이의 외부 작업 변경 거부, 같은 admission 자식의 생성·힌트·중지 정상 대조. `project_tools_cross_target_control_is_denied`; 수정 전 `cross-control-before.log`, `task-shadow-before.log` |
| PTT03 | native 루트의 `add_intent`는 등록만 되고 워커가 실행되지 않음 | 루트 전체를 스케줄러에서 건너뜀. 기존 워커 claim 경로를 공통화해 현재 epoch의 승인된 활성 실행이 있는 루트에 적용. legacy planner/goals의 추가 기동과 열기만으로 재개되는 동작은 방지 | `project_tools_intent_automatically_dispatches_real_worker`, `project_tools_steer_and_kill_actual_live_worker`; 수정 전 `auto-intent-before.log`, 수정 후 `auto-intent-after.log` |
| PTT04 | `list_task_findings(task_id)`가 지정 작업 대신 현재 대상 전체 발견을 반환하고 명시적 노드 조회도 대상 연결만으로 통과 | 무인자 `list_findings`만 대상 집계. 명시적 작업 조회는 원본의 지정 작업·직접 상속 그래프 가시성과 요청 작업의 대상 연결을 모두 유지 | `project_tools_explicit_finding_task_selector_preserves_target_and_task_provenance`: 2대상·3대화/작업, 같은 대상 누적/지정 작업 차이, 잘못된 작업 멤버십·없는 작업 거부. 수정 전 `finding-selector-before.log` |
| PTT05 | 공유 finding의 상세에서 canonical 증거·위험도·전체 트래픽 수가 다른 대상에 표시 | 조회 시 신뢰된 요청 작업의 finding_target link로 증거·보고서·상태·버전·위험도·트래픽 수 투영. 기존 `{by,poc}` 형태·canonical 정체성 유지, 확인할 수 없는 증거 출처를 생성하지 않음 | `project_tools_shared_finding_reads_and_updates_only_current_target_evidence`: 서로 다른 증거/보고서/등급, 실제 트래픽 추가·버전 CAS 갱신·재열기, 다른 대상/canonical 불변. 수정 전 `finding-view-correct-shape-before.log` |
| PTT06 | 대상 미선택 일반 대화가 임의 task_id로 발견 보고서를 수정하거나 Monitor를 실행할 수 있음 | native NoTarget인 경우 분석 변이·대상 fetch·외부 실행을 도구 제공과 실제 호출에 같은 판정으로 차단. 읽기 조회·자기 대화 파일·공통 구성/맥락은 유지 | `project_tools_discuss_reads_project_information_without_target_mutations_or_processes`: 실제 조회/Todo 정상, 강제 report/fact/Monitor 요청 거부·파일 미생성·원본/대상 연결/분석 배치 불변·재열기. 수정 전 `discuss-scope-before.log` |

제품 변경은 위 원인 경계로 제한했다. 도구 입력 계약·SQL 원본 목록·의존성·저장 형식·사용자 데이터는 이번 작업에서 변경하지 않는다. 시험의 긴 본문 확인은 정확한 결과 영역의 레이아웃 원점과 실제 클립된 글자를 함께 사용하도록 보완했고, 질문은 비동기 결과 전사 저장 후 실제 화면에서 답한다.

중간 시험의 실패를 모두 제품 결함으로 계산하지 않았다. 다음은 코드·원본 계약에 맞춰 검증 입력/관측을 바로잡은 항목이다.

- 다른 작업을 명시하는 조회는 허용된 오케스트레이션 역할로 실행한다. 접근 제한을 완화하지 않는다.
- `get_finding_traffic`의 반환 버전 필드는 `version`이다. 이를 `evidence_version` 입력으로 넘긴다. PTY의 screen 조회는 실제 화면 내용을 확인한다.
- 자기 작업 종료는 후속 모델 호출을 요구하지 않는다. 대상 경계에서 수락 전에 거부한 호출은 실행 영수증을 만들지 않고, 실제 실패 전사가 저장·표시되는지 확인한다.
- 긴 결과의 전체 글상자가 화면 안에 있어야 한다는 잘못된 관측 대신, 해당 결과에 속하면서 실제로 보이는 글자를 확인한다. 비동기 전사가 추가되는 동안 질문 버튼의 위치를 추측해 누르지 않는다.

이전 실패 로그는 보존하며, 수정한 입력의 성공 실행으로만 최종 수락을 집계한다.

## 재현과 근거

시험은 `desktop/native/src/app_project_tools_e2e_tests.rs`, 기존 정상 동작 대조는 `app_acceptance_tools_tests.rs`에 있다. 증거 원본은 저장소 외부 `.organization/project-tools-81-20261204/`에 보존한다.

```powershell
$env:RUST_TEST_THREADS='1'
cargo test --locked --manifest-path desktop/native/Cargo.toml project_tools:: -- --nocapture
cargo test --locked --manifest-path desktop/Cargo.toml --workspace
cargo test --locked --manifest-path desktop/native-core/Cargo.toml
python desktop/native/scripts/verify-project-tools.py --log <성공한-native-log> --out <도구별-근거.json> --require-complete
node scripts/validate-desktop-contracts.mjs
node scripts/validate-e2e-feature-matrix.mjs
python desktop/native/scripts/build.py
```

검증기는 실패한 suite와 legacy `TOOL_ACCEPT` 행을 통과 근거로 받지 않는다. 도구명 정본 81개, 실제 typed ID, 내구화한 결과 해시, 화면 표시·재열기·대조군 조건을 검사한다. 일부 도구만 통과한 실행도 `--require-complete`로 전체 수락되지 않는다.

## 적용 범위

Windows의 격리된 실제 앱 경로 검증이다. 실제 사이트를 공격하거나 사용자 LLM 키·프로필·작업 공간을 이용하지 않는다. 실제 상용 모델의 판단 품질, 모든 외부 프로그램의 설치 환경, 임의 사용자 도구/MCP 서버별 기능, macOS·Arch Linux의 실기기 GUI·PTY·키 저장소 수락을 대신하지 않는다. Shell/MCP에 OS 수준 네트워크 sandbox를 새로 제공한 것도 아니다.

표준 실행 파일은 `desktop/dist/ARTEX-Windows/ARTEX.exe`다. 이 요청은 로컬 검증·수정·빌드이며 GitHub 푸시·릴리스 업로드나 안정판 전환을 포함하지 않는다.

## 최종 검사와 실행 파일

| 검사 | 결과 | 근거(저장소 외부 증거 폴더) |
|---|---|---|
| 최종 native 프로젝트 도구 시나리오 | 27 통과 / 0 실패 / 0 제외 | `native-project-final.log` · `91b48f0a434a5ed475960e28a039c4b5f97f39a62b28b013a10c00a0c52b48ed` |
| 도구 전체 관련 회귀(최종 NoTarget 보완 직전 단계) | 50 통과 / 0 실패 / 0 제외 | `tools-final.log` · `e08977451a905066925b99e104cc2f54ed85ab72593f4cfbdbe0a7ce54a76d47` |
| 로컬 웹훅 제외 시험의 명시적 실행 | 1 통과 / 0 실패 / 0 제외 | `native-notify-explicit.log` · `9aacafbf1e603721ee4fa398bb5428e432c2f76235057f72907af73d4c822050` |
| Rust workspace 전체 회귀 | 504 통과 / 0 실패 / 0 제외 | `workspace-final.log` · `3951008d35a15365669be0651c70cb48a8b47223e14d511cc9b9ae2291cea51c` |
| native-core 서비스·공통 설정 회귀 | 45 통과 / 0 실패 / 0 제외 | `native-core-final.log` · `431d57915454dfa3413ecf0c3ce7c6feb534d165a06b4736a4e52f1cfff5cb91` |


최종 81개 집계는 `native-project-final.log` 한 개의 **성공한** suite에서만 추출했다. strict 검증기는 failed suite와 legacy `TOOL_ACCEPT`를 거부한다. 실패 로그/불완전 도구 로그를 넣는 부정 대조도 확인했다. 명시적 로컬 웹훅 시험은 기존 ignored 설정을 변경하지 않고 시험 프로세스에만 로컬 override를 적용했다.

초기 native 전체 실행은 **290 통과·1 실패·1 제외**였다. 한 실패는 실제 결과 전사가 debounce 후 도착하기 전에 30프레임 관측을 끝낸 시험 observer였다. 기존 fixture의 30초 대기 기준과 실제 결과 소유 영역/클립 글자 관측으로 고친 뒤 관련 50개 suite와 최종 27개 프로젝트 시나리오를 통과했다. 원래 실패 로그 `native-final.log`를 보존하며, 이를 최종 전체 native suite 재실행 성공으로 바꾸어 보고하지 않는다. 이후 NoTarget 변경은 새 프로젝트에만 적용하고 최종 27개에 포함했다.

정적 원본 계약은 54 테이블·571 필드·261 경로·258 UI·81 도구·1,296 스키마 사례를 확인했다(`contracts.log`). 원본 Go의 `toolListTaskFindings` 지정 작업 위임과 finding evidence `{by,poc}`를 유지했다. 기존 339행 수락표에는 81개 tool 행의 새 native 근거를 **추가**하고 과거 다른 행의 검증 단계를 승격하지 않았다. macOS·Arch 실기기 수락, 다른 PT 항목의 미확인 조합은 남아 있다.

표준 `python desktop/native/scripts/build.py` 최적화 빌드를 완료했다. 동일 표준 EXE를 직접 실행해 자체 시험 종료 0, format 3 새 프로젝트 24화면 GPU 렌더·캡처·정상 종료 0, 아이콘 리소스 일치를 확인했다. 빌드 전후 제품·시험·패키징 입력 해시가 동일하며 `BUILD-INFO.json`의 실행 파일 해시와 실제 파일 해시가 일치한다. 사용자 앱·키·작업 공간을 사용하지 않았다.

실행 파일: `desktop/dist/ARTEX-Windows/ARTEX.exe`

SHA-256: `705842df652d0bb8d9e3acc1526ee9eae6bf52502a3241402446c3670c7a7681`

빌드 시각(UTC): `2026-12-04T02:40:21.373978+00:00`. 기준 commit은 위와 같고 기존/이번 로컬 변경을 포함한 미커밋 빌드다. `distribution_ready=false`인 로컬 빌드이며 이번 작업은 푸시·릴리스 업로드·안정판 선언을 포함하지 않는다.

상세 로그/해시/빌드·직접 실행 근거: 저장소 외부 `.organization/project-tools-81-20261204/verification.json`. 저장소에는 격리 fixture ID와 결과 해시만 포함한 도구별 JSON을 보존하며 실제 프로필·키·사용자 데이터는 포함하지 않는다.
