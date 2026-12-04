# Windows 그래픽 호환성

2026-12-04 · 앱 0.2.0부터 적용한다. 기존에 공개한 preview.7 ZIP은 변경하지 않는다.

## 동작과 사용법

Windows의 기본 `auto` 모드는 OpenGL을 사용하지 않는다. DX12 GPU 장치를 먼저 초기화하고, GPU 장치를 사용할 수 없거나 장치 생성에 실패하면 Windows 내장 WARP CPU 장치를 시도한다. 그래픽 장치 초기화가 완료된 뒤 앱 서비스와 프로젝트를 연다. 별도 Mesa DLL이나 그래픽 드라이버 설치를 기본 실행 조건으로 추가하지 않는다.

Windows 10/11의 시스템 DX12/WARP를 사용한다. 시스템 그래픽 구성요소 자체가 제거되거나 손상된 OS까지 보장하지 않으며, 장치 생성 이후의 드라이버 충돌을 실행 중 무조건 복구하는 기능은 아니다. macOS·Linux의 기본 OpenGL 경로는 유지한다.

일반 사용자는 `ARTEX.exe`를 실행하면 된다. 그래픽 문제 진단이나 GPU 사용 제외가 필요하면 앱을 종료하고 다음처럼 실행한다.

```powershell
.\ARTEX.exe --renderer software
```

| 옵션 | Windows 동작 |
| --- | --- |
| `--renderer auto` | GPU 우선, 장치 생성 실패 시 다른 GPU 및 WARP CPU 시도. 기본값 |
| `--renderer software` | CPU 장치만 사용. GPU로 조용히 전환하지 않음 |
| `--renderer hardware` | GPU 장치만 사용. CPU로 조용히 전환하지 않음 |
| `--renderer opengl` | 기존 OpenGL 경로. OpenGL 2.0 이상이 제공되어야 함 |

현재 프로필에서 이미 실행 중인 앱은 기존 단일 인스턴스 전달 절차를 사용하므로, 렌더러를 바꾸려면 먼저 기존 앱을 종료한다. 공통 LLM·키·도구 설정이나 프로젝트 저장 형식을 바꾸지 않는다. OS 앱 프로필의 `graphics-status.json`에는 요청 모드, 장치 초기화 시도와 실제 eframe 생성 컨텍스트의 렌더러·장치 종류가 기록된다. 설정·API 키·대화 내용은 이 진단 항목에 넣지 않는다.

## 검증과 배포 기준

- `graphics.rs::initialize`에서 실제 장치 생성이 실패해야 다음 후보로 진행한다. 어댑터를 열거했다는 이유만으로 실행 성공으로 표시하지 않는다.
- `verify-graphics.ps1`은 새 격리 프로필에서 시작 화면과 새 v3 프로젝트를 실제 실행한다. 각 모드의 종료 코드 0·화면 캡처·프로젝트 24개 화면의 소스 목록 일치·정상 종료·실제 eframe 장치와 로드된 OS 라이브러리를 확인한다.
- 필수 배포 행렬은 `auto`와 `software` 각각의 시작 화면/프로젝트 4건이다. `software`는 실제 `Cpu`/`Dx12` 어댑터와 시스템 WARP 라이브러리 로드를 요구한다. GPU 또는 OpenGL로 대체된 결과는 통과시키지 않는다.
- 렌더링 시 실제 프로젝트 scope를 기록해 정상 종료 후 서비스의 현재 scope가 해제되는 동작과 구분한다. 시작 화면은 프로젝트를 활성화하지 않아야 한다.
- Windows CI의 기본 검증은 Mesa 설치 대신 제품의 DX12/WARP 경로와 이 행렬을 사용한다. 기존 Mesa fixture는 `verify.ps1 -SoftwareOpenGlDirectory ...`로 명시적으로 OpenGL을 시험할 때만 사용한다.
- `package.ps1`은 패키지 실행 파일의 동일 행렬을 다시 실행하고, `create-release.py`는 실행 파일 해시와 필수 행렬의 일치를 요구한다. 원시 프로필·로그·캡처는 공개 ZIP에 추가하지 않는다.

실제 결과와 제한은 [호환 수락 기록](windows-graphics-acceptance-20261204.json)을 따른다. 개발 PC에서의 CPU 렌더링과 특정 사용자 VM 실기기 검증은 구분한다.

## 근거

- [Microsoft WARP 안내](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp): GPU·드라이버가 없는 환경에서의 소프트웨어 렌더링과 Windows DX12 지원.
- 고정 `eframe 0.33.3` / `egui-wgpu 0.33.3` / `wgpu 27.0.1`의 `WgpuSetup::Existing`, 장치 생성 및 기본 FXC 컴파일러 구현을 확인했다. FXC는 별도 app-local DXC DLL을 요구하지 않는다.
- 과거 OpenGL 실패·Mesa CI fixture의 기록은 [기존 CI 그래픽 검증 기록](windows-ci-graphics.md)에 그대로 보존한다.
