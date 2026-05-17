use std::fs;
use std::io::{self};

/// Represents a simple cgroup v2 controller for reapd.
pub struct Cgroup {
    path: String,
}

impl Cgroup {
    /// Create a new cgroup under /sys/fs/cgroup
    pub fn new(name: &str) -> io::Result<Self> {
        let path = format!("/sys/fs/cgroup/{}", name);
        
        // Create cgroup directory
        fs::create_dir(&path)?;
        
        Ok(Self { path })
    }
    
    /// Attach a spawned child process into this cgroup.
    pub fn attach_child(&self, child: &std::process::Child) -> io::Result<()> {
        
        let pid = child.id();
        
        fs::write(
            format!("{}/cgroup.procs", self.path),
                pid.to_string(),
        )?;
        
        Ok(())
    }
    
    /// name of the cgroup (for informational purposes)
    pub fn name(&self) -> &str {
        &self.path
    }
    
    /// Kill ALL processes inside this cgroup (kernel-side kill)
    pub fn kill_all(&self) -> io::Result<()> {
        // cgroup v2 unified kill switch
        fs::write(format!("{}/cgroup.kill", self.path), "1")?;
        Ok(())
    }
    
    /// Optional: cleanup directory (after everything exited)
    pub fn cleanup(&self) -> io::Result<()> {
        fs::remove_dir(&self.path)?;
        Ok(())
    }
}