//! A one-value channel whose receiver is a [`Future`], so a dialog shown by a
//! callback (`UIKit`'s) can complete an `async` function without a runtime.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// What the two ends share.
#[derive(Debug)]
struct Shared<T> {
    value: Option<T>,
    closed: bool,
    waker: Option<Waker>,
}

fn lock<T>(shared: &Mutex<Shared<T>>) -> MutexGuard<'_, Shared<T>> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The sending end. Dropping it without sending ends the wait with `None`.
#[derive(Debug)]
pub(crate) struct Sender<T>(Arc<Mutex<Shared<T>>>);

/// The receiving end: a future of the sent value, or `None` when the sender was
/// dropped without sending.
#[derive(Debug)]
pub(crate) struct Receiver<T>(Arc<Mutex<Shared<T>>>);

/// A connected [`Sender`] and [`Receiver`].
pub(crate) fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let shared = Arc::new(Mutex::new(Shared {
        value: None,
        closed: false,
        waker: None,
    }));
    (Sender(Arc::clone(&shared)), Receiver(shared))
}

impl<T> Sender<T> {
    /// Hands `value` to the receiver.
    pub(crate) fn send(self, value: T) {
        lock(&self.0).value = Some(value);
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = {
            let mut shared = lock(&self.0);
            shared.closed = true;
            shared.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Future for Receiver<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut shared = lock(&self.0);
        match shared.value.take() {
            Some(value) => Poll::Ready(Some(value)),
            None if shared.closed => Poll::Ready(None),
            None => {
                shared.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;

    struct Counter(AtomicUsize);

    impl Wake for Counter {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn poll<T>(receiver: &mut Receiver<T>, counter: &Arc<Counter>) -> Poll<Option<T>> {
        let waker = Waker::from(Arc::clone(counter));
        Pin::new(receiver).poll(&mut Context::from_waker(&waker))
    }

    #[test]
    fn a_sent_value_is_received_and_the_receiver_is_woken() {
        let counter = Arc::new(Counter(AtomicUsize::new(0)));
        let (sender, mut receiver) = channel();
        assert_eq!(poll(&mut receiver, &counter), Poll::Pending);
        sender.send(7);
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(poll(&mut receiver, &counter), Poll::Ready(Some(7)));
    }

    #[test]
    fn a_dropped_sender_ends_the_wait_with_none() {
        let counter = Arc::new(Counter(AtomicUsize::new(0)));
        let (sender, mut receiver) = channel::<u8>();
        assert_eq!(poll(&mut receiver, &counter), Poll::Pending);
        drop(sender);
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(poll(&mut receiver, &counter), Poll::Ready(None));
    }
}
