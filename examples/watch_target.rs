// 中文本地化：翻译日期 2026-12-16；基于原项目 ri-char/pwatch，GPL-3.0。
use nix::libc;
use std::sync::atomic::Ordering::SeqCst;
use std::{sync::atomic::AtomicU64, thread};

const COUNTER: AtomicU64 = AtomicU64::new(0);

fn main() {
    println!("进程号: {}", std::process::id());
    let builder = thread::Builder::new();
    builder
        .spawn(|| {
            let tid = unsafe { libc::gettid() };
            loop {
                COUNTER.store(COUNTER.load(SeqCst) + 1, SeqCst);
                println!(
                    "[{}] ptr: {:p} {}", // [待确认]
                    tid,
                    COUNTER.as_ptr(),
                    COUNTER.load(SeqCst)
                );
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        })
        .unwrap();
    let tid = unsafe { libc::gettid() };
    loop {
        COUNTER.store(COUNTER.load(SeqCst) + 1, SeqCst);
        println!(
            "[{}] ptr: {:p} {}", // [待确认]
            tid,
            COUNTER.as_ptr(),
            COUNTER.load(SeqCst)
        );
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
