# ARTEX Desktop v0.2.0

2026-12-04 · Windows x64 GNU

## 한국어

가상머신·기본 디스플레이 드라이버 환경에서 `egui_glow requires opengl 2.0+`로 시작하지 못하던 Windows 그래픽 경로를 수정했다. 사용자 지시에 따라 이번 버전부터 `preview` 접미사 없이 일반 버전 번호를 사용한다.

- 기본 렌더러는 **DX12 GPU → Windows 내장 WARP CPU**다. GPU 장치 생성에 실패하면 다음 장치와 CPU 렌더러를 시도한다. 그래픽 준비 후 앱 서비스와 프로젝트를 연다.
- `ARTEX.exe --renderer software`로 CPU를 직접 선택할 수 있다. `hardware`와 기존 `opengl` 진단 옵션도 제공하며, 요청한 장치 종류를 조용히 바꾸지 않는다.
- 별도 Mesa·DXC DLL을 기본 배포에 추가하지 않는다. 실제 생성된 eframe 컨텍스트의 렌더러·장치·실패 이력은 앱 프로필의 `graphics-status.json`에 기록한다.
- 실제 GPU/DX12·WARP CPU·OpenGL 각각의 시작 화면과 새 프로젝트 실행을 확인했다. 프로젝트에서는 24개 화면과 캡처·정상 종료를 확인하고, 실제 GPU 장치 생성 실패 후 WARP로 전환하는 별도 시험도 통과했다. [구성요소 수락 기록](windows-graphics-acceptance-20261204.json)을 참고한다. 배포 패키지는 동일 실행 파일로 기본 모드·CPU 모드의 시작 화면/프로젝트 검사를 다시 통과해야 한다.
- 프로젝트·분석 대상·발견 사항·보고서의 v3 구조와 공통 LLM·키·에이전트·도구·스킬 설정은 유지한다. 저장 형식을 다시 변경하거나 기존 v3 프로젝트를 초기화하는 릴리스가 아니다. [이전 기능 변경 내역](release-preview7.md)을 참고한다.

ZIP 전체를 압축 해제하고 `ARTEX-Windows-x64/ARTEX.exe`를 실행한다. [다운로드·업데이트 안내](download-and-run.md)와 [그래픽 호환성 안내](windows-graphics-compatibility.md)를 참고한다. 실행 중인 앱은 저장·종료한 뒤 교체하고, 프로젝트 전체와 공통 설정을 백업한다.

배포 범위는 Windows x64다. Windows GPU·OS WARP CPU의 격리 실행 검증을 사용자 VM 자체 또는 macOS·Arch Linux 실기기 검증으로 확대하지 않는다. 실제 외부 계정/키 저장소·전체 다중 에이전트 fan-out·장시간/부하/전원 장애 검증은 별도 범위다. 코드 서명·설치 프로그램·자동 업데이트·macOS/Linux 패키지는 제공하지 않는다. 버전 명칭 변경은 모든 환경의 안정성을 보증한다는 뜻이 아니다.

같은 릴리스의 `BUILD-INFO.json`과 `SHA256SUMS.txt`로 소스 commit·실행 파일·대응 소스 ZIP·고지를 확인한다. 사용자 자료·API 키·원시 감사 로그는 배포하지 않는다. 기존 preview 태그와 파일은 보존한다.

## English

This release fixes Windows startup failures with `egui_glow requires opengl 2.0+` in virtual machines and basic display-driver environments. Version names now omit the `preview` suffix as requested.

- Windows defaults to **DX12 GPU with the built-in WARP CPU fallback**. Failed device creation advances to the next adapter, including CPU rendering, before application services or projects are opened.
- `ARTEX.exe --renderer software` selects CPU rendering explicitly. `hardware` and the existing `opengl` diagnostic modes remain available; forced modes do not silently change adapter class.
- No additional Mesa or DXC DLL is included in the basic distribution. `graphics-status.json` in the app profile records actual eframe renderer/device identity and initialization attempts.
- Real GPU/DX12, WARP CPU and OpenGL home/project cases passed, including all 24 project screens, capture and orderly shutdown. A separate real GPU-device rejection test successfully created a WARP device. See the [component acceptance record](windows-graphics-acceptance-20261204.json). Packaging requires fresh auto/CPU home/project checks against the exact packaged executable.
- Existing v3 projects, analysis targets, findings, reports and shared LLM/key/agent/tool/Skill settings are preserved. This release does not reset v3 data or introduce another storage-format migration. See the [previous feature changes](release-preview7.md).

Extract the complete ZIP and run `ARTEX-Windows-x64/ARTEX.exe`. Save and close the app and back up full projects and shared settings before replacing it. See [download/upgrade guidance](download-and-run.md) and [graphics guidance](windows-graphics-compatibility.md), available in Korean.

Distribution is Windows x64 only. Isolated Windows GPU and OS WARP tests do not certify the user's particular VM or physical macOS/Arch Linux. Real external accounts/vaults, full default multi-agent fan-out, long-running/load/power-failure tests remain separate gates. Code signing, an installer, automatic updates and macOS/Linux packages are not provided. Removing the version suffix is not an all-environment stability guarantee.

The release's `BUILD-INFO.json` and `SHA256SUMS.txt` bind the source commit, executable, corresponding-source ZIP and notices. User data, API keys and raw audit logs are excluded. Earlier preview tags and assets remain unchanged.

## 简体中文

本版本修复了虚拟机和基础显示驱动环境中因 `egui_glow requires opengl 2.0+` 导致的 Windows 启动失败。按照用户要求，从此版本起去掉 `preview` 后缀，使用常规版本号。

- Windows 默认采用 **DX12 GPU → 系统内置 WARP CPU 回退**。设备创建失败后尝试下一个适配器和 CPU，在图形准备完成后才打开应用服务与项目。
- 可用 `ARTEX.exe --renderer software` 明确选择 CPU。保留 `hardware` 和原有 `opengl` 诊断模式，强制模式不会静默切换设备类别。
- 基本分发不额外包含 Mesa 或 DXC DLL。应用配置目录中的 `graphics-status.json` 记录实际 eframe 渲染器、设备和初始化尝试。
- 已通过真实 GPU/DX12、WARP CPU、OpenGL 的首页与项目运行检查，包括项目全部 24 个画面、截图和正常退出；另行验证真实 GPU 设备创建失败后成功创建 WARP 设备。参阅[组件验收记录](windows-graphics-acceptance-20261204.json)。打包时必须针对同一程序重新验证自动/CPU 模式的首页与项目。
- 保留现有 v3 项目、分析目标、发现项、报告以及共享 LLM/密钥/智能体/工具/技能设置。本版本不重置 v3 数据，也不再次改变存储格式。参阅[此前功能变更](release-preview7.md)。

完整解压 ZIP 后运行 `ARTEX-Windows-x64/ARTEX.exe`。替换前保存并关闭应用，备份完整项目和共享设置。参阅[下载与更新指南](download-and-run.md)及[图形兼容性说明](windows-graphics-compatibility.md)，目前以韩语提供。

本次仅分发 Windows x64。Windows GPU 和系统 WARP 的隔离测试，不代表已验证用户的具体虚拟机或 macOS/Arch Linux 实机。真实外部账户/系统密钥库、默认多代理完整执行、长时间/负载/电源故障仍需分别验证。不提供代码签名、安装程序、自动更新或 macOS/Linux 包。去掉版本后缀不代表保证所有环境均稳定。

同一发布版本的 `BUILD-INFO.json` 和 `SHA256SUMS.txt` 标识准确的 commit、程序、对应源码 ZIP 与声明。不包含用户资料、API 密钥或原始审计日志，保留此前 preview 标签和文件。
