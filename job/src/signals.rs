//! Being told to stop: SIGTERM and SIGINT, or the console events of Windows.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static DONE: AtomicBool = AtomicBool::new(false);

pub struct Signals;

impl Signals {
    pub fn listen() {
        #[cfg(unix)]
        {
            extern "C" {
                fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
            }
            extern "C" fn stop(_: i32) {
                STOP.store(true, Ordering::SeqCst);
            }
            unsafe {
                signal(2, stop);
                signal(15, stop);
            }
        }
        #[cfg(windows)]
        {
            type Handler = unsafe extern "system" fn(u32) -> i32;
            #[link(name = "kernel32")]
            extern "system" {
                fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
            }
            unsafe extern "system" fn stop(event: u32) -> i32 {
                STOP.store(true, Ordering::SeqCst);
                // for close, logoff and shutdown Windows ends the program when this returns, so wait
                if event >= 2 {
                    for _ in 0..100 {
                        if DONE.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
                1
            }
            unsafe {
                SetConsoleCtrlHandler(Some(stop), 1);
            }
        }
    }

    pub fn stopped() -> bool {
        STOP.load(Ordering::SeqCst)
    }

    /// says that stopping is finished
    pub fn done() {
        #[cfg(windows)]
        DONE.store(true, Ordering::SeqCst);
    }
}
