# 프로젝트·대상 모델 수락 검증

2026-12-04 · 기준 commit `a3d9323`와 기존 로컬 개선 작업. [설계 기준](project-target-design-20261204.md), [구현·사용 흐름](project-target-implementation-20261204.md), [도구별 대응](project-target-tool-scope-20261204.csv).

## 실행 결과

**Windows 핵심 흐름 구현·검증과 최신 표준 실행 파일 빌드를 완료했다.** 대상 분석→발견/재검증→대상 보고서 발행→실제 파일 내보내기→대화 삭제→읽기 전용 재열기/내보내기를 격리된 실제 egui/Service/로컬 공급자·HTTP/SQLite 경로로 확인했다. 새 프로젝트에서도 보존한 공통 모델/키 참조를 실제 gateway로 해석해 대화 응답을 받았다. 사용자 프로젝트·프로필·키 저장소의 자료를 시험 입력으로 사용하거나 초기화하지 않았다.

| 검사 | 최종 결과 |
|---|---|
| UI·기존 개선 영향 경로 | 55 통과 (`native-verified.log`) |
| 최종 대상별 흐름 | 4 통과 (`native-target-final.log`), 공통 코어 조회 이동 후 대상/상태 15 통과 (`native-release-boundary.log`) |
| SQLite·원본 저장 회귀 | 43 통과 (`store-verified.log`) |
| 실행 제어·RPC 영향 경로 | 27 통과, 마지막 대상/대기 전달 경로 4 통과, 공통 Core 조회 이동 후 4 통과 (`rpc-verified.log`, `rpc-final.log`, `rpc-release-boundary.log`) |
| native 호스트 | 52 통과. blocking/async HTTP의 금지된 redirect 접속 전 차단 포함 |
| 앱 서비스·통합·공통 설정 | 45 통과 (`native-core-verified.log`) |
| 원본 계약·미러 | 54 테이블 / 571 필드 / 261 경로 / 258 UI / 81 도구 / 1,296 schema 검증 |
| 최적화 실행 파일 | 표준 스크립트 빌드 성공, Cargo 산출물과 표준 실행 파일 해시 동일 |
| 표준 실행 파일 직접 실행 | 자체 시험 종료 0(로컬 공급자 4요청), v3 새 프로젝트 24화면 렌더/캡처/정상 종료 0 |

수치는 서로 겹치므로 합산하지 않는다. 초기 전체 workspace 검사(502 통과/원본 SQL seed 가정 1실패)와 UI 검사(263 통과/4실패/웹훅 1제외)는 원래 로그로 보존한다. SQL fixture를 원본 54개 범위로 구분하고, compact LLM UI·새 프로젝트 형식·공통 설정의 의미 키에 맞춘 재검증은 위 최종 로그로 확인했다. 첫 최적화 빌드에서 발견한 테스트 전용 domain 의존성은 공통 Core 조회로 이동한 뒤 재검증/재빌드했다. 초기 전체 검사를 최종 전체 재실행 성공으로 바꾸어 보고하지 않는다.

계층 시험과 원본 81개 계약 일치를 새 모델 전체 E2E 통과로 계산하지 않는다. 각 PT 행의 상태/증거는 JSON 수락표에 기록한다. 최초 구현 검증 당시 표준 실행 파일은 `desktop/dist/ARTEX-Windows/ARTEX.exe`, SHA-256은 `a70c21efcc0c5763c867b14d75f0f94d926fcbf4438f1ef62a49647d7599fd71`였다. 현재 후속 빌드 해시는 아래에 별도로 기록한다. 소스는 기준 commit과 기존 로컬 작업을 포함한 미커밋 상태이며 이번에 커밋·푸시·릴리스 업로드를 하지 않았다.

## PT01–PT28 근거

| ID | 검증 항목 | 근거 경계 | 확인 내용·남은 범위 |
|---|---|---|---|
| PT01 | 프로젝트 생성·재열기 | actual_ui | 새 모델 형식, 닫기/재열기, ID·저장 자료 유지 |
| PT02 | 이전 형식 거부 | static_and_layer | v1/v2 자동 덮어쓰기 금지. 구버전 바이너리로 v3를 여는 실실행은 별도 |
| PT03 | 공통 설정 보존 | actual_ui | 기존 모델 ID·SecretRef, 에이전트·도구 설정과 프롬프트 비교; 공통 Store v2 유지; 새 프로젝트에서 보존 키 참조를 실제 gateway로 해석해 일반 대화 완료 |
| PT04 | 주소 정규화 | storage | 대소문자·끝점·IDNA·URL·IPv6·zone; scoped IPv6 HTTP는 명시 지원 오류 |
| PT05 | 도메인/IP 관측 분리 | actual_ui_and_storage | 동일 localhost 서비스의 도메인/IP 보고서 분리; 실제 DNS 변경 시간 경과 수락은 별도 |
| PT06 | 제외·보관·발견 대상 | actual_ui_and_storage | 활성 모델 요청 정리 후 제외, 발견만 된 자산은 자동 허용하지 않음 |
| PT07 | 다중 대상·명령 중복 | actual_ui_and_rpc | 1메시지/배치, 대상별 task/run, 같은 command 재시도 중복 없음 |
| PT08 | 다중 대화·한 대상 | rpc | 다른 대화에서 같은 target ID 컨텍스트 누적 |
| PT09 | 선택·프로젝트·epoch 전환 | rpc_and_regression | STALE_EPOCH 및 기존 늦은 완료 격리; 다중 대상 질문 중 수동 UI 전환은 별도 |
| PT10 | 수락 실패·CAS | rpc_and_storage | stale scope/CAS 시 일부 수락·부분 저장 금지 |
| PT11 | task+conversation·첨부 | actual_ui_and_static | 양쪽 계보와 실제 finding/대화 동작; 새 모델 다중 대상 첨부의 전용 호스트 수락은 별도 |
| PT12 | 자식 작업·자동 에이전트 | storage_and_rpc | 자식 task 상속/다른 부모 거부, reporter 대상 계보/타 대상 병합 방지 |
| PT13 | 범위 강제·축소 | actual_ui_and_storage | 초기/redirect 정책 연결. 임의 Shell/MCP OS egress sandbox는 제공하지 않음 |
| PT14 | 미귀속·구성 기록 | storage_and_static | unresolved intended target 관측, 구성/맥락 도구 metadata는 검사 증거에서 제외 |
| PT15 | 대상별 발견 독립 | storage_and_actual_ui | 동일 canonical finding의 두 link 상태·증거 독립 및 한 대상 재검증 |
| PT16 | 검사 상태의 한계 | actual_ui_and_rpc | 검사 0=not_checked, 검사 있음=partial. 안전함/전체 완료를 추정하지 않음 |
| PT17 | 배치·대화 완료 상태 | actual_ui_and_static | 관련 reporter 포함 현황/중지. 두 대상 중 한쪽 질문 대기 전용 E2E는 별도 |
| PT18 | 캡처 R·대상 보고서 | actual_ui_and_storage | 다른 대상 제외, live 변경 후 이전 발행본 불변 |
| PT19 | 중복·재시도·발행 | rpc | 중복 명령 한 보고서, 중단된 캡처 재사용, writer의 성공 revision 배정 |
| PT20 | 발행 후 수정·삭제 | actual_ui_and_storage | 실제 대화 삭제 후 발행본 불변·source_message_id SET NULL·보고서 읽기 전용 재열기/내보내기 |
| PT21 | 대형 UTF8·섹션·내보내기 | rpc_and_actual_ui | Blob 원문/해시·한글/fence·실제 파일 export. 거대 표의 모든 페이지 수동 시각 수락은 별도 |
| PT22 | 보고서 중단·GC·복구 | rpc_and_storage | GC 후 캡처/발행 Blob 보존, 재열기 자동 실행 없음, v3 recovery copy 유지 |
| PT23 | 읽기 전용 | actual_ui_and_rpc | 읽기 전용으로 대상 보고서 재열기/실제 파일 내보내기 성공, 새 보고서 생성 write gate 거부 |
| PT24 | 중지·삭제·외부 정리 | actual_ui_and_regression | 대상 범위 변경 전 실제 모델 요청 cleanup, 대화 중지/휴지통 후 대기 전달 취소·재생성 방지 및 다른 대상 실행 유지 |
| PT25 | 일반 대화·대상 분석 | actual_ui_and_regression | 새 프로젝트 일반 대화 실제 gateway/응답 표시; 대상 미선택=discuss, 선택=analyze, @참조는 범위 확대 권한이 아님 |
| PT26 | 81개 도구·사용자 도구/MCP | actual_native_ui_domain_host_sqlite_reopen | 후속 81/81 도구 native 프로젝트 E2E 통과. 임의 사용자 MCP·외부 설치·다른 OS는 별도 |
| PT27 | 기존 추가 개선 | regression | LLM 간소화·키 보호·대화 폭·Markdown·0 무제한/양수 제한·공통 설정·기존 수락 경로 |
| PT28 | Windows·macOS·Arch | partial | Windows 빌드/격리 실행. macOS·Arch 실기기 빌드/GUI·키저장소·PTY 수락 미실행 |

함수별 근거는 [기계 판독 수락표](project-target-acceptance-20261204.json)에 보존한다. 로그·해시·시험별 결과는 저장소 밖 `.organization/project-target-implementation-20261204/verification.json`에 기록한다.

## 미검증 범위

- 정본 81개 도구의 새 프로젝트 E2E는 아래 후속 검증으로 확인했다. 임의 사용자 도구/MCP 서버별 기능·설치 환경은 여전히 별도 수락이다.
- 다중 대상 질문·프로젝트 전환·첨부와 거대 표 전체의 조합 수락은 계층/기존 회귀 근거를 넘어 별도로 확인할 필요가 있다. 큰 Blob의 물리적 페이지가 fence/표 중간에서 나뉘면 해당 페이지는 원문으로 표시하고 전체 Markdown 내보내기를 제공한다.
- macOS·Arch Linux의 새 형식 앱 실기기 수락은 실행하지 않았다. Shell/MCP의 임의 네트워크 요청을 OS 수준에서 차단하는 sandbox는 구현 범위가 아니다.

이번 결과는 새 프로젝트의 핵심 흐름 검증이다. 기존 339행 수락표 전체 완료나 안정판 전환 선언을 대신하지 않는다.

## 81개 도구 후속 검증 (2026-12-04)

[후속 보고서](project-tools-e2e-20261204.md)와 [81개 도구별 근거](project-tools-e2e-20261204.json)를 추가했다. 새 프로젝트의 실제 도구 실행·저장·결과 표시·읽기 전용 재열기를 81/81 확인했고 대상 경계·워커·명시적 작업 조회·대상별 증거 결함을 수정했다. 과거 핵심 흐름 검증의 로그/해시는 당시 결과로 보존한다. 다른 PT 행의 남은 조합 검증이나 macOS·Arch 실기기 수락을 자동으로 완료하지 않는다.

현재 표준 EXE SHA-256: `705842df652d0bb8d9e3acc1526ee9eae6bf52502a3241402446c3670c7a7681`.
