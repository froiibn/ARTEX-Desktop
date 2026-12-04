# 프로젝트·분석 대상·대화 모델 상세 설계

2026-12-04 · 상태: **사용자 합의에 따른 구현 기준안 / 구현·수락 결과 별도 기록**

이 문서는 설계 승인 당시의 기준과 검토 기록을 보존한다. 후속 구현은 [프로젝트 모델 구현·검증](project-target-implementation-20261204.md), 현재 수락 상태는 [수락표](project-target-acceptance-20261204.md)를 따른다. 기준 소스는 `a3d9323` + 기존 로컬 개선이다. 기존 테스트 데이터의 이전은 요구하지 않으며 앱 공통 설정과 키 참조는 보존한다.

## 1. 확정한 사용자 모델

- **1프로젝트 = 1작업 공간 = 1프로젝트 SQLite 저장소**다. UI에서는 작업 공간을 프로젝트라고 부른다. 새 project 레코드를 중복 소유자로 만들지 않고 기존 `workspace_id`를 ProjectId로 사용한다.
- 프로젝트 아래 **분석 대상 목록과 대화 목록을 병렬**로 둔다. 대화는 도메인/IP의 하위 객체가 아니다.
- 분석 대상 유형은 `domain`과 `ip`다. 개별 도메인 또는 IP 주소가 보고서의 발행 단위다. 서버라는 표시로 IP·도메인·물리 서버를 혼용하지 않는다.
- 대화 하나에서 여러 대상을 분석할 수 있고, 같은 대상을 여러 대화에서 이어서 분석할 수 있다.
- 발견 사항의 원본은 프로젝트에 저장한다. 대상과의 연결에 해당 대상의 상태·위험도·증거·상세 보고서를 보관한다.
- 보고서는 한 대상을 기준으로 발행한다. 발행 시점의 저장 기록을 고정하며 이후 결과로 덮어쓰지 않는다.
- 에이전트·LLM·도구/MCP·스킬·자격 증명은 기존 앱 공통 설정을 유지한다. Bypass·분석 범위·실행·결과는 프로젝트에 속한다.

```mermaid
flowchart TD
  P[프로젝트 / 기존 작업 공간]
  P --> T[분석 대상 목록]
  P --> C[대화 목록]
  P --> F[프로젝트 발견 사항 원본]
  T --> D[도메인 대상]
  T --> I[IP 대상]
  C --> S[대화 세션]
  S --> B[분석 요청 묶음]
  B --> J[대상별 내부 작업 / 에이전트 실행]
  J --> O[관측·검사 기록 / 증거]
  F --> FT[대상별 발견 사항 연결]
  T --> FT
  T --> R[대상별 버전 보고서]
  O --> R
  FT --> R
```

핵심 관계는 `프로젝트 → 대상`, `프로젝트 → 대화`, `대화 → 분석 요청 → 대상별 내부 작업`이다. 대화의 현재 선택값은 미래 요청의 기본값일 뿐 이미 시작한 실행의 소유권을 바꾸지 않는다.

## 2. 현재 코드에서 확인한 출발점

| 확인 위치 | 현재 동작 | 변경 기준 |
|---|---|---|
| `desktop/native/src/model.rs`의 Section | Tasks/Chat/Assets/Findings가 독립 메뉴 | 프로젝트 안에서 대상/대화/결과를 묶는 UI로 재배치 |
| `desktop/crates/store/src/sqlite.rs`의 create/open | 프로젝트별 `store/workspace.sqlite3`, project.json v2 | 저장 엔진·단일 writer는 유지하고 새 프로젝트 모델 식별자 도입 |
| `desktop/crates/domain/src/conversation.rs`의 send 계획 | conversation.send는 conversation_id, chat.send는 task_id 중심으로 실행 생성 | 분석 대화 실행에는 내부 task와 conversation을 함께 연결 |
| `desktop/crates/domain/src/findings.rs`의 report_finding | finding은 task/exploration 및 asset_ids와 연결 | 원본 계보 유지 + 명시적인 대상 연결 |
| `desktop/crates/domain/src/report_export.rs`의 task_report | `ui.report({task})`가 assessment_report를 구성 | 신규 화면은 대상별 보고서 명령 사용, 기존 작업 보고서는 호환/진단 경로 |
| `desktop/crates/core/src/lib.rs`의 Context | actor/task/intent/conversation | 기존 Context와 별도 신뢰된 대상 실행 컨텍스트를 결합 |
| `desktop/crates/host/src/scope.rs` | task가 있으면 tasks/<id>, 아니면 conversations/<id> | 분석 실행의 가변 파일은 계속 task 디렉터리로 격리 |
| `desktop/crates/rpc/src/native.rs`의 native_feature | 등록되지 않은 메서드는 METHOD_NOT_FOUND | 새 문자열 RPC를 가정하지 않고 실제 typed action/query·계약부터 구현 |
| `desktop/contracts/collection-registry.v1.json` | 현재 68개 객체 컬렉션 등록 | 아래 신규 6개는 별도 native 모델로 추가 예정 |
| `desktop/contracts/tools.v1.json` | 원본 도구 81개(ARTEX 51, SDK 30) | 입력 정의 유지, 호출 바깥의 실행 컨텍스트로 대상 귀속 |

54개 원본 테이블/571필드와 68개 현재 객체 컬렉션은 다른 집계다. 신규 모델을 원본 추출 결과에 섞어 원본 수가 바뀐 것처럼 처리하지 않는다.

## 3. 대상의 식별과 범위

### 3.1 식별

프로젝트 안에서 `(kind, canonical_address, network_zone)`가 유일하다. 식별자는 별도의 `target_<32 hex>`이며 주소를 PK로 사용하지 않는다. 주소 변경은 새 대상 생성과 이전 대상 연결/보관으로 처리한다. 이름 변경은 같은 ID를 유지한다.

| 입력 | 대상 키 | 별도 보관하는 범위/관측 |
|---|---|---|
| `WWW.Example.COM.` | domain / www.example.com | 원래 표시 문자열 |
| `https://www.example.com:8443/app` | domain / www.example.com | HTTPS·8443·요청한 경로 범위를 초기 제안 |
| `192.0.2.10` | ip / 192.0.2.10 | 포트·프로토콜·서비스 |
| IPv6 주소 | ip / 표준 압축 표기 | 주소 family 및 필요한 zone/interface |

도메인은 표준 URL/IDNA 처리로 정규화한다. 사용자 표시명과 ASCII 정규 주소를 함께 보여줄 수 있다. www·api·admin은 다른 대상이다. 상위 도메인은 조회 그룹으로 묶을 수 있으나 권한이나 보고서를 자동 합치지 않는다. IPv6 zone 정보를 조용히 제거하지 않는다. 플랫폼에서 해당 인터페이스를 해석할 수 없으면 명시적인 오류로 중단한다.

같은 IP를 쓰는 여러 도메인, 같은 도메인의 IP 변경, 도메인과 IP 직접 접속은 별개의 분석 맥락이다. DNS/IP/서비스 연결은 시각과 출처가 있는 관측이다. 자동 대상 병합·도메인의 발견 사항을 IP 대상으로 복사하는 처리는 하지 않는다.

### 3.2 분석 범위

- 대상의 생명주기 `active/archived`와 포함 여부 `discovered/included/excluded`는 분리한다. 발견만 된 대상은 분석 완료나 실행 허용으로 표시하지 않는다.
- 신규 주소 발견은 목록/관측 추가다. 자동 포함은 사용자가 설정한 프로젝트 범위 규칙이 있는 경우에만 그 규칙과 버전을 기록한다. DNS 연결만으로 포함시키지 않는다.
- 대상 범위는 exact host와 필요 시 프로토콜·포트·URL 경로·명시적 하위 도메인 규칙으로 구성한다. 빈 값의 의미는 스키마에서 정한다. `inherit`는 프로젝트 기본 정책을 가리키며 실행 승인 시 구체화한 스냅샷을 저장한다.
- URL 입력의 경로·포트는 주소 정체성과 분리한다. 등록 화면에서 제안 범위를 확인할 수 있고, 정규화가 검사를 전체 호스트로 조용히 확대하지 않는다.
- 범위 미지정으로 기존 도구의 기본 스캔 포트를 전체 포트 검사 완료로 간주하지 않는다. 실제 호출 인수와 실제 관측 범위를 기록한다.
- IP 대역은 단일 IP 대상과 다르다. 기존 범위/다중 호스트 입력은 허용된 개별 대상의 내부 작업으로 분해한다. 지원하지 않는 입력은 명시적으로 거절하며 CIDR 문자열을 단일 IP로 저장하지 않는다.
- 실행의 유효 범위는 요청 당시 범위와 현재 프로젝트/대상 정책의 교집합이다. 범위를 줄이거나 대상을 제외하면 새 도구 실행을 막고 관련 실행만 취소/정리한다. 확대는 기존 실행을 확대하지 않는다.
- 도메인 HTTP 접속의 DNS 해석 IP는 접속 관측이다. 해당 IP의 별도 포트 스캔을 도메인 접속과 동일한 권한으로 간주하지 않는다. 원래 hostname/Host/SNI를 증거에 남긴다.
- LLM 제공자·검색 서비스·MCP 연결 주소는 앱 연결 설정이다. 분석 대상 목록에 자동 추가하지 않는다.

## 4. 저장 모델

### 4.1 공통 규칙

기존 Header의 typed ID, version, commit_seq, UTC 시각, Blob/Body, CAS와 명령 영수증을 사용한다. 모든 레코드의 프로젝트 소유권은 현재 Store의 workspace_id다. 임의 project_id를 행마다 반복해 다른 프로젝트를 참조하는 통로를 만들지 않는다. 모든 native 요청에는 기존 WorkspaceScope를 적용한다.

다음은 **추가 예정인 6개 native 컬렉션**이다. 실제 registry·schema·FK·조회 인덱스는 구현 단계에서 동시에 추가한다. 이 문서는 등록 완료를 뜻하지 않는다.

| 컬렉션 / ID prefix | 필수 데이터와 관계 | 유일성/수정 규칙 |
|---|---|---|
| analysis_targets / target | kind, canonical_address, display_name, network_zone, lifecycle, inclusion, scope_policy, scope_revision, origin(user/discovery) | 같은 프로젝트의 정규 대상 키 유일. 원래 주소는 변경하지 않음 |
| target_observations / targetobservation | target_id?, intended_target_id?, kind(check/DNS/service/asset/fact/job_terminal), supersedes_id?, observed_at, source_task_id?/run_id?/tool_invocation_id?, source_snapshot, asset_id?, related_target_id?, outcome, actual_scope, payload:Body, evidence:Body[] | 증거/출처 스냅샷은 불변. 정정은 새 관측+supersedes 참조. 대상 귀속을 추측하지 않음 |
| analysis_batches / analysisbatch | conversation_id?, source_message_id?, source_snapshot, selected_target_ids, scope_snapshots, check_plan:Body?, instruction:Body, state, requested_at | 한 사용자 분석 요청의 묶음. command ID 중복은 같은 묶음 반환 |
| analysis_task_contexts / taskcontext | task_id?, origin_task_id, batch_id, target_id, conversation_id?, scope_snapshot, scope_digest, parent_context_id? | live task_id 유일. origin/대상/범위는 불변. 원본 삭제의 live FK 정리만 허용 |
| finding_targets / findingtarget | finding_id, target_id, status, severity, affected_location, evidence_version, report_evidence_version, report:Body, source_observation_ids | finding_id+target_id 유일. 해당 대상의 상태·근거·상세 보고서만 갱신 |
| target_reports / targetreport | target_id, state, revision?, source_read_seq, captured_at, published_at?, scope_snapshot, manifest:Body, sections:Body[], markdown:Body?, evidence:Body[], digest?, error? | published인 target_id+revision 유일. 발행 이후 내용·버전 불변 |

`?`는 nullable이고, null/빈 배열/미수집의 의미를 계약에서 분리한다. 버전·저장 순서는 기존 decimal string 방식이다. scope_revision은 실행 정책 변경에만 증가한다. 검사 상태·카운트는 원장으로부터 도출하고 대상 행에 매 repaint마다 저장하지 않는다.

analysis_batches의 selected_target_ids와 scope_snapshots는 같은 집합이어야 한다. 각 taskcontext는 batch에 포함된 같은 프로젝트 대상만 참조한다. parent_context의 자식도 같은 대상과 같거나 좁은 범위만 가진다. 원본 tasks/explorations/agent_runs 및 81개 도구의 업무 그래프는 이 sidecar 관계로 대상에 연결한다.

조회 인덱스는 최소한 대상 정규 키, task_id→context, batch_id→contexts, target_id→관측/발견 연결/보고서, conversation_id→batch, tool invocation→관측을 제공한다. 유일성·참조·교차 프로젝트 거절은 Store commit의 업무 검증에도 넣어 우회 쓰기로 깨지지 않게 한다.

target_observations의 intended_target_id는 호출 목적, target_id는 귀속을 검증한 대상이다. 둘 다 현재 프로젝트 안에서만 해석한다. 검증할 수 없으면 target_id를 비우고 원문/출처를 보존한다. 대상 조회/보고서는 해당 대상의 검증된 관측과 그 대상을 의도했으나 미귀속인 관측을 분리한다. 프로젝트 전체의 미귀속 결과를 모든 대상의 검사량으로 집계하지 않는다.

조회 DTO의 runtime_state는 idle/queued/running/waiting/recovery_required, coverage는 not_checked/partial/completed_selected_scope로 분리한다. 보고서 state는 building/published/failed/cancelled/interrupted다. finding_targets의 status/severity는 현재 findings 계약의 열거값을 유지한다. target 관측의 outcome은 completed/failed/skipped/inconclusive/observed를 구분하며 observed가 검사 성공을 뜻하지 않는다.

### 4.2 기존 데이터와 대응

| 기존 객체 | 새 모델에서의 역할 |
|---|---|
| workspace_id/project.json | 프로젝트의 유일한 루트 ID/설명 파일 |
| conversations | 프로젝트 내 독립 대화. 기본 대상 선택은 편의 값 |
| tasks/explorations | 사용자에게 필수 생성 단위로 노출하지 않는 대상별 내부 실행/탐색 |
| agent_runs/tool_invocations | taskcontext를 통해 대상·batch·대화와 연결 |
| assets/회사 범위 | 실제 기술 자산·검색 조건. 실행 대상/허용 범위와 동일시하지 않음 |
| findings | 공통 제목·유형·발견 계보의 원본. task_id는 최초 출처로 유지 |
| finding_traffic_bindings | 대상 연결을 식별하도록 native 확장. 다른 대상의 증거 혼입 금지 |
| conversation_activities/activity | 메시지와 실제 실행 기록. 대상/batch 참조는 별도 context/관측으로 연결 |

같은 발견 사항을 여러 대상에 연결해도 원본을 복제하지 않는다. 프로젝트 요약은 고유 finding 수와 영향받은 대상 수를 따로 표시한다. 수정 완료·오탐·위험 수용은 대상 연결별로 처리한다. 하나의 대상에서 수정했다고 다른 대상도 수정 완료로 바꾸지 않는다. 기존 finding.status를 사용하는 호환 조회는 대상 상태의 집계임을 명시하며 수정은 대상 선택을 요구한다.

중복 후보는 유형·위치·증거로 제안할 수 있다. 제목/도메인 문자열이 비슷하다는 이유로 자동 병합하지 않는다. 다중 대상 연결에는 각 대상의 증거 또는 명시적인 사용자 연결 근거가 필요하다.

### 4.3 참조 삭제와 기존 finding 어댑터

| 관계 | 삭제 정책 |
|---|---|
| 관측/발견 연결/보고서 → target | 기본 RESTRICT. 보관을 우선하고, 하드 삭제는 명시한 관련 자료 삭제 계획에서만 처리 |
| finding_targets → finding | 원본 삭제 시 대상 연결도 정리하되 발행 보고서의 복사본은 불변. 다중 연결 중 하나만 제거하는 것은 원본 삭제가 아님 |
| 관측/배치/context → 대화·메시지·task·run·도구 호출 | 출처 live FK는 nullable SET NULL, 최소 출처 스냅샷/원래 ID·시각은 별도 보관. 검사 결과의 증거와 대화 원문 삭제 범위는 삭제 미리보기에서 구분 |
| taskcontext → batch·target·parent_context | 실행 정체성을 보존. 정리된 작업도 origin_task_id로 역사적 출처를 표시 |
| 발행 manifest → 출처 객체 | 역사적 ID는 live FK로 위장하지 않음. 원본이 삭제돼도 포함한 내용/증거 Body와 해시로 읽기 가능 |

taskcontext의 task_id는 생성/실행 중에는 반드시 존재한다. 외부 자원 정리가 끝난 작업을 하드 삭제할 때만 live 참조를 비울 수 있다. 당시 terminal/cleanup 결과는 불변 관측과 batch 집계에 남겨, 작업 행이 사라졌다는 이유로 성공/미실행으로 재판정하지 않는다. 대상 삭제 후 batch의 당시 선택 목록도 역사적 스냅샷으로 구분하며 live 대상 조회로 사용하지 않는다.

현재 findings의 task_id/node_id FK는 이미 nullable SET NULL이지만 새 컬렉션에는 삭제 정책을 별도로 등록해야 한다. 객체를 지운 뒤 typed 참조를 검증 없이 방치하지 않는다.

기존 finding.report/status/severity/evidence_version과 새 대상별 값이 두 개의 진본이 되면 안 된다. 새 모델에서는 **대상별 finding_targets가 해당 대상의 진본**이다. 정규 findings의 설명·유형·최초 계보는 공통이다. 기존 필드를 요구하는 조회/도구는 인증된 대상 컨텍스트가 있으면 해당 연결을 투영한다. 대상 미선택 상태의 프로젝트 목록에는 집계 상태를 제공하고, 복수 대상의 상세 보고서/수정을 하나로 정할 수 없으면 대상 선택을 요구한다. 마지막으로 수정한 대상의 보고서를 공통 보고서로 덮어쓰지 않는다.

update_finding_report/재검증/증거 갱신은 원본 입력 모양을 유지하되 taskcontext로 선택한 연결의 evidence_version을 검증한다. 신규 UI는 대상 ID가 명시된 native 조회/명령을 사용한다. 이 소유권 변경은 사용자 합의에 따른 의미 변경으로 별도 수락한다.

## 5. 대화에서 실행까지

### 5.1 대화의 역할

대화 생성은 프로젝트에 세션만 만든다. 새 대상·작업·에이전트 실행을 시작하지 않는다. 대상 화면의 **이 대상으로 대화 시작**도 대화와 기본 선택만 만든다.

입력 영역은 일반 대화와 대상 분석을 구분한다. 대상 분석은 대상 chip을 선택한 뒤 전송하며 전송 버튼/헤더에 대상 수를 표시한다. 일반 대화는 보고서 설명·프로젝트 자료 질의 등을 제공하되 실제 대상 검사로 전환할 때는 명시적인 대상 선택이 필요하다. 메시지 안의 도메인 문자열이나 @참조만으로 실행 대상을 변경하지 않는다.

### 5.2 분석 요청 원자 처리

1. UI가 conversation_id, 선택 대상 ID/버전, scope_revision, 메시지·첨부·command ID와 WorkspaceScope를 보낸다.
2. native 서비스가 쓰기 가능 여부, 프로젝트 일치, 대상 포함/보관 상태, 범위·정책·기존 대기 상태를 검증한다.
3. 한 writer 계획에서 사용자 메시지 1개, analysis_batch 1개, 대상별 task/exploration/context, 최초 queued run을 함께 확정한다. 중간 실패 시 일부 대상만 큐에 남기지 않는다.
4. 확정 뒤 기존 scheduler가 프로젝트 동시 실행 정책에 따라 실행한다. command 재시도는 같은 batch/작업/메시지를 반환한다.
5. 각 실행은 task_id와 conversation_id를 함께 가진다. 기존 conversation.send/chat.send의 양자택일 분기는 공통 admission 경로로 바꿔야 한다. 메시지 중복 기록이나 finding에 필요한 task context 누락을 허용하지 않는다.
6. 도구 실행은 선택 당시의 immutable taskcontext를 받는다. UI의 현재 선택을 다시 읽지 않는다.
7. 결과를 현재 프로젝트/epoch/run 소유권으로 검증한 뒤 도구 결과·관측·발견 연결을 기존 writer에서 원자 기록한다. 대화에는 batch·대상·실행을 식별할 수 있는 응답을 표시한다.

다중 대상 요청은 대상별 하위 작업으로 분해한다. spawn_task는 부모 대상을 상속한다. 다른 대상으로 전환하려면 이미 승인된 같은 batch의 별도 하위 작업을 사용하거나 새 사용자 요청을 만든다. 원본 spawn_task 입력에 임의의 새 target_id 필드를 끼워 넣지 않는다.

대기 질문은 질문을 생성한 run/taskcontext에 답한다. 그 사이 대화의 기본 대상이 바뀌어도 답변의 대상은 바뀌지 않는다. 한 대상의 실패가 다른 대상의 결과를 지우지 않는다. 응답별 대상 라벨을 유지하며 첫 대상 종료를 전체 분석 종료로 표시하지 않는다.

### 5.3 컨텍스트와 파일

새로운 신뢰 경계의 Rust 타입은 `ScopedTargetExecution { workspace_scope, base: Context, batch_id, target_id, scope_snapshot, scope_digest }`로 정의한다. 명칭은 신규 구현 예정이며 현재 존재하는 API가 아니다. 서비스는 인증된 task/run과 analysis_task_contexts로 이 값을 구성한다. 모델이 보낸 같은 이름의 JSON 필드는 권한 근거가 아니다.

분석 파일은 기존 `work_root/tasks/<task_id>`에 둔다. 여러 대화가 같은 대상의 가변 디렉터리를 공유하지 않는다. 대화 첨부는 기존 capability/검증된 Blob을 통해 작업으로 전달하고 파일명만 복사해 경로 접근 권한을 확대하지 않는다. 대상 화면의 파일 목록은 각 작업의 불변 산출물에 대한 조회다.

## 6. 도구·공유·내부 메시지

81개 기존 도구의 입력 정의와 source manifest는 유지한다. 대상은 호출 봉투 바깥의 신뢰된 컨텍스트로 주입한다. 개별 도구의 계획된 적용 규칙은 [81개 대응 CSV](project-target-tool-scope-20261204.csv)에 있다. 이 표는 구현/통과 목록이 아니다.

| 분류 | 적용 규칙 |
|---|---|
| 대상/자산 관리 | 발견과 실행 허용을 분리. insert_assets가 새 검사 대상을 자동 승인하지 않음. 범위 확대는 프로젝트 정책을 통과해야 함 |
| 그래프·사실·발견·트래픽 | taskcontext와 명시적 대상 연결로 쓰기/조회를 제한. 검색으로 알게 된 타 대상 결과를 현재 대상으로 재기록하지 않음 |
| 작업·worker 제어 | 부모 대상/범위 상속. 다른 대화/대상의 실행을 임의 중지하지 않음. 사용자 전체 중지는 별도 native 제어 |
| 외부 실행·네트워크 | 구조화된 대상 인수 검증 + 실행/관측 귀속. 도구 결과가 대상 식별자를 제공하지 않으면 미귀속 관측으로 남김 |
| 파일·메모리 | 기존 capability와 task 경로 격리 유지. 프로젝트 공통 자료는 참조/명시적 전달로 사용 |
| 앱 공통 구성 | 기존 사용자 권한·공통 설정 경계 유지. 구성 저장을 대상 분석 결과로 기록하지 않음 |
| 상호작용·실행 조회 | 질문·진행·결과에 원래 run/batch/대상 표시. Todo 완료나 모델 텍스트를 검사 성공으로 해석하지 않음 |

임의 Shell/Python/사용자 MCP의 대상 라벨은 OS 네트워크 격리의 증명이 아니다. 구조화된 인수 검증과 기존 호스트 정책을 실제 강제할 수 있는 경계만 통과로 기록한다. 플랫폼별 추가 네트워크 격리는 별도 구현/수락 사항이며 새 설계가 이를 이미 제공한다고 표시하지 않는다. 기존 외부 프로그램 실행 방식은 유지한다.

Bypass는 기존 프로젝트 승인 절차에만 적용한다. 프로젝트 불일치·제외된 대상·명시적 범위 초과·레코드 버전 충돌까지 무시하지 않는다.

Brevduva 서버와 연동하지 않는다. 기존 `artex-agent/1.0` 봉투의 workspace/sender/run/epoch/object_refs와 request/reply/receipt 구조를 유지한다. 이 봉투에는 현재 context 필드가 없으므로 임의 top-level 필드를 추가하지 않는다. 필요한 대상 정보는 native typed context와 명시적 버전의 Body payload에 담고, 실제 권한은 sender run의 taskcontext로 재확인한다.

## 7. 결과 귀속과 대상 상태

귀속의 우선 기준은 실제 실행의 taskcontext다. 도구/자산 결과의 주소·asset_id는 이 컨텍스트와 일치하는지 검증하는 근거다. 모델의 요약 문장, 현재 선택 탭, 최초 IP 해석 결과만으로 귀속시키지 않는다.

대상 식별이 부족하거나 상충하는 결과는 프로젝트의 **미귀속 결과**에 보존한다. 원본과 출처를 유지하고 자동으로 모든 대상에 복사하지 않는다. 사용자가 증거를 확인해 연결하거나 검증된 파서가 명시적 호스트 결과를 분리해야 한다. 보고서에는 관련 미귀속/미검증 범위가 있음을 명시한다.

관측된 IP/도메인을 새 대상으로 추가하는 것과 실제 검사 결과를 생성하는 것은 다른 사건이다. 포트·서비스·URL은 대상의 하위 관측/자산이다. IPv4/IPv6 주소 변경 이력은 시각별로 남기며 도메인 ID를 바꾸지 않는다.

| 표시 항목 | 판정 근거 |
|---|---|
| 미분석 | 해당 대상에 실제 검사 관측이 없음 |
| 실행 중/대기 | 대상에 연결된 실제 queued/running/waiting run/도구 |
| 이번 요청 종료 | 선택한 batch의 모든 대상 작업이 terminal이고 외부 자원 정리 확인 |
| 부분 검사 | 실패·중단·미실행·미검증 범위가 남음 |
| 복구 필요 | 기존 recovery_required/interrupted 또는 외부 정리 미확인 |
| 선택 범위 검사 완료 | 선언한 범위의 검사 기록과 결과가 확인됨. 사이트/서버가 안전하다는 뜻으로 사용하지 않음 |

실행 상태, 검사 범위 충족, 취약점 처리 상태를 하나의 완료 플래그로 합치지 않는다. 상태/카운트는 대상별 원장에서 도출한다. `run_seconds=0`의 무제한, 양수 제한, 실제 중지/종료 원장은 기존 구현을 유지한다.

허용 범위(scope)와 검사 계획(check_plan)은 다르다. 호스트 접속을 허용했다는 사실은 그 호스트의 모든 포트/취약점을 검사했다는 뜻이 아니다. check_plan은 batch 안에서 고유한 check key, 대상, 검사 목적/작업, 기대 관측 범위를 가진 문서로 저장한다. 변경은 버전/출처를 남기고 기존 미실행 항목을 조용히 삭제해 완료로 만들지 않는다. 관측은 해당 check key와 실제 수행 범위를 연결한다. 계획이 없거나 충족을 확인할 수 없으면 실행이 끝나도 completed_selected_scope로 올리지 않는다. UI의 검사 완료는 명시된 검사 항목에만 적용되며, 자유 대화/goal_met/모델의 종료 문장으로 판정하지 않는다.

## 8. 대상별 보고서

### 8.1 포함 범위와 내용

한 보고서는 target_id 하나를 가진다. 기본 범위는 그 대상에 연결된 현재 프로젝트의 전체 저장 분석 이력이다. 기간/요청 묶음 필터를 사용하면 보고서 표지에 정확한 필터를 적는다. 다른 대상의 발견 사항·프로젝트 전체 자산 수를 합쳐 해당 대상의 검사량으로 표시하지 않는다.

포함 내용은 대상 유형/주소, 범위·접속 호스트/IP/포트, 검사 시각, 실행한 검사/인수/결과, 발견 사항과 대상별 상태, 실제 근거가 있는 개선 우선순위, 실패·차단·미검증, 사용한 대화/작업/실행/증거 출처다. 개별 발견 상세 보고서와 대상 종합 보고서는 다른 문서다.

프로젝트 전체 화면은 대상별 상태 요약을 보여준다. 대상별 보고서를 자동으로 프로젝트 종합 보고서 한 개로 합치지 않는다. 전체 요약에서 같은 finding은 고유 ID 기준으로 중복 집계하지 않는다.

### 8.2 생성과 발행

**보고서 생성**은 추가 LLM 호출·스캔 없이 저장 기록으로 수행하는 한 동작이다. 현재 결과 요약과 영구 발행 버전을 구분한다.

1. 생성 명령은 원래 WorkspaceScope/선택 대상 버전/필터/command ID로 admission을 통과한다.
2. source_read_seq=R의 불변 세대에서 대상·연결·상태·관측·근거를 캡처한다. 같은 writer 계획에서 building 레코드, manifest 스냅샷과 필요한 Body/Blob 참조를 내구화한다. 원래 조회 세대는 이 요청 자신의 building 기록이 포함되기 전이다.
3. 확정한 manifest만으로 기존 background 작업에서 Markdown/표시 섹션을 만든다. 이후 라이브 DB 값을 섞지 않는다. 리포트의 참조 Blob은 building 동안에도 GC 대상에서 제외된다.
4. 성공하면 writer가 해당 대상의 다음 revision을 원자 할당하고, 본문·해시·published 시각과 함께 published로 바꾼다. 버전 번호는 성공한 발행에만 부여한다. 중복 command는 같은 report ID를 반환한다.
5. UI는 building 수락을 발행 완료로 표시하지 않는다. 보고서 상태 조회/완료 이벤트 뒤 열기·내보내기를 활성화한다. 오류는 failed/cancelled로 남기고 부분 파일을 정식 보고서로 게시하지 않는다.

생성 중 다른 검사 결과가 추가돼도 R의 보고서는 일관된 과거 스냅샷으로 유효하다. UI는 **이 보고서 이후 새 결과 있음**을 표시하고 새 버전 생성을 제공한다. 검사 중 생성한 보고서는 부분 보고서다. 발행 시각과 검사/캡처 시각을 혼동하지 않는다.

published 본문은 불변이다. 삭제된 원본 대화/발견 사항의 live 참조가 없어도 manifest에 당시 출처 ID·시각·대상과 필요한 증거 스냅샷이 남는다. live FK와 역사적 출처 문자열은 스키마에서 구분한다. 일시 파일 capability나 절대 사용자 경로를 영구 증거 참조로 쓰지 않는다.

manifest v1의 필수 구조는 `schema_version`, `source`(project_id, target_snapshot, scope_snapshot, filters, source_read_seq, captured_at, coverage, checks, finding_snapshots, unverified, source_refs), `source_digest`, `render`다. render는 building 동안 null이고 성공 시 section key/kind/title/body_index/해시/길이 및 전체 Markdown 해시를 가진다. body_index는 report 행의 typed sections/evidence 참조와 일치해야 한다. source 부분은 캡처 뒤 바꾸지 않으며, 완성된 render 정보를 추가해도 source_digest가 같아야 한다.

manifest의 typed 직렬화 순서를 계약에 고정한다. UTF-8 compact JSON, 구조 필드의 고정 순서와 map key 정렬, 기존 decimal string/UTC 규칙을 사용하며 임의 증거 JSON을 다시 해석해 내용 해시를 바꾸지 않는다. canonical Markdown은 LF 연결 규칙과 섹션 순서를 고정하고, 원본 증거 Body의 바이트는 정규화하지 않는다. report digest는 실제 내구화된 manifest/본문과 일치해야 한다.

### 8.3 표시·저장

현재 네이티브 Markdown 렌더러·원문 복사·검증된 Body/StageBody/SaveFile을 재사용한다. 큰 보고서는 무조건 full-body 한도를 늘리지 않는다. 생성기가 독립적인 제목/서술/표/증거 코드 단위의 section Body를 저장하고 신규 section 조회로 표시한다. 표의 헤더·fence/참조 문법이 잘린 바이트 조각을 독립 Markdown 문서로 해석하지 않는다. 한 섹션의 거대 증거는 명시적인 code/plain 문맥에서 분할 조회한다.

전체 Markdown 내보내기는 모든 섹션의 canonical 본문을 포함한다. manifest와 증거 Body를 함께 내보내는 archive도 동일한 불변 참조를 쓴다. manifest 안 JSON 문자열의 BlobRef만 믿지 않고 report 행의 typed `sections/evidence` 필드에도 참조를 드러내 GC/무결성 검사에서 추적한다.

## 9. 화면 흐름

| 화면 | 기본 표시/행동 |
|---|---|
| 시작 화면 | 프로젝트 새로 만들기/열기/최근 프로젝트. 기존 작업 공간이라는 용어와 혼용하지 않음 |
| 프로젝트 개요 | 대상 수, 실제 진행/대기, 발견/미처리, 최근 보고서. 대상·대화로 이동 |
| 분석 대상 | 유형·정규 주소·포함 상태·실행 상태·대상별 발견 수·최근 검사·최근 보고서 버전 |
| 대상 상세 | 개요 / 검사 이력 / 발견 사항 / 보고서 / 자산·서비스 |
| 대화 | 프로젝트 내 세션 목록. 입력 영역에 명시적인 대상 선택. 응답 묶음마다 원래 대상 표시 |
| 전체 발견 사항 | 대상 필터, 고유 finding과 영향 대상 수, 대상별 상태. 미귀속 결과 별도 표시 |
| 실행 현황 | 프로젝트/대상/batch/대화/개별 실행 필터와 실제 중지·정리 상태 |
| 앱 설정 | 프로젝트 밖의 공통 LLM·에이전트·도구/MCP·스킬 설정 |

상단에는 항상 프로젝트를 표시하고, 대상 화면에서는 `프로젝트 > domain/ip 주소`, 대화에서는 `프로젝트 > 대화 제목 · 선택 대상 N개`를 표시한다. 내부 task ID는 상세/진단에 남기되 사용자가 작업/대화/서버 중 무엇을 먼저 만들어야 하는지 고민하게 하지 않는다.

프로젝트 열기·대상/대화 선택·보고서 조회는 분석을 시작하지 않는다. 분석은 명시적 전송/시작에서만 시작한다. 동일 대상을 다른 대화에서 분석해도 새 대상을 만들지 않는다.

### 예시 흐름

1. 프로젝트 P에서 domain A와 IP B를 등록하고 대화 S를 만든다. 이때 실행은 0개다.
2. S에서 A/B를 선택하고 전송한다. 메시지 M과 batch X, A용 task/run 및 B용 task/run을 한 admission으로 만든다.
3. 전송 후 선택을 A로 바꿔도 X의 B 실행은 B에 속한다. 각 응답은 A/B 라벨을 유지한다.
4. 다른 대화 S2에서 A를 다시 분석하면 같은 대상 A에 새 batch의 관측이 추가된다. A의 이전 검사·B의 결과는 보존한다.
5. A에서 보고서를 생성하면 X와 S2를 포함한 R 시점의 A 기록만 발행한다. B 보고서는 별도다.
6. S를 삭제해도 A/B의 발견 사항과 발행 보고서는 남는다. S를 단위로 결과를 삭제하지 않는다.

## 10. native 명령·조회와 원자 경계

다음 타입/variant는 **신규 구현 예정인 계약**이다. 현재 등록된 메서드가 아니다. `NativeAction::ProjectTarget`, `NativeQuery::ProjectTarget`의 typed 하위 enum으로 만들고 같은 앱 채널로 처리한다. UI에서 존재하지 않는 `ui.*` 문자열을 만들어 호출하지 않는다.

| 요청 | 핵심 입력 | 결과/검증 |
|---|---|---|
| AddTarget / UpdateTargetScope / ArchiveTarget | WorkspaceScope, 정규화 입력 또는 target ID, Expected, command ID | TargetDTO, scope_revision. 중복 주소가 기존 범위를 조용히 확대하지 않음 |
| ListTargets / TargetOverview | 필터/페이지/대상 ID/조회 token | 일치하는 프로젝트 대상과 실제 원장 집계 |
| CreateProjectConversation / SetConversationDefaults | 기존 대화 필드, 선택 대상 ID | 대화만 생성/수정. 실행 없음 |
| SendProjectMessage | conversation ID, mode, target ID+scope_revision, message/첨부, Expected | discuss 또는 analysis batch 수락. 수락/실제 완료 분리 |
| ListTargetFindings / SetTargetFindingState | target/findingtarget ID, 필터 또는 상태, Expected | 대상별 기록. 타 대상의 수정 상태 불변 |
| ListTargetExecutions / StopBatch / StopTarget / StopConversation | 명확한 선택 ID, scope, 제어 명령 ID | 기존 run control/cleanup receipt. 다른 범위는 유지 |
| GenerateTargetReport | target ID, 필터, Expected, command ID | building ReportDTO. manifest를 원자 캡처 |
| ListReports / ReportStatus / ReportSection / ExportReport | 대상/report ID·revision·section/cursor | published 불변 본문/검증된 내보내기 capability |

TargetDTO에는 정체성·범위·포함/보관 상태·조회 세대·도출한 검사/실행 상태를 분리한다. ReportDTO에는 target ID, state, nullable revision, source_read_seq, captured/published 시각, coverage, digest, 오류를 분리한다.

새 스키마는 `project-target.v1.schema.json` 정본/문서 사본으로 작성하고 registry·core FK/유일성·native dispatch·UI 연결을 함께 검증한다. 원본 data-model/source-manifest/tools-source와 258개 원본 UI 목록은 출처로 유지한다. 새 native 계약의 수락표는 이 문서의 PT 항목으로 따로 관리한다. 기존 `ui.getFinding`, `ui.exportFindings`, `ui.report({task})`는 등록된 호환 기능이며 대상 화면의 신규 집계를 그 이름으로 가장하지 않는다.

표준 오류는 기존 INVALID_PARAMS/PERMISSION_DENIED/READ_ONLY/VERSION_CONFLICT/VERSION_MISMATCH/NOT_FOUND/METHOD_NOT_FOUND/RECOVERY_REQUIRED를 우선 재사용한다. 대상 제외·범위 불일치·모델 버전 불일치의 구체적 사유는 typed details에 둔다. 실패를 빈 성공/검사 완료로 바꾸지 않는다.

## 11. 생명주기·삭제·동시 실행

- batch 상태는 admitted/queued/running/waiting에서 completed/partial/failed/cancelled/recovery_required로 전이한다. 모든 하위 작업의 실제 terminal/cleanup 결과로 집계한다. 개별 run enum을 UI용 batch enum으로 덮어쓰지 않는다.
- 대화 중지는 해당 대화에서 시작한 활성 실행, 대상 중지는 해당 대상의 활성 실행, 프로젝트 닫기는 프로젝트 전체를 제어한다. 기존 외부 자원 supervisor와 종료 증명을 재사용한다.
- 범위 제외/보관 후에는 새 실행을 막고 관련 실행 정리를 요청한다. 정리 미확인은 recovery_required이며 삭제 가능으로 표시하지 않는다.
- 대화 삭제는 발견 사항·대상·발행 보고서를 연쇄 삭제하지 않는다. 삭제되는 메시지 live 참조는 nullable 처리하고 역사적 출처/증거 스냅샷은 분석 결과에 남긴다. 삭제 미리보기에서 이 차이를 보여준다.
- 대상 보관은 분석을 막되 보고서 열기/내보내기를 유지한다. 같은 주소 재등록은 보관 대상 복원을 안내한다. 하드 삭제는 관련 결과/보고서 삭제 범위를 명시한 별도 동작이다.
- 프로젝트 삭제/초기화는 단일 writer 종료·실행 정리 확인·경로 검증 이후 기존 격리/복원 절차로 처리한다. 앱 공통 프로필·다른 프로젝트를 포함하지 않는다.
- 읽기 전용 프로젝트는 조회/발행된 보고서 내보내기만 허용한다. 대화 전송·검사·새 보고서 발행·대상 수정은 금지한다.
- 재시작은 과거 에이전트를 자동 재개하지 않는다. building 보고서는 interrupted 상태로 보여주고 저장한 manifest로 로컬 생성 재시도를 제공한다. 최신 자료로 몰래 바꿔 R의 보고서라고 발행하지 않는다.

## 12. 새 프로젝트 형식과 테스트 데이터 초기화

사용자는 기존 자료가 테스트 데이터이며 버려도 된다고 명시했다. **기존 프로젝트 자료의 자동 이전은 구현 범위에서 제외**한다. 이것은 공통 설정/API 키 삭제를 뜻하지 않는다.

현재 v2 프로젝트에는 새 대상 모델 식별자가 없다. 새 모델 프로젝트는 `project.json`의 `format_version=3`, `storage=sqlite-v1`, `project_model_version=1`로 구분한다. workspace_id는 기존 workspace typed ID다. DB metadata에도 모델 버전을 기록하고 일치 여부를 검사한다. v3는 새 도메인 모델을 구별하는 컨테이너 버전이며 SQLite를 다른 저장 엔진으로 바꾸는 뜻이 아니다.

현재 구버전은 format_version 1/2만 열므로 v3를 조기에 거부한다. 새 앱도 과거 프로젝트를 새 빈 프로젝트인 것처럼 읽거나 자동 덮어쓰지 않는다. **새 프로젝트 생성** 또는 범위가 명시된 **테스트 프로젝트 초기화**로 진입한다. 확인한 테스트 프로젝트 경로만 교체하며 임의 폴더·전체 사용자 자료를 열거 삭제하지 않는다. 이번 설계 작업은 실제 초기화를 수행하지 않는다.

공통 shared-settings Store는 기존 v2 형식/프로필 ID/비밀 참조/스킬 저장을 유지한다. 프로젝트 Store 생성과 공통 카탈로그 생성의 role을 명시적으로 분리해야 하며 Store::create를 일괄 v3로 바꿔 공통 모델을 초기화하지 않는다. 기존 LLM 설정을 다시 입력하게 만드는 회귀는 수락하지 않는다.

기존 프로젝트의 자동 이전을 제외해도 새 형식의 crash recovery·SQLite WAL·무결성·백업/복원·read-only 검사는 유지한다. 프로젝트 모델 버전과 SQLite 내부 테이블 schema 버전을 혼동하지 않는다.

## 13. 구현 순서와 완료 판정

| 단계 | 개발 범위 | 완료 조건 |
|---|---|---|
| P1 | v3 프로젝트 생성/열기 역할, 신규 6개 컬렉션·스키마·FK/유일성 | 새 프로젝트 재열기/중단 복구, 공통 설정 보존, 구형 프로젝트 명시적 거부 |
| P2 | typed native 대상/대화 admission, taskcontext, 첨부/파일 경계 | 실제 UI 전송→원자 저장→대상별 run→정리까지 연결 |
| P3 | 전체 도구 컨텍스트·관측/발견 연결·agent message 검증 | 81개 원본 입력 유지, 대상 혼입/무단 확대 거부, 실제 외부 실행 경계 확인 |
| P4 | 프로젝트/대상/대화 UI와 실행 제어 | 선택 변경·다중 대상·다중 대화·실패/질문/삭제 흐름이 목표 단위대로 동작 |
| P5 | 대상별 불변 보고서·섹션 렌더링·원문 내보내기 | 같은 R의 내용/증거/버전 일치, 부분 검사 표시, 전체 바이트 저장 |
| P6 | 전체 수락·기존 추가 개선 회귀·Windows 빌드와 플랫폼 검증 | 아래 PT 항목 및 기존 수락표의 영향받은 경로에 실제 근거 기록 |

P1만 구현했다고 새 분석 UI를 실행 가능으로 표시하지 않는다. P2/P3의 대상 컨텍스트와 기록 경로가 연결되기 전에는 사용자 분석 전송을 활성화하지 않는다. 코드 등록·widget 모의 응답만으로 완료 판정하지 않는다.

## 14. 구현 수락표

아래 표는 설계 승인 당시의 수락 기준이다. 현재 결과와 근거는 [별도 수락표](project-target-acceptance-20261204.md)에 기록한다. 기존 수락표 339행의 과거 통과 기록으로 새 프로젝트 모델 수락을 대신하지 않는다.

| ID | 입력/경계 | 기대 결과 |
|---|---|---|
| PT01 | 새 프로젝트 생성/닫기/재열기 | 같은 프로젝트 ID, 비어 있는 대상/대화, 불필요한 실행/저장 증가 없음 |
| PT02 | 구형 테스트 프로젝트 및 v3를 구버전으로 열기 | 명시적 버전 오류, 원본/공통 설정 무변경 |
| PT03 | 프로젝트 생성/초기화 후 기존 모델 사용 | 공통 LLM·키 참조·에이전트·도구·스킬 보존 |
| PT04 | 대소문자/IDNA/끝점/URL/IPv6 정규화 | 같은 정규 대상만 중복 방지, 포트·경로·zone 의미 유지 |
| PT05 | 도메인 두 개가 같은 IP, 도메인의 IP 변경 | 대상/보고서 병합 없음, 출처·시각별 관측 유지 |
| PT06 | 발견만 된/제외된/보관된 대상 실행 | 목록 조회 가능, 실행은 정책대로 거부 |
| PT07 | 한 대화에서 2대상 전송 및 같은 command 재시도 | 메시지/batch 한 개, 대상별 작업 하나씩, 중복 run 없음 |
| PT08 | 다른 대화에서 같은 대상 분석 | 같은 target ID의 결과 누적, 각 대화/실행 계보 유지 |
| PT09 | 분석 중 대상 선택/프로젝트/epoch 전환 | 원래 실행·질문·응답 귀속 유지, 늦은 결과 혼입 거부 |
| PT10 | admission 중 실패/CAS 충돌/쓰기 불가 | 일부 대상만 실행/저장되지 않음 |
| PT11 | task+conversation 동시 Context, 첨부 전달 | finding 기록과 대화 응답 모두 정상, 경로/capability 범위 유지 |
| PT12 | spawn_task·메시지 payload로 타 대상 요청 | 부모 대상/허용 범위 강제, payload 주장을 권한으로 신뢰하지 않음 |
| PT13 | 구조화 도구/임의 Shell·MCP 및 범위 축소 | 실제 강제 가능한 범위 구분, Bypass가 범위 검증을 없애지 않음 |
| PT14 | 대상 식별 불가능/상충하는 출력 | 미귀속 기록 보존, 임의 대상 성공/발견으로 집계하지 않음 |
| PT15 | 같은 finding을 2대상 연결 후 한 대상 수정 | 원본 하나, 대상별 상태·증거·위험도 독립 |
| PT16 | 실제 검사 0/계획 없음/실패/중지/정리 미확인 | 미분석/부분/복구 필요. 접속 허용이나 goal_met만으로 검사 전체 완료/취약점 없음으로 표시하지 않음 |
| PT17 | 2대상 중 하나만 종료/질문 대기 | batch/대상/대화 상태와 중지 범위 정확 |
| PT18 | 대상별 보고서 생성과 동시 결과 추가 | source R 고정, 새 결과 안내, 다른 대상 자료 제외 |
| PT19 | 중복 생성 명령/동시 발행/생성 실패 | report 중복 방지, 성공 버전 유일, 부분 본문을 published로 게시하지 않음 |
| PT20 | 발행 이후 발견 수정/대화 삭제/대상 보관 | 기존 보고서 불변, 역사적 근거 유지, live 참조 정리 |
| PT21 | 큰 표/거대 증거/UTF-8/fence 경계 | 독립 섹션 안전 렌더, 전체 export 바이트/해시 일치 |
| PT22 | Blob GC·재시작·report building 중 종료 | 참조 근거 보존, 잘못된 세대 재생성/자동 agent 재개 없음 |
| PT23 | 읽기 전용 열기 | 조회/기존 export만 허용, write/생성/분석 거부 |
| PT24 | 대화/대상/프로젝트 중지와 삭제 실패 | 올바른 소유 실행만 제어, 외부 정리 실패 시 삭제 차단/복원 |
| PT25 | 일반 대화·대상 분석·@참조 구분 | 대상 선택 없이 검사를 시작하지 않고 기존 설명 대화는 유지 |
| PT26 | 원본 81개 및 사용자 도구/MCP | 계획 CSV 각 행의 실제 UI/호스트/저장/재열기 경로 근거, 개수 일치만으로 통과 금지 |
| PT27 | 최근 LLM 간소화·대화 폭·Markdown·0시간 무제한 | 기존 개선 동작과 양수 제한/승인/공통 설정 회귀 없음 |
| PT28 | Windows/macOS/Arch | compile/격리 실행/실기기 수락을 별도 기록, Windows만으로 전체 통과 금지 |

## 15. 설계 단계 당시의 검증 범위

코드와 현재 계약에서 단위·저장·등록·실행 경계를 확인해 설계했다. 실제 신규 기능의 구현/성능/플랫폼 수락은 하지 않았다. 문서 변경 범위·코드 불변·81개 계획 CSV의 누락/중복·참조 경로·기존 수락표 형식 검사 결과는 설계 검증 기록으로 별도 보존한다.

### 정적 검토 결과

- 기존 코드/계약/설정/실행 파일의 불변과 문서 9개 변경 범위를 확인했다. 실제 테스트 데이터는 삭제하지 않았다.
- 81개 계획 CSV는 현재 tools.v1.json의 순서·이름·개수와 일치하며 누락/중복이 없다. 모든 행은 미구현·미검증이다.
- 현재 등록된 68개 컬렉션과 신규 6개 prefix 충돌이 없음을 확인했다. 실제 등록은 후속 구현이다.
- PT01–PT28은 모두 계획이며 신규 통과는 0이다. 기존 JSON/CSV 수락표는 수정하지 않았고 형식 검사만 수행했다.
- [설계 검증 JSON](../../.organization/project-target-design-20261204/verification.json)에 기준 commit, 변경 문서 해시, 코드 참조, 도구/수락 계획 검사와 실행 파일 불변 근거를 보존한다. 문서만 변경했으므로 Cargo 시험·제품 재빌드는 수행하지 않았다.

## 16. 도구 실행·조회 경계 보완 (2026-12-04)

- `list_findings`의 무인자 조회는 현재 대상에 누적된 발견 연결을 보여준다. `list_task_findings(task_id)`와 `get_task_node_detail(task_id, node_id)`는 원본과 같이 지정 작업·직접 상속 그래프를 조회하며, 현재 대상 집계로 입력을 대체하지 않는다. 다른 작업을 명시하는 조회의 기존 역할 권한은 유지한다. 조회 대상과 실제 도구 실행의 대상 계보를 구분한다.
- 발견의 canonical 정체성은 공유한다. native 조회는 해당 작업의 신뢰된 대상 연결에 있는 증거·위험도·보고서·버전·트래픽 수를 투영한다. 기존 `payload.evidence`의 `{by,poc}` 형태를 유지하며 출처를 증명할 수 없는 대상별 증거의 `by`를 임의 생성하지 않는다. 조회로 canonical 기록을 고치지 않는다.
- native 분석 컨텍스트의 변이 도구는 추가 `task_id`가 있더라도 같은 대상·배치·대화·범위 digest의 작업만 변경한다. 같은 admission의 자식 제어는 유지한다. SDK의 외부 실행 ID는 도메인 TaskId와 구분한다.
- 대상 미선택 일반 대화는 읽기 전용 프로젝트 조회, 자신의 대화 파일, 공통 구성·맥락 도구를 사용한다. 분석 변이·외부 프로세스·대상 URL 요청은 대상 선택 후에만 허용한다. 도구 목록 필터와 실제 호출 정책에 같은 판정을 적용해 모델이 강제로 호출하더라도 범위를 얻지 못한다.
- native 루트의 열린 intent는 현재 epoch의 활성 승인 실행이 있을 때 기존 워커 큐·동시성·중복 claim 정책으로 처리한다. 루트용 legacy planner/goals를 추가 실행하거나 프로젝트 재열기로 자동 재개하지 않는다.

실행 근거와 플랫폼별 한계는 [81개 도구 종단 검증](project-tools-e2e-20261204.md)에 기록한다.
