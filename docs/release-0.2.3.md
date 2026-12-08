# ARTEX Desktop v0.2.3

2026-12-08 · Windows x64 GNU

## 한국어

화면의 일관성과 읽기 쉬움을 개선했다. 명령, 저장 형식, 요청 조건은 바꾸지 않았다.

- 모든 화면이 같은 글자 크기·굵기, 입력 칸 높이, 체크박스, 스크롤 막대, 상태 칩을 쓴다. 제목은 Noto Sans KR SemiBold로 그린다. 모델·설정·승인·실행·파일·보관함·추가 관리 화면도 대화·분석 대상 화면과 같은 틀이다.
- 화면에 그대로 보이던 영문·내부 이름을 한국어 표시 이름으로 바꿨다. 실행·변경 기록의 이벤트 34종, 삭제 미리보기의 차단 사유 3종, 추가 관리 양식의 필드 이름 100개, 분석 대상 종류가 대상이다. 원래 이름은 마우스를 올리면 보인다.
- 프로젝트를 연 상태의 **프로젝트 개요**에서도 왼쪽 메뉴가 그대로 보인다. 다른 프로젝트는 왼쪽 위 프로젝트 이름 버튼에서 고르고, 프로젝트 검색과 최근 프로젝트 목록은 **모든 프로젝트** 화면에 있다.
- **에이전트 실행** 화면을 실행 목록, 선택한 실행, 동작 한 줄 순서로 정리했다. 같은 대화를 여는 버튼 두 개는 `실행의 대화 열기` 하나로 합쳤다.
- 목록의 일괄 선택 줄은 행을 체크했을 때만 보인다. 목록 패널의 기본 폭을 280px로 맞췄고, 직접 만들 항목이 없는 `에이전트 실행`·`실행 승인` 목록에서는 `＋` 버튼을 없앴다.
- 목록과 메시지의 짧은 시각에서 `· 현지`를 뺐다(예: `16:50:49`). 상세의 긴 표기와 저장된 시각은 그대로다.

기존 프로젝트, SQLite 저장, 공통 모델·키·에이전트·도구·스킬 설정을 그대로 사용한다. 데이터 초기화나 새 의존성 설치는 필요 없다. 제목용 글꼴 한 벌이 실행 파일에 추가되어 크기가 약 6MB 늘었다.

화면별 변경과 하지 않은 것은 [다크 그레이 네이티브 UI 기록](dark-gray-native-ui.md)의 2026-12-07·12-08 절에 있다. 마우스를 올렸을 때의 표시와 행을 체크한 뒤의 일괄 선택 줄은 시험으로 확인했고 실제 창에서는 보지 못했다. 정식 배포는 버전이 반영된 소스의 전체 회귀, 실행 파일 자체 시험·실제 창·정상 종료·아이콘·GPU/WARP, 배포 고지와 아카이브 검증을 별도로 요구한다. 최종 소스 commit과 실행 파일은 배포물의 `BUILD-INFO.json` 및 `SHA256SUMS.txt`로 확인한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. [실행·업데이트 안내](download-and-run.md)를 참고한다. 이번 패키지는 Windows x64이며 macOS·Arch 실기기, 모든 VM, 상용 모델이나 임의 외부 도구 전체의 수락을 뜻하지 않는다. 이전 릴리스는 보존한다.

소스 회귀 통과: native-core: 45 / native-host: 82 / native-ui: 321 / shared-regression: 504. 기본 UI 실행에서 제외한 알림·실제 GPU 실패 전환 2건도 별도 환경에서 통과했다. 배포 스크립트 16건과 실제 창·두 번째 실행·아이콘·GPU/WARP 4개 조합을 확인했다. [이번 소스 검증 기록](release-0.2.3-verification.json)을 참고한다.

## English

Improved visual consistency and readability. Commands, storage formats and request conditions are unchanged.

- Every screen now shares the same text sizes and weights, input height, checkboxes, scroll bars and status chips. Headings use Noto Sans KR SemiBold. The model, settings, approval, run, file, archive and additional-management screens use the same frame as the conversation and target screens.
- English and internal names that were shown as-is now have Korean display names: 34 event names in the activity log, 3 blocking reasons in the deletion preview, 100 field names in the additional-management forms, and the analysis target kind. Hover to see the original name.
- The left menu stays visible on the **project overview** of an open project. Choose another project from the project-name button at the top left; project search and the recent-project list are on the **All projects** screen.
- The **agent run** screen is ordered as run list, selected run, then one row of actions. Two buttons that opened the same conversation were merged into one.
- The bulk-selection row of a list appears only after a row is checked. List panels share a 280px default width, and the `＋` button was removed from the agent-run and approval lists, where nothing can be created by hand.
- Short times in lists and messages no longer carry the local-time suffix (for example `16:50:49`). The long form in details and the stored time are unchanged.

Existing projects, SQLite persistence and shared model/key/agent/tool/Skill settings are retained. No data reset or new dependency is required. One additional heading font is embedded, which makes the executable about 6 MB larger.

Per-screen changes and what was left unchanged are recorded in Korean in the 2026-12-07 and 2026-12-08 sections of the [dark gray native UI record](dark-gray-native-ui.md). Hover text and the bulk-selection row after checking a row were verified by tests, not in an actual window. Distribution additionally requires full regression of the versioned source, packaged self-test/window/shutdown/icon/GPU/WARP checks, notices and archive integrity. The packaged `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact final commit and executable.

Extract the entire ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. See the Korean [download/upgrade guide](download-and-run.md). This package is Windows x64; it does not qualify physical macOS/Arch, every VM, commercial models or arbitrary external tools. Earlier releases remain unchanged.

Source checks passed: native-core: 45 / native-host: 82 / native-ui: 321 / shared-regression: 504. The two environment-gated cases passed separately, together with 16 release-script tests and actual window/second-launch/icon/four GPU-WARP combinations. See the [source verification record](release-0.2.3-verification.json).

## 简体中文

改进界面的一致性和可读性。命令、存储格式和请求条件均未改变。

- 所有界面使用相同的字号与字重、输入框高度、复选框、滚动条和状态标签。标题使用 Noto Sans KR SemiBold。模型、设置、审批、运行、文件、归档和附加管理界面与对话、分析目标界面采用同一框架。
- 界面上直接显示的英文及内部名称改为韩语显示名称：活动记录的 34 种事件、删除预览的 3 种阻止原因、附加管理表单的 100 个字段名以及分析目标类型。悬停可查看原始名称。
- 打开项目后，**项目概览**也保留左侧菜单。通过左上角的项目名称按钮切换项目；项目搜索和最近项目列表位于**所有项目**界面。
- **智能体运行**界面按运行列表、所选运行、一行操作的顺序排列。打开同一对话的两个按钮合并为一个。
- 列表的批量选择栏仅在勾选行后显示。列表面板默认宽度统一为 280px，并移除了无法手动创建条目的智能体运行、执行审批列表中的 `＋` 按钮。
- 列表和消息中的短时间不再带本地时间后缀（例如 `16:50:49`）。详情中的完整格式和存储的时间不变。

保留现有项目、SQLite 存储及共享模型/密钥/智能体/工具/技能设置；无需重置数据或安装新依赖。程序内新增一套标题字体，可执行文件约增大 6 MB。

各界面的改动及未改动事项记录在韩语[深灰原生界面记录](dark-gray-native-ui.md)的 2026-12-07 和 2026-12-08 小节。悬停显示和勾选行后的批量选择栏仅通过测试验证，未在真实窗口中确认。本次正式分发还需通过版本化源码完整回归、程序包自检、真实窗口、正常退出、图标、GPU/WARP、声明与归档完整性检查。程序包的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识最终 commit 与程序。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`，参阅韩语[下载与更新指南](download-and-run.md)。本次仅提供 Windows x64 程序，不代表已验收 macOS/Arch 实机、所有虚拟机、商业模型或任意外部工具。保留此前发布版本。

源码回归通过：native-core: 45 / native-host: 82 / native-ui: 321 / shared-regression: 504。另行通过 2 项环境测试、16 项发布脚本测试，以及真实窗口、二次启动、图标和 4 种 GPU/WARP 组合，见[源码验证记录](release-0.2.3-verification.json)。
