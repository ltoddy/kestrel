use objc2::available;
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{NSBundle, ns_string};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LoginStatus {
    Enabled,
    Disabled,
    RequiresApproval,
    #[default]
    Unavailable,
}

impl LoginStatus {
    fn from_service(service: &SMAppService) -> Self {
        match unsafe { service.status() } {
            SMAppServiceStatus::Enabled => Self::Enabled,
            SMAppServiceStatus::NotRegistered => Self::Disabled,
            SMAppServiceStatus::RequiresApproval => Self::RequiresApproval,
            _ => Self::Unavailable,
        }
    }

    fn matches_request(self, enabled: bool) -> bool {
        matches!(
            (self, enabled),
            (Self::Enabled | Self::RequiresApproval, true) | (Self::Disabled, false)
        )
    }
}

#[derive(Debug)]
pub struct LoginItem;

impl LoginItem {
    pub fn status() -> LoginStatus {
        autoreleasepool(|_| {
            main_app_service()
                .map(|service| LoginStatus::from_service(&service))
                .unwrap_or_default()
        })
    }

    pub fn set_enabled(enabled: bool) -> Result<LoginStatus, String> {
        autoreleasepool(|_| {
            let service = main_app_service()?;
            let before = LoginStatus::from_service(&service);
            if matches!(before, LoginStatus::Unavailable) {
                return Err("找不到 Kestrel 登录项。请重新安装已签名的 Kestrel.app，打开后重试。"
                    .to_owned());
            }
            if before.matches_request(enabled) {
                return Ok(before);
            }

            let result = if enabled {
                unsafe { service.registerAndReturnError() }
            } else {
                unsafe { service.unregisterAndReturnError() }
            };
            let after = LoginStatus::from_service(&service);
            if !after.matches_request(enabled) {
                result.map_err(|error| {
                    let action = if enabled { "开启" } else { "关闭" };
                    let reason = error.localizedDescription();
                    format!("无法{action}登录时启动。请在“系统设置 → 通用 → 登录项”中检查 Kestrel 后重试。系统提示：{reason}")
                })?;
            }
            Ok(after)
        })
    }
}

fn main_app_service() -> Result<Retained<SMAppService>, String> {
    if !available!(macos = 13.0) {
        return Err("登录时启动需要 macOS 13 或更高版本。请升级系统后重试。".to_owned());
    }
    let bundle = NSBundle::mainBundle();
    if bundle.bundleIdentifier().as_deref() != Some(ns_string!("com.github.ltoddy.kestrel"))
        || !bundle.bundlePath().hasSuffix(ns_string!(".app"))
    {
        return Err(
            "请从已安装的 Kestrel.app 中更改登录项；直接运行开发版可执行文件不支持此操作。"
                .to_owned(),
        );
    }
    Ok(unsafe { SMAppService::mainAppService() })
}
