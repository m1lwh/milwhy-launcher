use std::sync::{mpsc, Arc, Mutex};

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ShowWindow,
    QuickLaunch,
    ToggleNotifications,
    Quit,
}

#[derive(Debug, Clone, Default)]
pub struct TrayState {
    pub quick_launch_label: String,
    pub download_status: String,
    pub notifications_enabled: bool,
    pub unread_dm_count: usize,
    pub can_launch: bool,
}

pub struct TrayHandle {
    pub rx: mpsc::Receiver<TrayCommand>,
    state: Arc<Mutex<TrayState>>,
    #[cfg(target_os = "linux")]
    inner: Option<ksni::Handle<MilwhyTray>>,
}

impl TrayHandle {
    pub fn spawn(initial: TrayState) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(initial));
        #[cfg(target_os = "linux")]
        let inner = {
            let service = ksni::TrayService::new(MilwhyTray {
                tx,
                state: Arc::clone(&state),
            });
            let handle = service.handle();
            service.spawn();
            Some(handle)
        };
        #[cfg(not(target_os = "linux"))]
        let _ = tx;
        Self {
            rx,
            state,
            #[cfg(target_os = "linux")]
            inner,
        }
    }

    pub fn update(&self, next: TrayState) {
        if let Ok(mut guard) = self.state.lock() {
            if guard.quick_launch_label == next.quick_launch_label
                && guard.download_status == next.download_status
                && guard.notifications_enabled == next.notifications_enabled
                && guard.unread_dm_count == next.unread_dm_count
                && guard.can_launch == next.can_launch
            {
                return;
            }
            *guard = next;
        }
        #[cfg(target_os = "linux")]
        if let Some(ref handle) = self.inner {
            handle.update(|_| {});
        }
    }
}

#[cfg(target_os = "linux")]
struct MilwhyTray {
    tx: mpsc::Sender<TrayCommand>,
    state: Arc<Mutex<TrayState>>,
}

#[cfg(target_os = "linux")]
fn build_tray_icon() -> Vec<ksni::Icon> {
    let size = 32usize;
    let mut data = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = (y * size + x) * 4;
            if dist <= 14.5 {
                let is_m = (x >= 7 && x <= 10 && y >= 8 && y <= 23)
                    || (x >= 21 && x <= 24 && y >= 8 && y <= 23)
                    || ((y as i32 - 8) >= 0
                        && (y <= 18)
                        && ((x as i32 - (8 + (y as i32 - 8) / 2)).abs() <= 1
                            || (x as i32 - (23 - (y as i32 - 8) / 2)).abs() <= 1));
                if is_m {
                    // ARGB32 emerald accent
                    data[idx] = 255;
                    data[idx + 1] = 18;
                    data[idx + 2] = 236;
                    data[idx + 3] = 132;
                } else {
                    // Dark slate rounded badge
                    data[idx] = 255;
                    data[idx + 1] = 12;
                    data[idx + 2] = 18;
                    data[idx + 3] = 24;
                }
            }
        }
    }
    vec![ksni::Icon {
        width: size as i32,
        height: size as i32,
        data,
    }]
}

#[cfg(target_os = "linux")]
impl ksni::Tray for MilwhyTray {
    fn id(&self) -> String {
        "milwhy-launcher".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        build_tray_icon()
    }

    fn title(&self) -> String {
        "Milwhy Launcher".to_string()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let st = self.state.lock().map(|g| g.clone()).unwrap_or_default();
        let desc = if st.unread_dm_count > 0 {
            format!("{} | Новых ЛС: {}", st.download_status, st.unread_dm_count)
        } else {
            st.download_status
        };
        ksni::ToolTip {
            title: "Milwhy Launcher".to_string(),
            description: desc,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let st = self.state.lock().map(|g| g.clone()).unwrap_or_default();
        let launch_label = if st.quick_launch_label.is_empty() {
            "Быстрый запуск".to_string()
        } else {
            format!("Запустить: {}", st.quick_launch_label)
        };
        let dl_label = if st.download_status.is_empty() {
            "Загрузки: нет".to_string()
        } else {
            format!("Загрузки: {}", st.download_status)
        };
        let notif_label = if st.unread_dm_count > 0 {
            format!("Уведомления (ЛС: {})", st.unread_dm_count)
        } else {
            "Уведомления".to_string()
        };
        vec![
            StandardItem {
                label: launch_label,
                enabled: st.can_launch,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::QuickLaunch);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: dl_label,
                enabled: false,
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: notif_label,
                checked: st.notifications_enabled,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::ToggleNotifications);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Открыть Milwhy".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::ShowWindow);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Выход".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}
