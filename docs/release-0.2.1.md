# ARTEX Desktop v0.2.1

2026-12-05 · Windows x64 GNU

## 한국어

승인한 다크 그레이 시안을 기준으로 Rust 네이티브 UI의 배치와 정보 위계를 다시 구성했다.

- 프로젝트 개요: 대상 표·최근 대화의 비대칭 패널과 전체 너비 실행 현황을 제공한다.
- 탐색: 통합 제목 표시줄, 프로젝트 전환, 접을 수 있는 고급 도구와 하단 공통 설정을 정리했다. 동작하지 않는 상세·빈 일괄 메뉴는 표시하지 않는다.
- 대화: 넓은 본문, 두 줄 목록, 명확한 체크박스, 모델·첨부·참조·전송 입력 영역과 도구·승인 카드를 적용했다.
- 대상 보고서: 발행 당시 자료로 검사·발견·개선안을 읽기 쉽게 표시한다. 필터·발행 이력·목차·원문 내보내기와 증거 변경 경고를 보존한다.
- 작은 창의 체크박스 잘림과 프로젝트 메뉴 종료 후 입력 포커스를 보완했다. 배경 조회와 실제 사용자 작업의 상태를 구분한다.

기존 v3 프로젝트, SQLite 저장, 공통 모델·키·에이전트·도구·스킬 설정을 유지한다. 데이터 초기화나 별도 웹 서버 설치가 필요한 변경이 아니다. 이전 Windows DX12/WARP 경로도 유지한다.

[UI 변경과 구성요소 검증](reference-ui-rebuild-20261205.md)은 배포 전 로컬 이력이다. 정식 패키지는 해당 소스의 전체 회귀, 실제 창·정상 종료·GPU/CPU 렌더링·아이콘·고지·무결성 검증을 별도로 거친다. 정확한 소스 commit과 실행 파일은 배포물의 `BUILD-INFO.json` 및 `SHA256SUMS.txt`로 확인한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. 교체 전 앱을 저장·종료하고 프로젝트와 공통 설정을 백업한다. [실행·업데이트 안내](download-and-run.md)를 참고한다. 배포 범위는 서명되지 않은 Windows x64 프로그램이며, macOS·Arch 실기기나 사용자 VM 전체의 수락을 뜻하지 않는다. 과거 릴리스는 보존한다.

소스 검증: 서비스 45건, 호스트 82건, UI 304건, 공통 실행 계층 504건을 통과했다. 기본 UI 실행에서 제외한 알림·실제 GPU 실패 전환 2건도 별도 환경에서 통과했고, 배포 스크립트 시험 16건과 실제 창·두 번째 실행·아이콘·GPU/WARP 4개 조합을 확인했다. 최초 시험 실패와 재검증 범위는 [배포 전 검증 기록](release-0.2.1-verification.json)에 구분했다.

## English

The Rust-native UI has been rebuilt around the approved dark gray desktop reference.

- The project overview combines a target table and recent conversations in asymmetric panels, followed by full-width execution status.
- Navigation now has one integrated titlebar, project switching, collapsible advanced tools and shared settings at the foot of the sidebar. Inoperative detail and empty batch menus are hidden.
- Chat has a wide transcript, two-line conversation rows, visible checkboxes, model/attachment/reference/send controls, and tool/approval cards.
- Target reports present checks, findings and repair guidance from the published capture. Filters, revisions, navigation, exact Markdown export and stale-evidence warnings remain available.
- Small-window checkbox clipping and focus after closing a project menu have been corrected. Background reads are distinguished from user operations.

Existing v3 projects, SQLite persistence and shared model/key/agent/tool/Skill configuration are preserved. This is not a data reset or a new web-server dependency. Windows DX12/WARP rendering is retained.

The [UI component verification record](reference-ui-rebuild-20261205.md) describes earlier local work. Distribution additionally requires full regression and actual window, shutdown, GPU/CPU, icon, notice and integrity checks. The packaged `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact source commit and binary.

Extract the entire ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. Save and close the app and back up projects and shared settings before replacing it. See the [download/upgrade guide](download-and-run.md), available in Korean. Distribution is unsigned Windows x64; it does not qualify physical macOS/Arch Linux or every user's VM. Previous releases remain unchanged.

Source checks passed: 45 service, 82 host, 304 UI and 504 shared-runtime tests. The two environment-gated UI cases (loopback notifications and real GPU-device rejection/WARP fallback) passed separately, along with 16 release-script tests and actual window, second-launch, icon and four GPU/WARP combinations. The [verification record](release-0.2.1-verification.json) distinguishes the initial failures from the passing rerun.

## 简体中文

按照已确认的深灰色桌面设计，重新构建了 Rust 原生界面的布局与信息层次。

- 项目概览采用不对称的分析目标表与最近对话面板，下方显示全宽执行状态。
- 导航整合了标题栏、项目切换、可折叠高级工具和侧栏底部的共享设置；隐藏无效详情按钮和空的批量菜单。
- 对话提供更宽的正文、双行列表、清晰复选框，以及模型、附件、引用、发送和工具审批控件。
- 目标报告根据发布时的资料显示检查、发现和改进建议，保留筛选、历史版本、目录、原始 Markdown 导出与证据变化提示。
- 修复小窗口复选框裁切和项目菜单关闭后的输入焦点问题，区分后台读取和用户操作状态。

保留现有 v3 项目、SQLite 存储以及共享模型、密钥、智能体、工具和技能设置；不会重置数据或增加网页服务器依赖。保留 Windows DX12/WARP 渲染路径。

[界面组件验证记录](reference-ui-rebuild-20261205.md)属于此前本地开发记录。正式分发还需通过完整回归、真实窗口、正常退出、GPU/CPU、图标、声明和完整性检查。程序包中的 `BUILD-INFO.json` 与 `SHA256SUMS.txt` 标识准确的源码 commit 与程序。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`。替换前保存并关闭应用，备份项目及共享设置。参阅韩语[下载与更新指南](download-and-run.md)。本次提供未签名 Windows x64 程序，不代表已验收 macOS、Arch 实机或所有虚拟机。保留此前发布版本。

源码验证通过：服务 45 项、主机 82 项、界面 304 项、共享执行层 504 项。另行通过了通知和真实 GPU 失败后 WARP 回退 2 项环境测试、16 项发布脚本测试，以及真实窗口、二次启动、图标和 4 种 GPU/WARP 组合。首次失败及重新验证范围见[验证记录](release-0.2.1-verification.json)。
