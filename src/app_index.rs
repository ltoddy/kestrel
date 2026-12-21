use gpui_kit::prelude::*;
use gpui_kit::{App, Entity};

use crate::catalog::{AppCatalog, InstalledApp};

pub enum AppIndex {
    Loading,
    Ready(Vec<InstalledApp>),
    Failed,
}

impl AppIndex {
    pub fn load(cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let scan = cx.background_spawn(async { Self::scan() });
            cx.spawn(async move |index, cx| {
                let result = scan.await;
                let _ = index.update(cx, |index, cx| {
                    *index = result;
                    cx.notify();
                });
            })
            .detach();
            Self::Loading
        })
    }

    fn scan() -> Self {
        match AppCatalog::system().scan() {
            Ok(apps) => Self::Ready(apps),
            Err(error) => {
                eprintln!("无法读取应用目录：{error}");
                Self::Failed
            },
        }
    }

    pub fn apps(&self) -> &[InstalledApp] {
        match self {
            Self::Ready(apps) => apps,
            Self::Loading | Self::Failed => &[],
        }
    }
}
