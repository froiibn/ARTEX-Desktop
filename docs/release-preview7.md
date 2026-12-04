# ARTEX Desktop v0.2.0-preview.7

2026-12-04 · Windows x64 GNU Preview

## 한국어

최근 개발한 프로젝트·분석 대상 구조와 UI 개선을 포함하는 Windows 시험 버전이다.

- **프로젝트 목록:** 이름만 입력해 생성하고 좌측 목록에서 다시 연다. 저장 위치는 앱이 관리하며 전환 전 실행 정리·저장을 확인한다. 단순히 목록을 보거나 프로젝트를 여는 것으로 분석을 시작하지 않는다.
- **분석 대상:** 프로젝트 아래 도메인·IP와 대화를 별도로 관리한다. 발견 사항·증거·분석 이력·발행 보고서는 대상별로 연결한다. 대화에서 선택한 대상의 범위를 실행 수락 시 고정하며, 다른 대상의 실행으로 바꾸는 요청을 거부한다.
- **화면과 실행 설정:** LLM 설정의 저장·연결 확인을 단순화하고, 대화 폭·스크롤을 개선하며 Markdown 보고서를 렌더링한다. 에이전트 실행 시간 `0`은 무제한, 양수 제한은 그대로 적용한다. 공통 LLM·키·에이전트·도구·스킬 설정과 프로젝트별 Bypass를 유지한다.
- **도구 회귀 수정:** 대상별 자산 범위, 자식 분석 예약, 명시한 작업의 조회, 대상별 발견 상세·증거, 대상 없는 일반 대화의 실행 경계를 보완했다. 앱 기본 웹 조회·검색의 User-Agent는 `spectre`다. 외부 프로그램·MCP·LLM 공급자 요청과 사용자가 명시한 별도 헤더까지 일괄 변경하지 않는다.
- **배포 검증:** 화면 목록을 소스의 `Section::ALL`에서 읽어 실제 네이티브 창과 대조한다. 이전 23개 고정 수치 대신 현재 24개 화면의 이름과 순서를 검사하며, 기존 서비스·아이콘·고지·개인정보 검증은 유지한다. Windows PowerShell 5.1과 PowerShell 7에서 UTF-8 화면 이름·순서 비교를 각각 확인했다.

**호환성:** 새 업무 프로젝트는 형식 v3 / 대상 모델 v1이다. 기존 테스트 자료 초기화를 허용한 설계 변경이며, 구형 v1/v2 업무 자료를 v3로 자동 이전하지 않는다. 원래 자료와 공통 앱 설정을 삭제하지 않는다. 업데이트 전에 기존 작업공간 전체와 공통 설정을 백업하고 [실행·업데이트 안내](download-and-run.md)를 확인한다.

**검증 범위:** 새 구조에서 Windows 격리 네이티브 E2E 27개 시나리오로 81/81개 등록 도구의 입력→수락/실행→SQLite 저장→표시→읽기 전용 재열기를 검증했다. [도구별 근거](project-tools-e2e-20261204.md), [프로젝트 목록 수락](project-library-acceptance-20261204.json), [대상 구조 수락](project-target-acceptance-20261204.md)을 참고한다. 이 기록과 전체 회귀·실행 파일 시험·실제 창 검증을 함께 사용한다. 과거 preview.6의 339개 수락 기록은 당시 결과로 보존하며 새 구조의 모든 기능·모든 플랫폼 안정판 수락으로 확대하지 않는다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. 코드 서명·설치 프로그램·자동 업데이트·macOS/Arch 패키지는 제공하지 않는다. 실제 외부 계정/OS 키 저장소, 기본 다중 에이전트 전체 fan-out, 장시간·부하·절전/전원 장애와 macOS·Arch 실기기 수락은 별도 검증 범위다. 외부 도구·키·사용자 자료·원시 감사 로그는 포함하지 않는다. 같은 릴리스의 `BUILD-INFO.json`과 `SHA256SUMS.txt`로 정확한 commit·실행 파일·대응 소스·고지를 확인한다. preview.6 태그와 파일은 보존한다.

## English

This Windows preview includes the recent project/analysis-target structure and UI improvements.

- Create projects by name and reopen them from the sidebar. The app manages storage and confirms cleanup/save before switching. Listing or opening projects does not start analysis.
- Domains and IPs are analysis targets beneath a project; conversations form a separate layer. Findings, evidence, history and published reports belong to targets. Admission pins target scope and rejects cross-target task overrides.
- LLM setup combines saving and connection checks. Chats use a wider column and edge scrollbar; reports render Markdown. An agent time limit of `0` is unlimited, while positive limits remain enforced. LLMs, keys, agents, tools and Skills stay shared; Bypass stays project-specific.
- Tool fixes cover target-scoped assets, child-analysis scheduling, explicitly requested task reads, target-local finding detail/evidence and no-target conversation boundaries. The default app web-fetch/search User-Agent is `spectre`; external programs, MCP, LLM requests and explicit header overrides retain their own behavior.
- Release verification derives the screen inventory from `Section::ALL` and compares exact names/order against the native window. This replaces the stale fixed count of 23 with the current 24-screen source inventory while preserving existing service, icon, notice and privacy gates. UTF-8 label/order comparison is verified separately in Windows PowerShell 5.1 and PowerShell 7.

**Compatibility:** new projects use format v3 / target model v1. This is the agreed redesign allowing old test data to be reset; v1/v2 business data is not automatically migrated to v3. Original data and shared app settings are not deleted. Back up complete old workspaces and common settings before updating; see [upgrade guidance](download-and-run.md).

**Scope:** 27 isolated Windows native E2E scenarios exercise all 81 registered tools through input, admission/execution, SQLite, display and read-only reopen. See [tool evidence](project-tools-e2e-20261204.md), [project-library acceptance](project-library-acceptance-20261204.json) and [target acceptance](project-target-acceptance-20261204.md). These records supplement full regression, executable self-tests and actual-window checks. The older preview.6 339-entry acceptance record remains historical; it does not certify every new-model feature or every platform.

Extract the complete ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. No code signing, installer, automatic updates or macOS/Arch packages are provided. Real external accounts/OS vaults, full default multi-agent fan-out, long-running/load/sleep/power-failure tests and physical macOS/Arch acceptance remain separate gates. External tools, keys, user data and raw audit logs are excluded. The release's `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact commit, binary, corresponding source and notices. Existing preview.6 assets remain intact.

## 简体中文

本 Windows 预览版包含近期的项目/分析目标结构及界面改进。

- 输入名称创建项目，从侧栏重新打开。应用管理存储，切换前确认清理与保存。查看列表或打开项目不会启动分析。
- 域名和 IP 是项目下的分析目标，对话为独立层级。发现项、证据、历史及发布报告按目标关联。执行受理时固定目标范围，拒绝跨目标覆盖任务。
- LLM 设置合并保存与连接检查，扩大对话宽度并将滚动条置于边缘，报告以 Markdown 渲染。智能体时间限制 `0` 表示无限制，正数仍限制执行。LLM、密钥、智能体、工具和技能保持共享，Bypass 按项目保存。
- 工具修复涵盖目标资产范围、子分析调度、明确指定任务的查询、目标自身发现详情与证据，以及无目标对话的执行边界。应用默认网页获取/搜索 User-Agent 为 `spectre`；不统一覆盖外部程序、MCP、LLM 请求或明确指定的请求头。
- 发布验证从源码 `Section::ALL` 获取画面清单，严格比较原生窗口的名称和顺序，以当前 24 个画面替换旧固定数值 23，并保留服务、图标、声明及隐私验证。已分别在 Windows PowerShell 5.1 和 PowerShell 7 验证 UTF-8 名称及顺序比较。

**兼容性：** 新项目使用格式 v3 / 目标模型 v1。这是已同意可重置旧测试资料的重设计，不自动把 v1/v2 业务资料迁移至 v3，也不删除原资料或通用应用设置。更新前备份完整旧工作区及通用设置，参阅[更新说明](download-and-run.md)。

**验证范围：** 27 个 Windows 隔离原生端到端场景覆盖全部 81 个注册工具，从输入、受理/执行、SQLite 保存、显示到只读重新打开。参阅[工具证据](project-tools-e2e-20261204.md)、[项目列表验收](project-library-acceptance-20261204.json)及[目标验收](project-target-acceptance-20261204.md)。这些记录与完整回归、程序自测及真实窗口检查配合使用。preview.6 的 339 项验收为历史记录，不代表新模型所有功能或所有平台均已稳定。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`。不提供代码签名、安装程序、自动更新或 macOS/Arch 包。真实外部账户/系统密钥库、默认多代理完整执行、长时间/负载/休眠/电源故障及 macOS/Arch 实机验收仍需分别验证。不包含外部工具、密钥、用户资料或原始审计日志。同一发布版本的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识准确的 commit、程序、对应源码及声明，保留原 preview.6 文件。
