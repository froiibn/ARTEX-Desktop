# 발견 보고서 Markdown 표시 — 2026-12-04

사용자 요청에 따라 발견 사항의 `report`를 원문 문자열로 표시하던 경로를 네이티브 Markdown 보기로 변경한다. 기준 HEAD는 `a3d9323` + 기존 실행 시간·LLM 설정·대화 폭 개선의 로컬 변경이다.

## 표시와 원문

`panes::details`는 발견 보고서를 메타데이터 표에서 분리하고 기본으로 제목·강조·목록·표·인용·코드 블록을 렌더링한다. **Markdown 원문**을 펼쳐 원문을 확인하거나 **Markdown 복사**로 그대로 복사할 수 있다. 원문 데이터와 기존 .md/zip 내보내기 경로는 수정하지 않는다. 넓은 표는 보고서 안의 가로 스크롤로 확인한다.

Blob 보고서는 **발견 보고서 불러오기 → 발견 보고서 본문 불러오기**로 기존 `ui.getFinding`과 `native.body.read`를 거쳐 렌더링한다. 작업 공간·발견 사항·레코드 버전을 구분해 이전 요청을 폐기하고, 원래 parent token에 대응하는 본문만 적용한다. 기존 본문 읽기 한도를 늘리지 않는다.

사이트 종합 보고서의 인라인 본문도 같은 렌더러를 사용한다. 종합 보고서에서 증거로 의도적으로 묶은 코드 블록은 코드로 유지한다. 바이트 경계에서 코드 블록이 나뉠 수 있는 기존 대용량 종합 보고서의 분할 페이지는 계속 원문으로 표시한다. 그 별도 paging·전체 원문 내보내기·세대 소유권 계약은 바꾸지 않는다.

## 구현과 의존성

Rust/egui 안에서 [egui_commonmark 0.22.0](https://docs.rs/egui_commonmark/0.22.0/egui_commonmark/)과 pulldown-cmark 0.13.6을 고정해 사용한다. 기존 egui 0.33.3을 유지한다. 이미지/파일/HTTP 로더 기능은 끄고 보고서의 이미지 참조를 표시용 설명으로 변환한다. 링크는 외부 실행 대신 가로채고 HTML은 문자 그대로 표시한다. 저장·복사·내보내기에는 변환한 표시용 문서를 사용하지 않는다.

직접 의존성 2개와 하위 의존성 5개가 native Cargo.lock에 추가된다. 고지 수집기가 REUSE 형식의 `LICENSES/*.txt`도 검증한 원본 아카이브에서 수집하도록 수정했다. 원문 텍스트 검증과 원래 저작권 헤더 수집은 유지하며 패키지별 예외를 추가하지 않는다.

## 검증 기록

최종 소스 입력 231개의 해시를 고정하고 시험 후 변경 없음을 확인했다. 중복 실행을 합산하지 않은 관련 named 시험은 **16건**이다.

| 검증 | 결과 |
|---|---|
| Markdown 3건 | 제목/강조/목록/표/코드 표시, 원문 보존, 중첩 이미지·메타데이터 유사 구문·링크 경계 확인, 실제 발견 details의 기본 렌더링 |
| 보고서 widget 6건 | 증거 fence가 literal monospace로 유지됨, Blob 조회/본문 token 소유권, 오래된 응답 거부, 오류·재시도·분할 원문·전체 내보내기·종료 갱신 유지 |
| 실제 NativeApp 5건 | 저장된 분석/발견 생성·보고서 갱신·서식 표시·정확한 원문 내보내기·읽기 전용 재열기 2건, 실제 SQLite/Blob 보고서 조회/본문 읽기/서식 표시/readonly 재열기 1건, 기존 발견 metadata/query 1건, export 형식/파일 capability 1건 |
| 대화 배치 2건 | 이전 중앙 폭·스크롤 배치 회귀 통과 |
| 고지 | Windows GNU normal/build 후보 405개, 고지 파일 867개 수집 검증 통과. 새 7개 후보의 MIT 원문/원래 저작권 자료 포함. source-notices-only이며 배포 바이너리 고지·런타임 수락 완료를 뜻하지 않음 |
| 실행 파일 | 표준 release 빌드와 격리 자체시험의 실제 종료 코드 0 확인 |

[최종 검증 JSON](../../.organization/report-rendering-20261204/verification.json)(SHA-256 `3ada2742b298847cbd6ca33c6d71a6e18324402721cd6e0829027735475b36c6`)에 명령·로그·소스/시험 바이너리·고지·실행 종료 코드를 연결했다. 초기 test diagnostic/galley 가정/빈 filter, Blob query 계약명 대조 및 고지 수집 실패는 [보존한 중간 기록](../../.organization/report-rendering-20261204/excluded-runs.md)에 구분했다. 최종 Blob 경로는 모의 응답만으로 판정하지 않고 실제 `ui.getFinding`/`native.body.read`로 재검증했다. UI089·090·138 수락 행에 최신 근거를 추가했다.

현재 `desktop/dist/ARTEX-Windows/ARTEX.exe`는 64,699,382바이트, SHA-256 `d53ee2618dd867ca1414aa05764f5313e5a75634a11209b6ca70e9998523579f`다. BUILD-INFO/Cargo release 파일과 일치하는 로컬 개발 빌드다. 화면 검증은 실제 egui 출력과 headless NativeApp 기준이며 물리 OS 창/macOS/Arch 실기기, 실제 공급자 계정은 이번에 검증하지 않았다. 사용자 자료·키·사이트를 사용하지 않았고 커밋·푸시·릴리스 업로드는 수행하지 않았다.
