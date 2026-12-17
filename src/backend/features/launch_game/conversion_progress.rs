use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionProgress {
    pub phase: &'static str,
    pub completed: usize,
    pub total: usize,
    pub items: Vec<ConversionItem>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionItem {
    pub id: String,
    pub operation: &'static str,
    pub path: Option<String>,
    pub status: ItemStatus,
    pub progress: Option<ItemProgress>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStatus {
    Pending,
    Running,
    Waiting,
    Completed,
}

#[derive(Clone, Copy, Serialize)]
pub struct ItemProgress {
    pub completed: u64,
    pub total: u64,
    pub unit: &'static str,
}

impl ConversionItem {
    pub(super) fn new(operation: &'static str, path: Option<String>) -> Self {
        let id = path.as_ref().map_or_else(
            || operation.to_owned(),
            |path| format!("{operation}:{path}"),
        );
        Self {
            id,
            operation,
            path,
            status: ItemStatus::Pending,
            progress: None,
        }
    }

    pub(super) fn state(&self, status: ItemStatus) -> Self {
        Self {
            status,
            ..self.clone()
        }
    }

    pub(super) fn measured(
        &self,
        status: ItemStatus,
        completed: u64,
        total: u64,
        unit: &'static str,
    ) -> Self {
        let progress = (total != 0).then_some(ItemProgress {
            completed,
            total,
            unit,
        });
        Self {
            progress,
            ..self.state(status)
        }
    }
}

pub(super) fn report(
    progress: &impl Fn(ConversionProgress),
    phase: &'static str,
    completed: usize,
    total: usize,
    items: Vec<ConversionItem>,
) {
    progress(ConversionProgress {
        phase,
        completed,
        total,
        items,
    });
}
