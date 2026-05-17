use std::env;
use std::process::{exit, Command};
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;
use std::time::Duration;

mod cgroup;
use cgroup::Cgroup;

use libc::{
    sigaction,
    sigemptyset,
    waitpid,
    ECHILD,
    SA_RESTART,
    SIGINT,
    SIGTERM,
};

/// Stores the PID of the main child process.
///
/// We use atomics instead of `static mut` so we can safely
/// access this value from both:
/// - signal handler context
/// - normal runtime context
static CHILD_PID: AtomicI32 = AtomicI32::new(0);

/// Stores the latest received signal.
///
/// Signal handler writes here.
/// Main loop reads from here.
///
/// 0 means:
/// "no pending signal"
static PENDING_SIGNAL: AtomicI32 = AtomicI32::new(0);

/// Minimal async-signal-safe signal handler.
///
/// IMPORTANT:
/// We do NOT:
/// - print
/// - allocate
/// - lock mutexes
/// - perform orchestration
///
/// We ONLY store the signal number atomically.
extern "C" fn handle_signal(sig: i32)
{
    PENDING_SIGNAL.store(sig, Ordering::Release);
}
// check if cgroup2 is supported by the system
fn check_cgroup_v2_or_exit() {
    let mounts = std::fs::read_to_string("/proc/self/mountinfo")
    .unwrap_or_default();
    
    if !mounts.contains(" - cgroup2 ") {
        eprintln!("[reapd] ERROR: cgroup v2 unified hierarchy not available");
        eprintln!("[reapd] required mount: cgroup2");
        std::process::exit(1);
    }
}
// more verbose signal names
fn signal_name(sig: i32) -> &'static str {
    match sig {
        libc::SIGINT => "SIGINT",
        libc::SIGTERM => "SIGTERM",
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGABRT => "SIGABRT",
        libc::SIGFPE => "SIGFPE",
        libc::SIGILL => "SIGILL",
        libc::SIGBUS => "SIGBUS",
        _ => "UNKNOWN",
    }
}

// ---------------------------------------------------------------------------------------------
fn main()
{
    let mut args = env::args();
    
    // skip program name
    args.next();
    
    let program = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("usage: reapd <program> [args...]");
            exit(1);
        }
    };
    
    // make sure the system supports cgroups2 before proceeding
    check_cgroup_v2_or_exit();
    
    // create cgroup (session-based)
    let cg = Cgroup::new(&format!("reapd-{}", std::process::id()))
    .expect("failed to create cgroup");
    
    let child_args: Vec<String> = args.collect();
    
    // Spawn child process.
    //
    // pre_exec() runs:
    // AFTER fork()
    // BEFORE execve()
    //
    // We create a new session/process-group for the child tree
    // so we can signal the entire subtree later.
    let child = Command::new(&program)
        .args(&child_args)
        .spawn()
        .unwrap();
    
    // Store child PID globally.
    CHILD_PID.store(child.id() as i32, Ordering::SeqCst);
    
    cg.attach_child(&child).expect("failed to enter cgroup");
    let name = cg.name();
    
    println!(
        "pid={} cgroup={}",
        std::process::id(),
             name
    );
    
    // Configure signal handler structure.
    unsafe {
        
        let mut sa: libc::sigaction = std::mem::zeroed();
        
        // Register our signal handler callback.
        sa.sa_sigaction = handle_signal as *const () as usize;
        
        // Restart interrupted syscalls automatically.
        sa.sa_flags = SA_RESTART;
        
        // Empty signal mask:
        // do not block additional signals while handler runs.
        sigemptyset(&mut sa.sa_mask);
        
        // Register handler for Ctrl+C
        sigaction(SIGINT, &sa, std::ptr::null_mut());
        
        // Register handler for graceful termination
        sigaction(SIGTERM, &sa, std::ptr::null_mut());
    }
    
    let mut exit_code = 0;
    
    loop {
        
        // Check if a signal was received.
        //
        // swap(0):
        // - retrieves current value
        // - resets it back to 0
        let sig = PENDING_SIGNAL.swap(0, Ordering::Acquire);
        
        if sig != 0 {
            
            println!("[reapd] signal {} received", signal_name(sig));
            
            let pid = CHILD_PID.load(Ordering::SeqCst);
            
            if pid > 0 {
                
                println!(
                    "[reapd] forwarding signal {} to cgroup {}",
                    signal_name(sig),
                    name
                );
                
                cg.kill_all().expect("cgroup kill failed");
            }
        }
        
        unsafe {
            
            let mut status: i32 = 0;
            
            // waitpid(-1):
            // reap ANY child process.
            //
            // WNOHANG:
            // do NOT block if no child exited yet.
            let pid = waitpid(-1, &mut status, libc::WNOHANG);
            
            if pid > 0 {
                
                println!("[reapd] reaped cgroup {}", name);
                
                let main_pid = CHILD_PID.load(Ordering::SeqCst);
                
                // Track exit status of the main child.
                if pid == main_pid {
                    
                    if libc::WIFEXITED(status) {
                        
                        exit_code = libc::WEXITSTATUS(status);
                        
                    } else if libc::WIFSIGNALED(status) {
                        
                        exit_code = 128 + libc::WTERMSIG(status);
                    }
                    
                    // Main supervised process exited.
                    //
                    // We intentionally keep draining children
                    // until ECHILD occurs.
                    CHILD_PID.store(0, Ordering::SeqCst);
                }
                
            } else if pid == -1 {
                
                let errno = *libc::__errno_location();
                
                // ECHILD means:
                // kernel says no child processes remain.
                if errno == ECHILD {
                    
                    println!("[reapd] cgroup empty, shutdown complete");
                    
                    break;
                }
            }
        }
        
        // Prevent busy-loop CPU spinning.
        thread::sleep(Duration::from_millis(100));
    }
    
    // clean the cgroup created
    cg.cleanup().expect("cgroup cleanup failed");
    
    println!("[reapd] exiting with code {}", exit_code);
    
    exit(exit_code);
}