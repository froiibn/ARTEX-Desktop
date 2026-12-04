# 내장 HTTP User-Agent

2026-12-04 · 사용자 요청에 따른 명시적 변경점 통과.

기본 요청 헤더는 `User-Agent: spectre`다. 기존 `ARTEX-Desktop/0.1`을 대체하며 앱 버전을 덧붙이지 않는다. `desktop/crates/host/src/network.rs`의 `HTTP_USER_AGENT`를 동기 `client`와 비동기 `async_client`가 함께 사용한다.

WebFetch·web_search와 이 클라이언트를 쓰는 HTTP형 사용자 도구의 기본값에 적용된다. HTTP형 사용자 도구에서 명시한 `exec.headers`는 기존대로 적용하며, 외부 curl·Python·Nmap·MCP 프로그램과 별도 LLM 공급자 클라이언트의 헤더를 강제로 바꾸지 않는다. 프록시·TLS·timeout·대상 범위·redirect 정책은 유지한다.

기존 `project_redirect_is_rejected_before_connecting_to_another_port_for_both_clients`의 로컬 서버에서 실제 전송 헤더를 확인했다. 두 클라이언트 모두 정확히 `spectre`를 전송했고, 범위 밖 redirect가 접속 전에 차단되는 기존 검증도 유지했다. `cargo test --locked --manifest-path desktop/Cargo.toml -p artex-host network:: -- --nocapture`는 3건 통과했다. 실제 사이트·사용자 키를 사용하지 않았다.

WebFetch·web_search·ExecuteExtraTool 수락 행에는 실행 계층의 추가 근거만 기록했다. 이전 81개 native 종단 검증과 이번 헤더 검증을 구분하며, 이번에 전체 81개 경로를 재실행한 것으로 계산하지 않는다.

빌드·실행 파일 해시·자체 시험 근거는 저장소 밖 `.organization/user-agent-spectre-20261204/verification.json`에 기록한다. 표준 실행 파일은 `desktop/dist/ARTEX-Windows/ARTEX.exe`다.
