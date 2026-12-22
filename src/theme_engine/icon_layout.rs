use super::{icon_rows::GROUPS, DataContext, ProviderId, ThemeRuntime};

impl DataContext {
    pub(super) fn insert_icon_layout(&mut self, runtime: ThemeRuntime) {
        let mut columns: Vec<Vec<String>> = Vec::new();
        for &(service, windows) in GROUPS {
            let enabled = match service {
                "claude" => runtime.provider_enabled(ProviderId::Claude),
                "codex" => runtime.provider_enabled(ProviderId::Codex),
                "antigravity.gemini" => {
                    runtime.provider_enabled(ProviderId::Antigravity)
                        && runtime.antigravity_gemini_enabled
                }
                "antigravity.external" => {
                    runtime.provider_enabled(ProviderId::Antigravity)
                        && runtime.antigravity_external_enabled
                }
                _ => unreachable!(),
            };
            let mut rows = Vec::new();
            for window in windows {
                let key = format!("{service}.{window}");
                let visible = enabled && self.get(&format!("{key}.available")) == Some(1.0);
                self.insert(&format!("grid.{key}.visible"), visible as u8 as f64);
                if visible {
                    rows.push(key);
                } else {
                    // Hidden layers must still validate in Studio.
                    self.insert(&format!("grid.{key}.x"), 0.0);
                    self.insert(&format!("grid.{key}.y"), 0.0);
                }
            }
            if rows.is_empty() {
                continue;
            }
            // Keep a service together if it fits. Only an oversized group splits.
            if columns.last().is_none_or(|col| col.len() + rows.len() > 3) {
                columns.push(Vec::new());
            }
            for row in rows {
                if columns.last().unwrap().len() == 3 {
                    columns.push(Vec::new());
                }
                columns.last_mut().unwrap().push(row);
            }
        }
        self.insert("grid.columns", columns.len() as f64);
        let tight = columns.iter().any(|col| col.len() == 3);
        for (x, col) in columns.iter().enumerate() {
            let ys = match col.len() {
                1 => &[16.0][..],
                2 if !tight => &[5.0, 28.0],
                _ => &[1.0, 16.0, 31.0],
            };
            for (key, y) in col.iter().zip(ys) {
                self.insert(&format!("grid.{key}.x"), (150 * x) as f64);
                self.insert(&format!("grid.{key}.y"), *y);
            }
        }
    }
}
