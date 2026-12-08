# ARTEX Desktop v0.2.4

2026-12-08 · Windows x64 GNU

## 한국어

제목 표시줄 메뉴의 결함을 고치고, 프로젝트 개요의 균형과 종합 보고서로 가는 길을 정리했다. 명령, 저장 형식, 요청 조건은 바꾸지 않았다.

- 왼쪽 위 `☰` 메뉴가 열린다. v0.2.3에서는 `☰`를 누른 뒤 `파일`·`보기`·`설정`·`도움말` 가운데 하나를 누르면 메뉴 전체가 닫혀 항목에 닿을 수 없었다. 이제 네 메뉴가 세로 목록으로 나오고 이름을 누르거나 올리면 옆으로 항목이 펼쳐진다. 메뉴의 항목, 명령, 단축키는 그대로다.
- **프로젝트 개요**의 분석 대상·최근 대화 카드가 같은 높이로 끝난다. 각 카드는 최근 대상 5개·대화 7개를 먼저 보여 주고, 나머지는 `더보기`로 10개씩 편다. `접기`로 되돌린다. 개요의 대상 순서는 **분석 대상** 목록과 같이 최근에 바뀐 것이 먼저다. 표 머리의 전체 선택은 보이는 줄에만 적용된다.
- 왼쪽 메뉴에 **종합 보고서** 항목이 생겼다. 새 화면이 아니라 기존 분석 대상 화면을 종합 보고서 탭으로 연다. 선택한 대상이 있으면 그 대상을, 없으면 가장 최근에 보고서를 발행한 대상을, 그것도 없으면 목록의 첫 대상을 연다.
- 개요의 `보고서` 숫자는 발행한 보고서가 있을 때 링크가 되어 가장 최근에 발행한 대상의 종합 보고서를 연다.
- 프로젝트 목록 화면의 **최근 프로젝트** 줄에서 이름 앞의 아이콘을 뺐다.

기존 프로젝트, SQLite 저장, 공통 모델·키·에이전트·도구·스킬 설정을 그대로 사용한다. 데이터 초기화나 새 의존성 설치는 필요 없다. 보고서 본문·발행·필터·내보내기는 바꾸지 않았다.

변경 내용과 하지 않은 것은 [다크 그레이 네이티브 UI 기록](dark-gray-native-ui.md)의 2026-12-08 "v0.2.3 이후" 네 절에 있다. `더보기`·`접기`를 누른 뒤의 화면, `☰` 메뉴 항목을 눌러 명령이 실행되는 것, 선택한 대상이 따로 있거나 발행한 보고서가 없을 때의 종합 보고서 진입은 시험으로 확인했고 실제 창에서는 보지 못했다. 정식 배포는 버전이 반영된 소스의 전체 회귀, 실행 파일 자체 시험·실제 창·정상 종료·아이콘·GPU/WARP, 배포 고지와 아카이브 검증을 별도로 요구한다. 최종 소스 commit과 실행 파일은 배포물의 `BUILD-INFO.json` 및 `SHA256SUMS.txt`로 확인한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. [실행·업데이트 안내](download-and-run.md)를 참고한다. 이번 패키지는 Windows x64이며 macOS·Arch 실기기, 모든 VM, 상용 모델이나 임의 외부 도구 전체의 수락을 뜻하지 않는다. 이전 릴리스는 보존한다.

소스 회귀 통과: native-core: 45 / native-host: 82 / native-ui: 324 / shared-regression: 504. 기본 UI 실행에서 제외한 알림·실제 GPU 실패 전환 2건도 별도 환경에서 통과했다. 배포 스크립트 16건과 실제 창·두 번째 실행·아이콘·GPU/WARP 4개 조합을 확인했다. [이번 소스 검증 기록](release-0.2.4-verification.json)을 참고한다.

## English

Fixed a defect in the title-bar menu and tidied the project overview and the way to the consolidated report. Commands, storage formats and request conditions are unchanged.

- The `☰` menu at the top left opens again. In v0.2.3, clicking `파일` (File), `보기` (View), `설정` (Settings) or `도움말` (Help) after opening `☰` closed the whole menu, so no item could be reached. The four menus are now a vertical list whose items unfold to the side on click or hover. Menu items, commands and shortcuts are unchanged.
- The target card and the recent-conversation card on the **project overview** end at the same height. Each card first shows the 5 most recent targets and the 7 most recent conversations; `더보기` (more) reveals 10 more at a time and `접기` (collapse) restores the preview. Targets on the overview are ordered like the target list, most recently changed first. The select-all checkbox in the table header applies to the visible rows only.
- The left menu has a new **종합 보고서** (consolidated report) entry. It is not a new screen: it opens the existing target screen on its report tab, for the selected target if there is one, otherwise for the target whose report was published most recently, otherwise for the first listed target.
- The `보고서` (reports) counter on the overview becomes a link when a published report exists and opens the report of the most recently published target.
- The icon in front of each name in the **recent projects** list of the project-list screen was removed.

Existing projects, SQLite persistence and shared model/key/agent/tool/Skill settings are retained. No data reset or new dependency is required. Report content, publishing, filters and export are unchanged.

Changes and what was left unchanged are recorded in Korean in the four 2026-12-08 "after v0.2.3" sections of the [dark gray native UI record](dark-gray-native-ui.md). The screen after pressing more/collapse, the commands behind the `☰` menu items, and the report entries with a separately selected target or without a published report were verified by tests, not in an actual window. Distribution additionally requires full regression of the versioned source, packaged self-test/window/shutdown/icon/GPU/WARP checks, notices and archive integrity. The packaged `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact final commit and executable.

Extract the entire ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. See the Korean [download/upgrade guide](download-and-run.md). This package is Windows x64; it does not qualify physical macOS/Arch, every VM, commercial models or arbitrary external tools. Earlier releases remain unchanged.

Source checks passed: native-core: 45 / native-host: 82 / native-ui: 324 / shared-regression: 504. The two environment-gated cases passed separately, together with 16 release-script tests and actual window/second-launch/icon/four GPU-WARP combinations. See the [source verification record](release-0.2.4-verification.json).

## 简体中文

修复标题栏菜单的缺陷，并整理项目概览以及进入综合报告的途径。命令、存储格式和请求条件均未改变。

- 左上角的 `☰` 菜单可以正常打开。在 v0.2.3 中，打开 `☰` 后点击 `파일`（文件）、`보기`（视图）、`설정`（设置）或 `도움말`（帮助）会关闭整个菜单，无法点到任何菜单项。现在四个菜单以纵向列表显示，点击或悬停名称后在旁边展开菜单项。菜单项、命令和快捷键不变。
- **项目概览**中的分析目标卡片与最近对话卡片高度一致。每张卡片先显示最近的 5 个目标和 7 个对话，`더보기`（更多）每次再展开 10 条，`접기`（收起）恢复预览。概览中的目标顺序与分析目标列表相同，最近变更的在前。表头的全选只作用于已显示的行。
- 左侧菜单新增**종합 보고서**（综合报告）项。它不是新界面，而是在综合报告标签页打开现有的分析目标界面：有已选目标时打开该目标，否则打开最近发布报告的目标，再否则打开列表中的第一个目标。
- 概览中的 `보고서`（报告）数字在存在已发布报告时成为链接，打开最近发布报告的目标的综合报告。
- 移除了项目列表界面**最近项目**各行名称前的图标。

保留现有项目、SQLite 存储及共享模型/密钥/智能体/工具/技能设置；无需重置数据或安装新依赖。报告内容、发布、筛选和导出均未改变。

改动及未改动事项记录在韩语[深灰原生界面记录](dark-gray-native-ui.md)中 2026-12-08 的四个“v0.2.3 之后”小节。点击更多/收起后的界面、`☰` 菜单项对应命令的执行，以及另有已选目标或没有已发布报告时进入综合报告的情况仅通过测试验证，未在真实窗口中确认。本次正式分发还需通过版本化源码完整回归、程序包自检、真实窗口、正常退出、图标、GPU/WARP、声明与归档完整性检查。程序包的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识最终 commit 与程序。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`，参阅韩语[下载与更新指南](download-and-run.md)。本次仅提供 Windows x64 程序，不代表已验收 macOS/Arch 实机、所有虚拟机、商业模型或任意外部工具。保留此前发布版本。

源码回归通过：native-core: 45 / native-host: 82 / native-ui: 324 / shared-regression: 504。另行通过 2 项环境测试、16 项发布脚本测试，以及真实窗口、二次启动、图标和 4 种 GPU/WARP 组合，见[源码验证记录](release-0.2.4-verification.json)。
