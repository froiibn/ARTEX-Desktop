//! Choose a renderer before creating application services or opening a project.
//! Windows uses DX12 with WARP fallback, independently of guest OpenGL drivers.
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Auto,
    Hardware,
    Software,
    OpenGl,
}
impl Mode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "hardware" => Ok(Self::Hardware),
            "software" => Ok(Self::Software),
            "opengl" => Ok(Self::OpenGl),
            _ => Err("--renderer requires auto, hardware, software or opengl".into()),
        }
    }
}

#[cfg(any(windows, test))]
struct Candidate<T> {
    software: bool,
    adapter: T,
}

/// Try complete device initialization, not just adapter discovery. A listed GPU
/// can still fail in a VM; never start the app until a working device exists.
#[cfg(any(windows, test))]
fn initialize<T, R>(
    mut candidates: Vec<Candidate<T>>,
    mode: Mode,
    mut create: impl FnMut(T) -> Result<R, String>,
) -> Result<R, String> {
    candidates.retain(|c| match mode {
        Mode::Software => c.software,
        Mode::Hardware => !c.software,
        Mode::Auto => true,
        Mode::OpenGl => false,
    });
    // Preserve OS enumeration within each class, with CPU after all GPUs.
    candidates.sort_by_key(|c| c.software);
    let mut errors = Vec::new();
    for candidate in candidates {
        match create(candidate.adapter) {
            Ok(ready) => return Ok(ready),
            Err(error) => errors.push(error),
        }
    }
    Err(if errors.is_empty() {
        "요청한 방식으로 사용할 수 있는 DX12 그래픽 장치가 없습니다.".into()
    } else {
        errors.join("\n")
    })
}

fn publish(profile: &Path, report: &Value) {
    // Primary profile ownership already excludes a concurrent app writer.
    // Diagnostics must not prevent an otherwise usable renderer from starting.
    let temporary = profile.join("graphics-status.tmp");
    let result = serde_json::to_vec_pretty(report)
        .map_err(std::io::Error::other)
        .and_then(|bytes| std::fs::write(&temporary, bytes))
        .and_then(|()| std::fs::rename(&temporary, profile.join("graphics-status.json")));
    if let Err(error) = result {
        eprintln!("ARTEX graphics diagnostic: {error}");
    }
}

pub(crate) fn configure(
    options: &mut eframe::NativeOptions,
    mode: Mode,
    profile: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut report = json!({"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION"),
        "requested":format!("{mode:?}"),"platform":std::env::consts::OS,"initialized":false,"attempts":[]});
    #[cfg(windows)]
    if mode != Mode::OpenGl {
        let result = dx12(options, mode, &mut report);
        if let Err(error) = &result {
            report["error"] = json!(error.to_string());
        }
        publish(profile, &report);
        return result;
    }
    #[cfg(not(windows))]
    if matches!(mode, Mode::Hardware | Mode::Software) {
        return Err(
            "hardware/software renderer selection is currently Windows-only; use auto or opengl"
                .into(),
        );
    }
    options.renderer = eframe::Renderer::Glow;
    report["renderer"] = json!("OpenGL");
    publish(profile, &report);
    Ok(())
}

#[cfg(windows)]
fn dx12(
    options: &mut eframe::NativeOptions,
    mode: Mode,
    report: &mut Value,
) -> Result<(), Box<dyn std::error::Error>> {
    use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew, WgpuSetupExisting};
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        // The default FXC compiler uses Windows components, not app-local DXC.
        ..Default::default()
    });
    let candidates = instance
        .enumerate_adapters(wgpu::Backends::DX12)
        .into_iter()
        .map(|adapter| Candidate {
            software: adapter.get_info().device_type == wgpu::DeviceType::Cpu,
            adapter,
        })
        .collect();
    let descriptor = WgpuSetupCreateNew::default().device_descriptor;
    let (adapter, device, queue) = initialize(candidates, mode, |adapter: wgpu::Adapter| {
        let info = adapter.get_info();
        let mut attempt = adapter_info(&info);
        // Keep eframe's device requirements. Failed device creation is a real
        // failure and advances to the next adapter, including WARP in auto mode.
        match pollster::block_on(adapter.request_device(&descriptor(&adapter))) {
            Ok((device, queue)) => {
                attempt["device_created"] = json!(true);
                report["attempts"].as_array_mut().unwrap().push(attempt);
                Ok((adapter, device, queue))
            }
            Err(error) => {
                let error = format!("{}: {error}", info.name);
                attempt["device_created"] = json!(false);
                attempt["error"] = json!(error);
                report["attempts"].as_array_mut().unwrap().push(attempt);
                Err(error)
            }
        }
    }).map_err(|error| format!("그래픽 초기화 실패\n{error}\n\nARTEX.exe --renderer software 로 CPU 렌더링을 시도할 수 있습니다."))?;
    report["renderer"] = json!("Wgpu");
    report["selected"] = adapter_info(&adapter.get_info());
    options.renderer = eframe::Renderer::Wgpu;
    options.wgpu_options.wgpu_setup = WgpuSetup::Existing(WgpuSetupExisting {
        instance,
        adapter,
        device,
        queue,
    });
    Ok(())
}

#[cfg(windows)]
fn adapter_info(info: &wgpu::AdapterInfo) -> Value {
    json!({"name":info.name,"backend":format!("{:?}",info.backend),
        "device_type":format!("{:?}",info.device_type),"driver":info.driver,
        "driver_info":info.driver_info,"software":info.device_type==wgpu::DeviceType::Cpu})
}

/// Record the actual eframe creation context, rather than declaring success
/// merely because an adapter was enumerated or a mode was requested.
pub(crate) fn started(cc: &eframe::CreationContext<'_>, profile: &Path) {
    let mut report = current(profile).unwrap_or_else(|| json!({"pid":std::process::id()}));
    report["initialized"] = json!(cc.gl.is_some());
    #[cfg(windows)]
    if let Some(state) = &cc.wgpu_render_state {
        report["initialized"] = json!(true);
        report["renderer"] = json!("Wgpu");
        report["selected"] = adapter_info(&state.adapter.get_info());
    }
    if cc.gl.is_some() {
        report["renderer"] = json!("OpenGL");
    }
    publish(profile, &report);
}

pub(crate) fn current(profile: &Path) -> Option<Value> {
    let report: Value =
        serde_json::from_slice(&std::fs::read(profile.join("graphics-status.json")).ok()?).ok()?;
    (report["pid"] == std::process::id()).then_some(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Explicit real-driver fixture: reject GPU devices with an unsupported
    /// limit, then require creation of an actual OS CPU device. No product
    /// descriptor/driver/global setting is changed to manufacture this failure.
    #[cfg(windows)]
    #[test]
    #[ignore = "Requires explicit Windows GPU plus OS WARP compatibility fixture"]
    fn real_dx12_device_failure_falls_back_to_warp() {
        use eframe::egui_wgpu::WgpuSetupCreateNew;
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });
        let adapters = instance.enumerate_adapters(wgpu::Backends::DX12);
        assert!(
            adapters
                .iter()
                .any(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
        );
        let candidates = adapters
            .into_iter()
            .map(|adapter| Candidate {
                software: adapter.get_info().device_type == wgpu::DeviceType::Cpu,
                adapter,
            })
            .collect();
        let descriptor = WgpuSetupCreateNew::default().device_descriptor;
        let mut rejected = 0;
        let (info, _device, _queue) =
            initialize(candidates, Mode::Auto, |adapter: wgpu::Adapter| {
                let info = adapter.get_info();
                let mut request = descriptor(&adapter);
                if info.device_type != wgpu::DeviceType::Cpu {
                    request.required_limits.max_texture_dimension_2d = adapter
                        .limits()
                        .max_texture_dimension_2d
                        .checked_add(1)
                        .unwrap();
                }
                match pollster::block_on(adapter.request_device(&request)) {
                    Ok((device, queue)) => {
                        assert_eq!(info.device_type, wgpu::DeviceType::Cpu);
                        Ok((info, device, queue))
                    }
                    Err(error) => {
                        assert_ne!(info.device_type, wgpu::DeviceType::Cpu);
                        rejected += 1;
                        Err(error.to_string())
                    }
                }
            })
            .unwrap();
        assert!(rejected > 0);
        assert_eq!(info.backend, wgpu::Backend::Dx12);
        println!(
            "REAL_GRAPHICS_FALLBACK {}",
            json!({"failed_gpu_devices":rejected,"selected":adapter_info(&info)})
        );
    }
    fn candidates() -> Vec<Candidate<&'static str>> {
        vec![
            Candidate {
                software: true,
                adapter: "cpu",
            },
            Candidate {
                software: false,
                adapter: "gpu",
            },
        ]
    }
    #[test]
    fn failed_gpu_device_automatically_uses_cpu_and_preserves_errors() {
        let mut calls = Vec::new();
        let result = initialize(candidates(), Mode::Auto, |name| {
            calls.push(name);
            if name == "gpu" {
                Err("unusable VM driver".into())
            } else {
                Ok(name)
            }
        });
        assert_eq!(result.unwrap(), "cpu");
        assert_eq!(calls, ["gpu", "cpu"]);
        assert!(
            initialize(candidates(), Mode::Auto, |name| Err::<(), _>(name.into()))
                .unwrap_err()
                .contains("gpu\ncpu")
        );
    }
    #[test]
    fn working_gpu_does_not_initialize_cpu() {
        let mut calls = Vec::new();
        assert_eq!(
            initialize(candidates(), Mode::Auto, |name| {
                calls.push(name);
                Ok(name)
            })
            .unwrap(),
            "gpu"
        );
        assert_eq!(calls, ["gpu"]);
    }
    #[test]
    fn forced_modes_never_silently_change_adapter_class() {
        assert_eq!(initialize(candidates(), Mode::Software, Ok).unwrap(), "cpu");
        let mut calls = Vec::new();
        assert!(
            initialize(candidates(), Mode::Hardware, |name| {
                calls.push(name);
                Err::<(), _>("failed".into())
            })
            .is_err()
        );
        assert_eq!(calls, ["gpu"]);
        assert!(
            initialize(
                vec![Candidate {
                    software: false,
                    adapter: "gpu"
                }],
                Mode::Software,
                Ok
            )
            .is_err()
        );
    }
    #[test]
    fn modes_are_explicit_and_unknown_values_are_errors() {
        assert_eq!(Mode::default(), Mode::Auto);
        for name in ["auto", "hardware", "software", "opengl"] {
            assert!(Mode::parse(name).is_ok());
        }
        assert!(Mode::parse("sw").is_err());
    }
    #[test]
    fn diagnostics_from_another_process_are_not_current_proof() {
        let dir = tempfile::tempdir().unwrap();
        assert!(current(dir.path()).is_none());
        publish(
            dir.path(),
            &json!({"pid":std::process::id(),"initialized":false}),
        );
        assert_eq!(current(dir.path()).unwrap()["initialized"], false);
        publish(dir.path(), &json!({"pid":u64::MAX,"initialized":true}));
        assert!(current(dir.path()).is_none());
    }
}
