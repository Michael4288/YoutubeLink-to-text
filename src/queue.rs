use crate::transcript::normalize_youtube_url;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueStatus {
    Pending,
    Running,
    Succeeded,
    Partial,
    Failed,
    Cancelled,
}

impl QueueStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pending => "Pendiente",
            Self::Running => "En curso",
            Self::Succeeded => "Exitoso",
            Self::Partial => "Parcial",
            Self::Failed => "Fallido",
            Self::Cancelled => "Cancelado",
        }
    }
}

#[derive(Clone, Debug)]
pub struct QueueItem {
    pub line: usize,
    pub input: String,
    pub url: Option<String>,
    pub status: QueueStatus,
    pub result: Option<String>,
    pub detail: Option<String>,
}

pub fn prepare(input: &str) -> Vec<QueueItem> {
    input
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let input = line.trim();
            if input.is_empty() {
                return None;
            }
            match normalize_youtube_url(input) {
                Ok(url) => Some(QueueItem {
                    line: index + 1,
                    input: input.to_owned(),
                    url: Some(url),
                    status: QueueStatus::Pending,
                    result: None,
                    detail: None,
                }),
                Err(error) => Some(QueueItem {
                    line: index + 1,
                    input: input.to_owned(),
                    url: None,
                    status: QueueStatus::Failed,
                    result: None,
                    detail: Some(format!("URL inválida: {error}")),
                }),
            }
        })
        .collect()
}

pub fn run<F, U>(
    items: &mut [QueueItem],
    cancellation: &AtomicBool,
    mut runner: F,
    mut update: U,
) where
    F: FnMut(&str, &AtomicBool) -> Result<String, String>,
    U: FnMut(&[QueueItem]),
{
    for index in 0..items.len() {
        if cancellation.load(Ordering::Acquire) {
            cancel_pending(items);
            update(items);
            break;
        }
        if items[index].status != QueueStatus::Pending {
            continue;
        }
        items[index].status = QueueStatus::Running;
        update(items);
        let url = items[index].url.as_deref().expect("pending items have a validated URL");
        match runner(url, cancellation) {
            Ok(_) if cancellation.load(Ordering::Acquire) => {
                items[index].status = QueueStatus::Cancelled;
                items[index].detail = Some("La solicitud se canceló.".into());
            }
            Ok(result) => {
                items[index].status = if result.contains("Algunas pistas no se pudieron obtener") {
                    QueueStatus::Partial
                } else {
                    QueueStatus::Succeeded
                };
                items[index].result = Some(result);
            }
            Err(_) if cancellation.load(Ordering::Acquire) => {
                items[index].status = QueueStatus::Cancelled;
                items[index].detail = Some("La solicitud se canceló.".into());
            }
            Err(error) => {
                items[index].status = QueueStatus::Failed;
                items[index].detail = Some(error);
            }
        }
        update(items);
    }
    if cancellation.load(Ordering::Acquire) {
        cancel_pending(items);
        update(items);
    }
}

fn cancel_pending(items: &mut [QueueItem]) {
    for item in items {
        if item.status == QueueStatus::Pending {
            item.status = QueueStatus::Cancelled;
            item.detail = Some("Cancelado antes de iniciar.".into());
        }
    }
}

pub fn render(items: &[QueueItem]) -> String {
    items
        .iter()
        .map(|item| {
            let mut text = format!("Línea {} — {} — {}", item.line, item.input, item.status.label());
            if let Some(detail) = &item.detail {
                text.push_str("\r\n");
                text.push_str(detail);
            }
            if let Some(result) = &item.result {
                let video = item.url.as_deref().and_then(crate::transcript::video_id_from_url).unwrap_or_else(|| item.input.clone());
                text.push_str(&format!("\r\n\r\n===== Video {video} =====\r\n{result}"));
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\r\n\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn prepares_valid_invalid_and_repeated_lines_in_order() {
        let items = prepare("https://youtu.be/one\n\nnot a url\nhttps://youtu.be/one\n");
        assert_eq!(items.len(), 3);
        assert_eq!([items[0].line, items[1].line, items[2].line], [1, 3, 4]);
        assert_eq!(items[0].status, QueueStatus::Pending);
        assert_eq!(items[1].status, QueueStatus::Failed);
        assert!(render(&items).contains("Línea 3 — not a url — Fallido"));
        assert_eq!(items[2].url, items[0].url);
    }

    #[test]
    fn runs_sequentially_continues_after_failure_and_keeps_result_association() {
        let mut items = prepare("https://youtu.be/one\nhttps://youtu.be/two\nhttps://youtu.be/three");
        let mut order = Vec::new();
        run(&mut items, &AtomicBool::new(false), |url, _| {
            order.push(url.to_owned());
            if url.ends_with("two") { Err("mock failure".into()) } else { Ok(format!("text for {url}")) }
        }, |_| {});
        assert!(order[0].ends_with("one"));
        assert!(order[1].ends_with("two"));
        assert!(order[2].ends_with("three"));
        assert_eq!(items[0].status, QueueStatus::Succeeded);
        assert_eq!(items[1].status, QueueStatus::Failed);
        assert!(items[1].detail.as_deref().unwrap().contains("mock failure"));
        assert!(items[2].result.as_deref().unwrap().contains("three"));
    }

    #[test]
    fn cancellation_marks_current_and_pending_items_and_keeps_completed_results() {
        let mut items = prepare("https://youtu.be/one\nhttps://youtu.be/two\nhttps://youtu.be/three");
        let cancellation = AtomicBool::new(false);
        run(&mut items, &cancellation, |url, cancel| {
            if url.ends_with("one") {
                Ok("completed result".into())
            } else {
                cancel.store(true, Ordering::Release);
                Err("child cancelled".into())
            }
        }, |_| {});
        assert_eq!(items[0].status, QueueStatus::Succeeded);
        assert_eq!(items[0].result.as_deref(), Some("completed result"));
        assert_eq!(items[1].status, QueueStatus::Cancelled);
        assert_eq!(items[2].status, QueueStatus::Cancelled);
    }

    #[test]
    fn marks_partial_results_separately() {
        let mut items = prepare("https://youtu.be/one");
        run(&mut items, &AtomicBool::new(false), |_, _| {
            Ok("Algunas pistas no se pudieron obtener.\r\ntexto".into())
        }, |_| {});
        assert_eq!(items[0].status, QueueStatus::Partial);
    }
}
