// 中文本地化：翻译日期 2026-12-16；基于原项目 ri-char/pwatch，GPL-3.0。
use clap::Parser;
use colored::Colorize;
use log::error;
use perf::{PerfMap, SampleData};
use perf_event_open_sys as sys;
mod arch;
mod perf;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value = "0")]
    /// 缓冲区大小，以 2 的幂表示。例如，2 表示 2^2 页 = 4 * 4096 字节。
    buf_size: usize,
    #[arg(short)]
    /// 目标是线程还是进程。
    thread: bool,
    #[arg(short, long)]
    /// 是否打印调用栈。
    backtrace: bool,
    /// 目标进程号；如果 thread 为 true，则这是目标线程的线程号。
    pid: u32,
    /// 观察点类型，可以是 read(r)、write(w)、readwrite(rw) 或 execve(x)。
    /// 如果是 r、w、rw 之一，则需要指定观察点长度。有效长度为 1、2、4、8。
    /// 例如，r4 表示长度为 4 的读观察点，rw1 表示长度为 1 的读写观察点。
    r#type: String,
    /// 观察点地址，十六进制格式。0x 前缀可选。
    addr: String,
}

fn parse_len(s: &str) -> Option<u32> {
    match s {
        "1" => Some(sys::bindings::HW_BREAKPOINT_LEN_1),
        "2" => Some(sys::bindings::HW_BREAKPOINT_LEN_2),
        "4" => Some(sys::bindings::HW_BREAKPOINT_LEN_4),
        "8" => Some(sys::bindings::HW_BREAKPOINT_LEN_8),
        "" => Some(sys::bindings::HW_BREAKPOINT_LEN_1),
        _ => None,
    }
}

fn parse_watchpoint_type(s: &str) -> Option<(u32, u32)> {
    if let Some(s) = s.strip_prefix("rw") {
        let len = parse_len(s)?;
        Some((sys::bindings::HW_BREAKPOINT_RW, len))
    } else if let Some(s) = s.strip_prefix('r') {
        let len = parse_len(s)?;
        Some((sys::bindings::HW_BREAKPOINT_R, len))
    } else if let Some(s) = s.strip_prefix('w') {
        let len = parse_len(s)?;
        Some((sys::bindings::HW_BREAKPOINT_W, len))
    } else if s == "x" {
        Some((
            sys::bindings::HW_BREAKPOINT_X,
            std::mem::size_of::<nix::libc::c_long>() as u32,
        ))
    } else {
        None
    }
}

fn parse_addr(s: &str) -> Option<u64> {
    u64::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    pretty_env_logger::init();
    let args = Args::parse();

    let (ty, bp_len) = parse_watchpoint_type(&args.r#type)
        .ok_or_else(|| anyhow::anyhow!(format!("无效的观察点类型: {}", args.r#type)))?;
    let addr = parse_addr(&args.addr)
        .ok_or_else(|| anyhow::anyhow!(format!("无效的地址: {}", args.addr)))?;
    let maps = if !args.thread {
        procfs::process::Process::new(args.pid as i32)?
            .tasks()?
            .filter_map(Result::ok)
            .map(|t| {
                PerfMap::new(
                    ty,
                    addr,
                    bp_len as u64,
                    t.tid,
                    args.buf_size,
                    args.backtrace,
                )
            })
            .filter_map(|r| match r {
                Ok(m) => Some(m),
                Err(e) => {
                    error!("perf_map_open 错误: {}", e);
                    None
                }
            })
            .collect::<Vec<_>>()
    } else {
        vec![PerfMap::new(
            ty,
            addr,
            bp_len as u64,
            args.pid as i32,
            args.buf_size,
            args.backtrace,
        )?]
    };
    if maps.is_empty() {
        error!("没有有效的 perf 映射");
        return Ok(());
    }
    let (res, _, _) = futures::future::select_all(maps.into_iter().map(|m| {
        tokio::spawn(async move {
            if let Err(e) = m.events(handle_event).await {
                error!("错误: {}", e);
            }
        })
    }))
    .await;
    res?;
    Ok(())
}

fn handle_event(data: SampleData) {
    println!("-------");
    println!(
        "{}: {} {}: {}",
        "进程号".yellow().bold(),
        data.pid,
        "线程号".yellow().bold(),
        data.tid
    );
    for (i, reg) in data.regs.iter().enumerate() {
        print!("{:>5}: 0x{:016x} ", arch::id_to_str(i).bold().blue(), reg);
        if (i + 1) % 4 == 0 {
            println!();
        }
    }
    if data.regs.len() % 4 != 0 {
        println!();
    }
    if let Some(backtrace) = data.backtrace {
        println!("{}:", "调用栈".yellow().bold());
        for addr in backtrace {
            println!("  0x{:016x}", addr);
        }
    }
}
