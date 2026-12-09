# ARTEX Desktop v0.2.5

2026-12-09 · Windows x64 GNU

## 한국어

프로젝트를 만들기 전에도 공통 설정을 쓸 수 있게 하고, 프로젝트 개요의 두 카드를 같은 폭과 같은 간격으로 맞췄다. 명령, 저장 형식, 요청 조건은 바꾸지 않았다.

- 프로젝트가 열려 있지 않아도 왼쪽 아래 `공통 설정`의 여섯 화면(LLM 모델·에이전트·도구·MCP·Skills·앱 설정)을 열고 저장할 수 있다. `☰ → 설정`의 네 항목도 같은 화면을 연다. 이전에는 프로젝트를 먼저 만들어야 했다. 여기서 저장한 모델과 설정은 다음에 만들거나 여는 프로젝트에 그대로 적용된다.
- 프로젝트 없이 설정을 여는 동안 왼쪽 패널은 프로젝트 목록을 그대로 보여 준다. 프로젝트별 값인 Bypass와 프로젝트 전용 화면은 나오지 않고, 설정 화면의 `추가 관리`는 그대로 쓴다. 이때 앱은 앱 프로필 아래의 설정 전용 저장소를 열며, 이 저장소는 프로젝트 목록과 최근 기록에 나오지 않는다.
- 설정 화면에서 프로젝트를 만들거나 고르면 "프로젝트 전환" 확인 없이 넘어간다. 저장하지 않은 양식 초안은 이때 버려지므로 각 양식의 저장 버튼을 먼저 누른다.
- 설정만 열어 둔 채 PC가 절전되면 프로젝트 목록으로 돌아간다. 설정 전용 저장소를 `중단한 프로젝트 다시 열기`로 제시하지 않는다.
- **프로젝트 개요**의 분석 대상·최근 대화 카드가 같은 폭이 되었고(이전 62:38), 두 카드 사이 간격이 아래 실행 현황과의 간격과 같아졌다. 좁아진 대상 표가 기본 창에서 `발견`·`최근 분석` 열을 잃지 않도록 다섯 열을 그리는 기준을 함께 바꿨다.
- `＋ 분석 대상` 버튼을 화면 머리에서 **분석 대상** 카드 머리로 옮겼다. **최근 대화** 카드의 `＋ 새 대화`와 같은 자리이며 누른 뒤의 동작은 그대로다.

기존 프로젝트, SQLite 저장, 공통 모델·키·에이전트·도구·스킬 설정을 그대로 사용한다. 데이터 초기화나 새 의존성 설치는 필요 없다. 프로젝트가 열려 있을 때의 설정 화면, 프로젝트 사이의 전환 확인, 공통 설정의 저장·복구 순서는 바꾸지 않았다.

변경 내용과 하지 않은 것은 [공통 설정 안내](shared-application-settings.md)의 "2026-12-09 프로젝트 없이 공통 설정 열기" 절과 [다크 그레이 네이티브 UI 기록](dark-gray-native-ui.md)의 2026-12-09 절에 있다. 프로젝트 없이 모델을 저장해 첫 프로젝트에 적용되는 경로와 절전 처리는 시험으로 확인했다. 실제 창에서는 글자 입력을 하지 않았으므로 설정 화면 열기, 메뉴, `추가 관리` 서랍, 종료와 재실행까지만 보았다. 실제 공급자에 대한 연결 확인, 설정 전용 저장소에서의 `추가 관리` 개별 명령(모델 풀 상태 조회 1건만 실행), 실제 OS 절전은 확인하지 않았다. 정식 배포는 버전이 반영된 소스의 전체 회귀, 실행 파일 자체 시험·실제 창·정상 종료·아이콘·GPU/WARP, 배포 고지와 아카이브 검증을 별도로 요구한다. 최종 소스 commit과 실행 파일은 배포물의 `BUILD-INFO.json` 및 `SHA256SUMS.txt`로 확인한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. [실행·업데이트 안내](download-and-run.md)를 참고한다. 이번 패키지는 Windows x64이며 macOS·Arch 실기기, 모든 VM, 상용 모델이나 임의 외부 도구 전체의 수락을 뜻하지 않는다. 이전 릴리스는 보존한다.

소스 회귀 통과: native-core: 45 / native-host: 82 / native-ui: 326 / shared-regression: 504. 기본 UI 실행에서 제외한 알림·실제 GPU 실패 전환 2건도 별도 환경에서 통과했다. 배포 스크립트 16건과 실제 창·두 번째 실행·아이콘·GPU/WARP 4개 조합을 확인했다. [이번 소스 검증 기록](release-0.2.5-verification.json)을 참고한다.

## English

Shared settings can now be used before any project exists, and the two cards on the project overview have the same width and even gaps. Commands, storage formats and request conditions are unchanged.

- The six `공통 설정` (shared settings) screens at the bottom left — LLM models, agents, tools, MCP, Skills and app settings — can be opened and saved without an open project. The four entries under `☰ → 설정` (Settings) open the same screens. Previously a project had to be created first. Models and settings saved there apply to the next project that is created or opened.
- While settings are open without a project, the left panel keeps showing the project list. Bypass, which is a per-project value, and project-only screens are not shown; `추가 관리` (more management) on the settings screens remains available. The app opens a settings-only store under the app profile, which appears neither in the project list nor in the recent history.
- Creating or choosing a project from the settings screens proceeds without the project-switch confirmation. Unsaved form drafts are discarded at that point, so press each form's save button first.
- If the PC goes to sleep while only settings are open, the app returns to the project list. The settings-only store is not offered as an interrupted project to reopen.
- The target card and the recent-conversation card on the **project overview** now have the same width (previously 62:38), and the gap between them equals the gap to the run status below. The rule for drawing all five columns of the target table was adjusted so that the narrower table keeps its findings and latest-analysis columns in the default window.
- The `＋ 분석 대상` (add target) button moved from the screen header into the header of the target card, the same position as `＋ 새 대화` (new conversation) on the recent-conversation card. What it does when pressed is unchanged.

Existing projects, SQLite persistence and shared model/key/agent/tool/Skill settings are retained. No data reset or new dependency is required. The settings screens of an open project, the confirmation when switching between projects, and the save/recovery order of shared settings are unchanged.

Changes and what was left unchanged are recorded in Korean in the "2026-12-09" section of the [shared settings guide](shared-application-settings.md) and the 2026-12-09 section of the [dark gray native UI record](dark-gray-native-ui.md). Saving a model without a project and finding it in the first project, and the sleep handling, were verified by tests. No text was typed in an actual window, so the actual-window observation covers opening the settings screens, the menus, the management drawer, shutdown and restart only. The connection check against a real provider, individual management commands in the settings-only store (only the model-pool status query was run) and a real OS sleep were not verified. Distribution additionally requires full regression of the versioned source, packaged self-test/window/shutdown/icon/GPU/WARP checks, notices and archive integrity. The packaged `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact final commit and executable.

Extract the entire ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. See the Korean [download/upgrade guide](download-and-run.md). This package is Windows x64; it does not qualify physical macOS/Arch, every VM, commercial models or arbitrary external tools. Earlier releases remain unchanged.

Source checks passed: native-core: 45 / native-host: 82 / native-ui: 326 / shared-regression: 504. The two environment-gated cases passed separately, together with 16 release-script tests and actual window/second-launch/icon/four GPU-WARP combinations. See the [source verification record](release-0.2.5-verification.json).

## 简体中文

现在无需先创建项目即可使用共享设置，并使项目概览的两张卡片宽度相同、间距一致。命令、存储格式和请求条件均未改变。

- 即使没有打开项目，也可以打开并保存左下角 `공통 설정`（共享设置）的六个界面：LLM 模型、智能体、工具、MCP、Skills 和应用设置。`☰ → 설정`（设置）下的四个菜单项打开相同的界面。此前必须先创建项目。在此保存的模型和设置会应用到之后创建或打开的项目。
- 在没有项目的情况下打开设置时，左侧面板仍显示项目列表。按项目保存的 Bypass 和项目专用界面不会显示；设置界面的 `추가 관리`（更多管理）仍可使用。此时应用会打开应用配置下的设置专用存储，它不会出现在项目列表和最近记录中。
- 从设置界面创建或选择项目时，不再出现“切换项目”确认。未保存的表单草稿会在此时丢弃，请先点击各表单的保存按钮。
- 仅打开设置时电脑进入睡眠，应用会回到项目列表，不会把设置专用存储作为“重新打开已中断的项目”提供。
- **项目概览**中的分析目标卡片与最近对话卡片宽度相同（此前为 62:38），两张卡片之间的间距与下方运行状态的间距一致。同时调整了目标表显示全部五列的条件，使变窄的表格在默认窗口中仍保留发现项和最近分析两列。
- `＋ 분석 대상`（添加分析目标）按钮从界面顶部移到分析目标卡片的标题栏，与最近对话卡片的 `＋ 새 대화`（新对话）位置相同。点击后的行为不变。

保留现有项目、SQLite 存储及共享模型/密钥/智能体/工具/技能设置；无需重置数据或安装新依赖。已打开项目时的设置界面、项目之间切换时的确认以及共享设置的保存与恢复顺序均未改变。

改动及未改动事项记录在韩语[共享设置指南](shared-application-settings.md)的“2026-12-09”小节和[深灰原生界面记录](dark-gray-native-ui.md)的 2026-12-09 小节。无项目时保存模型并在第一个项目中生效的路径以及睡眠处理已通过测试验证。未在真实窗口中输入文字，因此真实窗口只确认了打开设置界面、菜单、管理抽屉、退出和重新启动。未验证对真实服务商的连接检查、设置专用存储中的各项管理命令（仅执行了模型池状态查询一项）以及真实的系统睡眠。本次正式分发还需通过版本化源码完整回归、程序包自检、真实窗口、正常退出、图标、GPU/WARP、声明与归档完整性检查。程序包的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识最终 commit 与程序。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`，参阅韩语[下载与更新指南](download-and-run.md)。本次仅提供 Windows x64 程序，不代表已验收 macOS/Arch 实机、所有虚拟机、商业模型或任意外部工具。保留此前发布版本。

源码回归通过：native-core: 45 / native-host: 82 / native-ui: 326 / shared-regression: 504。另行通过 2 项环境测试、16 项发布脚本测试，以及真实窗口、二次启动、图标和 4 种 GPU/WARP 组合，见[源码验证记录](release-0.2.5-verification.json)。
