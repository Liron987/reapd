# reapd

A lightweight Linux process supervisor using **modern cgroup v2 semantics**.

reapd executes workloads inside a dedicated cgroup boundary and provides:
- deterministic shutdown behavior
- signal forwarding
- zombie reaping
- controlled process lifecycle management

Designed for low-level Linux environments where explicit process containment matters.

> Requires Linux with cgroup v2 enabled.

---

## Overview

Traditional shell supervision (`&`, `wait`, traps, etc.) provides weak guarantees around:
- orphaned processes
- shutdown consistency
- subprocess cleanup
- signal propagation

reapd approaches the problem differently:

> use the Linux kernel's cgroup v2 interface as the primary containment boundary.

Instead of treating a workload as a single process, reapd treats it as a controlled execution domain.

---

## Features

### cgroup v2 containment
Each execution session runs inside its own dedicated cgroup.

### Deterministic shutdown
SIGINT/SIGTERM are propagated through the controlled workload boundary.

### Zombie reaping
Exited child processes are properly reaped to prevent defunct process accumulation.

### Structured lifecycle management
reapd tracks workload execution from spawn → containment → shutdown → cleanup.

### Minimal architecture
Small codebase focused on Linux process semantics rather than large orchestration layers.

---

## Usage

Run any workload under reapd supervision:

```bash
sudo reapd your_program arg1 arg2
```

reapd:

1. Creates a dedicated cgroup for the execution session
2. Spawns the target process inside that cgroup
3. Tracks and reaps child processes
4. Forwards signals (SIGINT, SIGTERM) to the entire process group/cgroup
5. Ensures clean shutdown and exit propagation
6. Removes the cgroup after termination

## Example
```bash
sudo reapd /bin/sh -c "sleep 999 & wait"
```

### Output:

```bash
pid=12345 cgroup=/sys/fs/cgroup/reapd-12345
[reapd] signal SIGINT received
[reapd] forwarding SIGINT to cgroup
[reapd] cgroup empty, shutdown complete
[reapd] exiting with code 130
```

## Design goals

reapd aims to provide:

- explicit workload containment
- predictable process cleanup
- transparent lifecycle behavior
- modern Linux-native supervision primitives
- minimal operational complexity

The project intentionally focuses on correctness and containment rather than broad orchestration features.


## Requirements
* Linux kernel
* cgroup v2 enabled and mounted
* write access to /sys/fs/cgroup

## Architecture

reapd currently uses:
- Rust
- libc FFI
- Linux cgroup v2
- signal handling via sigaction
- kernel-backed process containment


## Relationship to other tools
| Tool    | Focus                                   |
|---------|--------------------------------------------|
| tini    | Minimal PID 1 process management inside containers         |
| systemd | Full init system and service orchestration platform       |
| reapd   | Lightweight cgroup-based process containment and lifecycle supervision  |

## Roadmap

Planned areas of exploration:
- delegated cgroup support
- namespace integration
- process tree introspection
- structured event logging
- resource accounting
- execution policy hooks


## License
Licensed under the GNU General Public License v3.0.
