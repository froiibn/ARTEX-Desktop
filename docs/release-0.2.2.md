# ARTEX Desktop v0.2.2

2026-12-05 · Windows x64 GNU

## 한국어

대화 목록과 메시지 입력을 개선했다.

- 긴 분석 대상 정보가 있는 대화 목록이 지정 폭을 넘어 본문을 밀던 문제를 수정했다. 두 줄 목록을 폭 안에서 표시하고 전체 정보는 마우스를 올려 확인한다.
- 사용자 메시지를 읽기 영역 오른쪽에 정렬했다. 짧은 메시지는 내용에 맞는 배경으로 표시하고 긴 문장은 줄바꿈한다.
- **Enter로 전송**, **Shift+Enter로 줄바꿈**한다. Ctrl/Cmd+Enter도 유지한다. 한글 등 IME 조합·확정 프레임과 키 반복은 일반 Enter 전송과 구분한다.

기존 프로젝트, SQLite 저장, 공통 모델·키·에이전트·도구·스킬 설정과 기존 전송 Prepare/CAS 경로를 사용한다. 데이터 초기화나 새 의존성 설치를 요구하는 변경이 아니다.

[배포 전 UI 검증](chat-ui-fixes-20261205.md)은 관련 82개 named 시험과 넓은/작은 실제 창의 로컬 기록이다. 정식 배포는 버전이 반영된 소스의 전체 회귀, 실행 파일 자체 시험·실제 창·정상 종료·아이콘·GPU/WARP, 배포 고지와 아카이브 검증을 별도로 요구한다. 최종 소스 commit과 실행 파일은 배포물의 `BUILD-INFO.json` 및 `SHA256SUMS.txt`로 확인한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. [실행·업데이트 안내](download-and-run.md)를 참고한다. 이번 패키지는 Windows x64이며 macOS·Arch 실기기, 모든 VM, 상용 모델이나 임의 외부 도구 전체의 수락을 뜻하지 않는다. 이전 릴리스는 보존한다.

소스 회귀 통과: native-core: 45 / native-host: 82 / native-ui: 308 / shared-regression: 504. 기본 UI 실행에서 제외한 알림·실제 GPU 실패 전환 2건도 별도 환경에서 통과했다. 배포 스크립트 16건과 실제 창·두 번째 실행·아이콘·GPU/WARP 4개 조합을 확인했다. [이번 소스 검증 기록](release-0.2.2-verification.json)을 참고한다.

## English

Improved the conversation list, message placement and keyboard input.

- Long linked-target information no longer expands the conversation list beyond its width and pushes the transcript aside. Both list lines are bounded; hover to read the full information.
- User messages align to the right of the reading column, with content-sized backgrounds and wrapped long text.
- **Enter sends** and **Shift+Enter inserts a new line**. Ctrl/Cmd+Enter remains available. IME composition/commit frames and key repeats are distinguished from an ordinary Enter send.

Existing projects, SQLite persistence, shared model/key/agent/tool/Skill settings and the established Prepare/CAS send path are retained. No data reset or new dependency is required.

The [earlier UI verification](chat-ui-fixes-20261205.md), available in Korean, covers 82 related named tests and actual wide/narrow local windows. Distribution additionally requires full regression of the versioned source, packaged self-test/window/shutdown/icon/GPU/WARP checks, notices and archive integrity. The packaged `BUILD-INFO.json` and `SHA256SUMS.txt` identify the exact final commit and executable.

Extract the entire ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. See the Korean [download/upgrade guide](download-and-run.md). This package is Windows x64; it does not qualify physical macOS/Arch, every VM, commercial models or arbitrary external tools. Earlier releases remain unchanged.

Source checks passed: native-core: 45 / native-host: 82 / native-ui: 308 / shared-regression: 504. The two environment-gated cases passed separately, together with 16 release-script tests and actual window/second-launch/icon/four GPU-WARP combinations. See the [source verification record](release-0.2.2-verification.json).

## 简体中文

改进对话列表、用户消息位置及键盘输入。

- 修复关联目标信息过长时列表超出指定宽度、挤压对话正文的问题。两行信息分别限制显示宽度，悬停可查看完整内容。
- 用户消息在阅读区域右侧对齐，短消息的背景随内容收缩，长文本自动换行。
- **Enter 发送，Shift+Enter 换行**，保留 Ctrl/Cmd+Enter。输入法组合/确认帧和按键重复与普通 Enter 发送分别处理。

保留现有项目、SQLite 存储、共享模型/密钥/智能体/工具/技能设置及原有 Prepare/CAS 发送流程；无需重置数据或安装新依赖。

此前的韩语[界面验证记录](chat-ui-fixes-20261205.md)涵盖 82 项相关测试和真实宽/窄窗口。本次正式分发还需通过版本化源码完整回归、程序包自检、真实窗口、正常退出、图标、GPU/WARP、声明与归档完整性检查。程序包的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识最终 commit 与程序。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`，参阅韩语[下载与更新指南](download-and-run.md)。本次仅提供 Windows x64 程序，不代表已验收 macOS/Arch 实机、所有虚拟机、商业模型或任意外部工具。保留此前发布版本。

源码回归通过：native-core: 45 / native-host: 82 / native-ui: 308 / shared-regression: 504。另行通过 2 项环境测试、16 项发布脚本测试，以及真实窗口、二次启动、图标和 4 种 GPU/WARP 组合，见[源码验证记录](release-0.2.2-verification.json)。
