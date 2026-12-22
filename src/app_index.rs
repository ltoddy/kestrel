use std::rc::Rc;

use gpui_kit::Task;
use gpui_kit::prelude::*;

use crate::catalog::{AppCatalog, InstalledApp};

#[derive(Debug, PartialEq, Eq)]
pub enum IndexState {
    Loading,
    Ready(Rc<[InstalledApp]>),
    Failed,
}

impl IndexState {
    fn loading() -> Self {
        Self::Loading
    }

    fn ready(apps: Vec<InstalledApp>) -> Self {
        Self::Ready(apps.into())
    }

    fn failed() -> Self {
        Self::Failed
    }
}

#[derive(Debug)]
pub struct AppIndex {
    state: IndexState,
    _refresh: Option<Task<()>>,
}

impl AppIndex {
    pub fn new() -> Self {
        Self { state: IndexState::loading(), _refresh: None }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, IndexState::Failed) {
            self.state = IndexState::loading();
            cx.notify();
        }

        self._refresh = Some(cx.spawn(async move |index, cx| {
            let result = cx.background_spawn(async { AppCatalog::system().scan() }).await;
            let _ = index.update(cx, |index, cx| match result {
                Ok(apps) => {
                    let state = IndexState::ready(apps);
                    if index.state != state {
                        index.state = state;
                        cx.notify();
                    }
                },
                Err(error) => {
                    eprintln!("无法读取应用目录：{error}");
                    if !matches!(index.state, IndexState::Ready(_)) {
                        index.state = IndexState::failed();
                        cx.notify();
                    }
                },
            });
        }));
    }

    pub fn state(&self) -> &IndexState {
        &self.state
    }
}
