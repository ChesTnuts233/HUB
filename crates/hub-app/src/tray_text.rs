//! 托盘资源文本；语言改变只重新渲染既有状态，不触发查询/启动/退出。
use crate::desktop_language::Language;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum Connection {
    #[default]
    Starting,
    Connected,
    Offline,
}
#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum Updates {
    #[default]
    NotChecked,
    Counts {
        available: usize,
        unknown: usize,
    },
    Available(u64),
    Current,
    Failed,
    Unknown,
    Invalidated,
}
#[derive(Default)]
pub(crate) struct TrayText {
    pub(crate) language: Language,
    pub(crate) connection: Connection,
    pub(crate) updates: Updates,
}
impl TrayText {
    pub(crate) fn open(&self) -> &'static str {
        match self.language {
            Language::Zh => "打开 HUB",
            Language::En => "Open HUB",
        }
    }
    pub(crate) fn quit(&self) -> &'static str {
        match self.language {
            Language::Zh => "退出",
            Language::En => "Quit",
        }
    }
    pub(crate) fn status(&self) -> &'static str {
        match (self.language, self.connection) {
            (Language::Zh, Connection::Starting) => "HUB：启动中",
            (Language::Zh, Connection::Connected) => "HUB：已连接",
            (Language::Zh, Connection::Offline) => "HUB：离线",
            (Language::En, Connection::Starting) => "HUB: starting",
            (Language::En, Connection::Connected) => "HUB: connected",
            (Language::En, Connection::Offline) => "HUB: offline",
        }
    }
    pub(crate) fn update(&self) -> String {
        match (self.language, self.updates) {
            (Language::Zh, Updates::NotChecked) => "更新尚未检查".into(),
            (Language::En, Updates::NotChecked) => "Updates not checked".into(),
            (Language::Zh, Updates::Counts { available, unknown }) => {
                format!("更新：{available} 项可用；{unknown} 项未确认（打开 HUB 查看）")
            }
            (Language::En, Updates::Counts { available, unknown }) => {
                format!("Updates: {available} available; {unknown} unconfirmed (open HUB)")
            }
            (Language::Zh, Updates::Available(count)) => {
                format!("最近检查发现 {count} 项可用更新（打开 HUB 查看）")
            }
            (Language::En, Updates::Available(count)) => {
                format!("Recent checks: {count} updates available (open HUB)")
            }
            (Language::Zh, Updates::Current) => "最近一项检查：选定来源无更高版本".into(),
            (Language::En, Updates::Current) => {
                "Last check: no newer version in selected source".into()
            }
            (Language::Zh, Updates::Failed) => "最近一项更新检查失败（打开 HUB 查看）".into(),
            (Language::En, Updates::Failed) => "Last update check failed (open HUB)".into(),
            (Language::Zh, Updates::Unknown) => "最近一项检查：来源候选未知".into(),
            (Language::En, Updates::Unknown) => "Last check: source candidate unknown".into(),
            (Language::Zh, Updates::Invalidated) => "安装状态已改变，请重新检查更新".into(),
            (Language::En, Updates::Invalidated) => {
                "Installation changed; check updates again".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tray_state_has_both_languages_and_relocalizes_existing_observations() {
        let mut text = TrayText::default();
        for connection in [
            Connection::Starting,
            Connection::Connected,
            Connection::Offline,
        ] {
            text.connection = connection;
            for updates in [
                Updates::NotChecked,
                Updates::Counts {
                    available: 2,
                    unknown: 3,
                },
                Updates::Available(2),
                Updates::Current,
                Updates::Failed,
                Updates::Unknown,
                Updates::Invalidated,
            ] {
                text.updates = updates;
                text.language = Language::Zh;
                let chinese = (text.open(), text.quit(), text.status(), text.update());
                text.language = Language::En;
                let english = (text.open(), text.quit(), text.status(), text.update());
                assert_ne!(chinese, english);
                assert!(english.0.is_ascii() && english.2.is_ascii() && english.3.is_ascii());
                text.language = Language::Zh;
                assert_eq!(
                    (text.open(), text.quit(), text.status(), text.update()),
                    chinese
                );
            }
        }
        text.updates = Updates::Counts {
            available: 2,
            unknown: 3,
        };
        text.language = Language::En;
        assert!(text.update().contains("2 available; 3 unconfirmed"));
        text.updates = Updates::Failed;
        assert!(text.update().contains("failed"));
    }
}
