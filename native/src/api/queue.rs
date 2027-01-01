//! Per-session remote admission. The backend remains authoritative and local
//! chat never waits on this lock. Dropping the HTTP future releases both permits.
use axum::http::HeaderMap;
use std::time::Duration;
use tokio::{
    sync::{Mutex, MutexGuard, Semaphore},
    time::{sleep, timeout},
};

const MAX_WAITERS: usize = 8;
const LOCAL_WINDOW: Duration = Duration::from_millis(30);

pub(super) fn budget(headers: &HeaderMap) -> Result<Option<Duration>, &'static str> {
    let mut values = headers.get_all("x-oin-queue-ms").iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() || !value.as_bytes().iter().all(u8::is_ascii_digit) {
        return Err("invalid_queue_ms");
    }
    value
        .to_str()
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|ms| (1..=30_000).contains(ms))
        .map(Duration::from_millis)
        .map(Some)
        .ok_or("invalid_queue_ms")
}

pub(super) struct Queue {
    head: Mutex<()>,
    waiting: Semaphore,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            head: Mutex::new(()),
            waiting: Semaphore::new(MAX_WAITERS),
        }
    }
}

impl Queue {
    // The guard serializes admission only. A slow reader cannot block the next
    // remote request after generation ends. Tokio mutex acquisition is FIFO.
    pub(super) async fn admit(
        &self,
        budget: Option<Duration>,
        busy: impl Fn() -> bool,
    ) -> Result<MutexGuard<'_, ()>, &'static str> {
        let Some(budget) = budget else {
            return self.head.try_lock().map_err(|_| "BUSY");
        };
        let _capacity = self.waiting.try_acquire().map_err(|_| "queue_full")?;
        timeout(budget, async {
            let head = self.head.lock().await;
            while busy() {
                sleep(LOCAL_WINDOW).await;
                if !busy() {
                    // Give pending local UI calls an opportunity to claim the
                    // idle engine before admitting the next remote request.
                    sleep(LOCAL_WINDOW).await;
                }
            }
            head
        })
        .await
        .map_err(|_| "queue_timeout")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    #[test]
    fn budgets_require_one_bounded_decimal() {
        let mut headers = HeaderMap::new();
        assert_eq!(budget(&headers), Ok(None));
        for invalid in ["0", "-1", "30001", "+1", "1,1", ""] {
            headers.insert("x-oin-queue-ms", invalid.parse().unwrap());
            assert!(budget(&headers).is_err());
        }
        headers.insert("x-oin-queue-ms", "30000".parse().unwrap());
        assert_eq!(budget(&headers), Ok(Some(Duration::from_secs(30))));
        headers.append("x-oin-queue-ms", "1".parse().unwrap());
        assert!(budget(&headers).is_err());
    }

    #[tokio::test]
    async fn admission_is_fifo_bounded_and_cancellable() {
        let q = Arc::new(Queue::default());
        let budget = Some(Duration::from_secs(2));
        let lock = q.head.lock().await;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut jobs = Vec::new();
        for i in 0..MAX_WAITERS {
            let (q, tx) = (q.clone(), tx.clone());
            jobs.push(tokio::spawn(async move {
                let _head = q.admit(budget, || false).await.unwrap();
                tx.send(i).unwrap();
            }));
            tokio::task::yield_now().await;
        }
        assert_eq!(q.admit(budget, || false).await.unwrap_err(), "queue_full");
        assert_eq!(q.admit(None, || false).await.unwrap_err(), "BUSY");
        jobs[1].abort();
        jobs[0].abort();
        drop(lock);
        for job in jobs.into_iter().skip(2) {
            job.await.unwrap();
        }
        drop(tx);
        for i in 2..MAX_WAITERS {
            assert_eq!(rx.recv().await, Some(i));
        }
        assert_eq!(q.waiting.available_permits(), MAX_WAITERS);
    }

    #[tokio::test]
    async fn active_local_work_has_priority_and_timeout_recovers() {
        let q = Queue::default();
        let local = AtomicBool::new(true);
        let busy = || local.load(Ordering::SeqCst);
        let short = Some(Duration::from_millis(2));
        assert_eq!(q.admit(short, busy).await.unwrap_err(), "queue_timeout");
        local.store(false, Ordering::SeqCst);
        assert!(q.admit(None, busy).await.is_ok());
        assert_eq!(q.waiting.available_permits(), MAX_WAITERS);
    }
}
