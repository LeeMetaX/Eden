use clap::{Parser, Subcommand};
use colored::*;
use nix::unistd::{Uid, Gid};
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[derive(Parser)]
#[command(name = "eden-access", about = "New Eden permission auditor")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Full filesystem permission scan
    Audit,
    /// Identity conflict map — who owns what, who runs what
    Identity,
    /// Decode /proc/net/tcp into readable connections
    Network,
}

#[derive(Debug)]
struct UserInfo {
    name: String,
    uid: u32,
    gid: u32,
    home: String,
    groups: Vec<u32>,
}

#[derive(Debug)]
struct GroupInfo {
    name: String,
    gid: u32,
    members: Vec<String>,
}

#[derive(Debug)]
struct ProcessInfo {
    pid: u32,
    uid: u32,
    comm: String,
    threads: u32,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Severity {
    Critical,
    Warning,
    Info,
}

struct Finding {
    severity: Severity,
    path: String,
    message: String,
}

fn parse_passwd() -> Vec<UserInfo> {
    let mut users = Vec::new();
    if let Ok(content) = fs::read_to_string("/etc/passwd") {
        for line in content.lines() {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 6 {
                users.push(UserInfo {
                    name: parts[0].to_string(),
                    uid: parts[2].parse().unwrap_or(0),
                    gid: parts[3].parse().unwrap_or(0),
                    home: parts[5].to_string(),
                    groups: vec![parts[3].parse().unwrap_or(0)],
                });
            }
        }
    }
    users
}

fn parse_groups() -> Vec<GroupInfo> {
    let mut groups = Vec::new();
    if let Ok(content) = fs::read_to_string("/etc/group") {
        for line in content.lines() {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 4 {
                let members: Vec<String> = parts[3]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect();
                groups.push(GroupInfo {
                    name: parts[0].to_string(),
                    gid: parts[2].parse().unwrap_or(0),
                    members,
                });
            }
        }
    }
    groups
}

fn resolve_uid(uid: u32, users: &[UserInfo]) -> String {
    users
        .iter()
        .find(|u| u.uid == uid)
        .map(|u| u.name.clone())
        .unwrap_or_else(|| uid.to_string())
}

fn resolve_gid(gid: u32, groups: &[GroupInfo]) -> String {
    groups
        .iter()
        .find(|g| g.gid == gid)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| gid.to_string())
}

fn get_processes() -> Vec<ProcessInfo> {
    let mut procs = Vec::new();
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Ok(pid) = name.parse::<u32>() {
                let uid = entry.metadata().map(|m| m.uid()).unwrap_or(0);
                let comm = fs::read_to_string(format!("/proc/{}/comm", pid))
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let threads = fs::read_dir(format!("/proc/{}/task", pid))
                    .map(|d| d.count() as u32)
                    .unwrap_or(1);
                if !comm.is_empty() {
                    procs.push(ProcessInfo { pid, uid, comm, threads });
                }
            }
        }
    }
    procs.sort_by_key(|p| p.pid);
    procs
}

fn format_perms(mode: u32) -> String {
    let mut s = String::with_capacity(10);
    let types = if mode & 0o40000 != 0 { 'd' }
        else if mode & 0o120000 == 0o120000 { 'l' }
        else { '-' };
    s.push(types);
    for shift in (0..3).rev() {
        let bits = (mode >> (shift * 3)) & 0o7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        let exec = bits & 1 != 0;
        if shift == 2 && mode & 0o4000 != 0 {
            s.push(if exec { 's' } else { 'S' });
        } else if shift == 1 && mode & 0o2000 != 0 {
            s.push(if exec { 's' } else { 'S' });
        } else if shift == 0 && mode & 0o1000 != 0 {
            s.push(if exec { 't' } else { 'T' });
        } else {
            s.push(if exec { 'x' } else { '-' });
        }
    }
    s
}

fn can_user_access(path: &Path, uid: u32, user_gids: &[u32]) -> (bool, bool, bool) {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return (false, false, false),
    };
    let mode = meta.mode();
    let file_uid = meta.uid();
    let file_gid = meta.gid();

    if uid == 0 {
        return (true, true, true);
    }

    let (r, w, x);
    if uid == file_uid {
        r = mode & 0o400 != 0;
        w = mode & 0o200 != 0;
        x = mode & 0o100 != 0;
    } else if user_gids.contains(&file_gid) {
        r = mode & 0o040 != 0;
        w = mode & 0o020 != 0;
        x = mode & 0o010 != 0;
    } else {
        r = mode & 0o004 != 0;
        w = mode & 0o002 != 0;
        x = mode & 0o001 != 0;
    }
    (r, w, x)
}

fn get_user_gids(user: &UserInfo, groups: &[GroupInfo]) -> Vec<u32> {
    let mut gids = vec![user.gid];
    for group in groups {
        if group.members.contains(&user.name) && !gids.contains(&group.gid) {
            gids.push(group.gid);
        }
    }
    gids
}

fn print_finding(f: &Finding) {
    let tag = match f.severity {
        Severity::Critical => "CRITICAL".red().bold(),
        Severity::Warning => "WARNING ".yellow().bold(),
        Severity::Info => "INFO    ".cyan(),
    };
    println!("  [{}] {} — {}", tag, f.path.white().bold(), f.message);
}

fn cmd_audit() {
    println!("{}", "═══ NEW EDEN PERMISSION AUDIT ═══".green().bold());
    println!();

    let users = parse_passwd();
    let groups = parse_groups();
    let procs = get_processes();

    // Key users
    let root_user = users.iter().find(|u| u.uid == 0);
    let claude_user = users.iter().find(|u| u.name == "claude");
    let ubuntu_user = users.iter().find(|u| u.name == "ubuntu");

    // Scan targets
    let scan_paths: Vec<(&str, &str)> = vec![
        ("/", "Root filesystem"),
        ("/opt/claude-code", "Claude Code binary (squashfs)"),
        ("/opt/env-runner", "Environment manager (squashfs)"),
        ("/run/ccr/session_token", "Session auth token"),
        ("/run/ccr", "Auth token directory"),
        ("/root", "Root home"),
        ("/root/.claude", "Claude brain"),
        ("/root/.claude/settings.json", "Claude settings"),
        ("/root/.claude/sessions", "Session data"),
        ("/root/.rustup", "Rust toolchain"),
        ("/root/.cargo", "Cargo"),
        ("/etc/redis", "Redis config"),
        ("/var/lib/redis", "Redis data"),
        ("/var/log/redis", "Redis logs"),
        ("/home/claude", "Claude user home"),
        ("/home/ubuntu", "Ubuntu user home"),
        ("/home/user/Eden", "Eden workspace"),
        ("/container_info.json", "Container metadata"),
    ];

    let mut findings: Vec<Finding> = Vec::new();

    // --- Process Identity ---
    println!("{}", "── Running Processes ──".yellow());
    let userspace: Vec<&ProcessInfo> = procs.iter().filter(|p| p.pid > 2 && p.comm.chars().next() != Some('[')).collect();
    for p in &userspace {
        let uname = resolve_uid(p.uid, &users);
        println!(
            "  PID {:>5}  {:>5} threads  {:>8}  {}",
            p.pid.to_string().white(),
            p.threads.to_string().cyan(),
            uname.green(),
            p.comm.bold()
        );
    }

    // --- Kernel threads ---
    let kthreads: usize = procs.iter().filter(|p| p.comm.starts_with('[') || p.pid <= 2).count();
    println!("  {} kernel threads", kthreads.to_string().cyan());
    println!();

    // --- Path Scan ---
    println!("{}", "── Path Permissions ──".yellow());
    println!(
        "  {:30} {:12} {:>6}:{:<6} {:10} {:10} {:10}",
        "PATH".underline(),
        "PERMS".underline(),
        "OWNER".underline(),
        "GROUP".underline(),
        "root".underline(),
        "claude".underline(),
        "ubuntu".underline(),
    );

    for (path_str, desc) in &scan_paths {
        let path = Path::new(path_str);
        if !path.exists() {
            continue;
        }
        let meta = match fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        let mode = meta.mode();
        let perms = format_perms(mode);
        let owner = resolve_uid(meta.uid(), &users);
        let group = resolve_gid(meta.gid(), &groups);

        let check_access = |user_opt: Option<&UserInfo>| -> String {
            match user_opt {
                Some(user) => {
                    let gids = get_user_gids(user, &groups);
                    let (r, w, x) = can_user_access(path, user.uid, &gids);
                    format!(
                        "{}{}{}",
                        if r { "r".green() } else { "-".red() },
                        if w { "w".green() } else { "-".red() },
                        if x { "x".green() } else { "-".red() },
                    )
                }
                None => "---".dimmed().to_string(),
            }
        };

        let root_access = check_access(root_user);
        let claude_access = check_access(claude_user);
        let ubuntu_access = check_access(ubuntu_user);

        println!(
            "  {:30} {:12} {:>6}:{:<6} {:10} {:10} {:10}  {}",
            path_str, perms, owner, group, root_access, claude_access, ubuntu_access,
            desc.dimmed()
        );

        // Generate findings
        if let Some(cu) = claude_user {
            let gids = get_user_gids(cu, &groups);
            let (r, _, x) = can_user_access(path, cu.uid, &gids);
            if !r && meta.uid() != cu.uid {
                let sev = if path_str.contains("claude") || path_str.contains("Eden") || *path_str == "/" {
                    Severity::Critical
                } else {
                    Severity::Warning
                };
                findings.push(Finding {
                    severity: sev,
                    path: path_str.to_string(),
                    message: format!(
                        "claude user (uid {}) cannot read — owned by {}:{} mode {}",
                        cu.uid, owner, group, perms
                    ),
                });
            }
            if meta.is_dir() && !x && meta.uid() != cu.uid {
                findings.push(Finding {
                    severity: Severity::Warning,
                    path: path_str.to_string(),
                    message: format!("claude user cannot traverse directory"),
                });
            }
        }

        // Check owner vs runner mismatch
        let running_uids: Vec<u32> = userspace.iter().map(|p| p.uid).collect();
        if !running_uids.contains(&meta.uid()) && meta.uid() != 0 {
            findings.push(Finding {
                severity: Severity::Info,
                path: path_str.to_string(),
                message: format!(
                    "owned by {} (uid {}) but no process runs as this user",
                    owner, meta.uid()
                ),
            });
        }
    }

    // --- SUID/SGID scan ---
    println!();
    println!("{}", "── SUID/SGID Binaries ──".yellow());
    let suid_paths = ["/usr/bin", "/usr/sbin", "/usr/lib"];
    for dir in &suid_paths {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    let mode = meta.mode();
                    if mode & 0o4000 != 0 || mode & 0o2000 != 0 {
                        let owner = resolve_uid(meta.uid(), &users);
                        let group = resolve_gid(meta.gid(), &groups);
                        let flag = if mode & 0o4000 != 0 { "SUID".red() } else { "SGID".yellow() };
                        println!(
                            "  [{}] {} {:>6}:{:<6} {}",
                            flag,
                            format_perms(mode),
                            owner,
                            group,
                            entry.path().display()
                        );
                    }
                }
            }
        }
    }

    // --- Group Membership ---
    println!();
    println!("{}", "── Group Membership Gaps ──".yellow());
    if let Some(cu) = claude_user {
        let cu_gids = get_user_gids(cu, &groups);
        let needed = ["root", "redis", "ubuntu", "docker", "sudo"];
        for needed_group in &needed {
            if let Some(g) = groups.iter().find(|g| g.name == *needed_group) {
                if !cu_gids.contains(&g.gid) {
                    findings.push(Finding {
                        severity: Severity::Warning,
                        path: format!("group:{}", needed_group),
                        message: format!(
                            "claude not in '{}' group (gid {}) — cannot access {}-owned resources",
                            needed_group, g.gid, needed_group
                        ),
                    });
                    println!(
                        "  {} claude missing from group '{}' (gid {})",
                        "●".red(),
                        needed_group.yellow(),
                        g.gid
                    );
                } else {
                    println!(
                        "  {} claude is in group '{}' (gid {})",
                        "●".green(),
                        needed_group,
                        g.gid
                    );
                }
            }
        }
    }

    // --- Findings Summary ---
    findings.sort_by(|a, b| a.severity.cmp(&b.severity));
    println!();
    println!("{}", "── Findings ──".yellow());
    let crit = findings.iter().filter(|f| f.severity == Severity::Critical).count();
    let warn = findings.iter().filter(|f| f.severity == Severity::Warning).count();
    let info = findings.iter().filter(|f| f.severity == Severity::Info).count();
    println!(
        "  {} critical  {} warnings  {} info",
        crit.to_string().red().bold(),
        warn.to_string().yellow().bold(),
        info.to_string().cyan(),
    );
    println!();
    for f in &findings {
        print_finding(f);
    }
}

fn cmd_identity() {
    println!("{}", "═══ NEW EDEN IDENTITY MAP ═══".green().bold());
    println!();

    let users = parse_passwd();
    let groups = parse_groups();
    let procs = get_processes();

    let key_users = ["root", "claude", "ubuntu"];

    for uname in &key_users {
        let user = users.iter().find(|u| u.name == *uname);
        println!("{}", format!("── {} ──", uname).yellow().bold());

        if let Some(u) = user {
            let gids = get_user_gids(u, &groups);
            let group_names: Vec<String> = gids
                .iter()
                .map(|g| resolve_gid(*g, &groups))
                .collect();

            println!("  uid: {}  gid: {}  home: {}", u.uid, u.gid, u.home);
            println!("  groups: {}", group_names.join(", "));

            // What does this user own?
            let owned_paths: Vec<&str> = vec![
                "/", "/opt/claude-code", "/opt/env-runner", "/root",
                "/root/.claude", "/home/claude", "/home/ubuntu",
                "/home/user/Eden", "/run/ccr",
            ];
            let owns: Vec<&&str> = owned_paths.iter().filter(|p| {
                Path::new(p).symlink_metadata().map(|m| m.uid() == u.uid).unwrap_or(false)
            }).collect();
            if !owns.is_empty() {
                println!("  owns: {}", owns.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ").green());
            }

            // What processes run as this user?
            let running: Vec<&ProcessInfo> = procs.iter().filter(|p| p.uid == u.uid && p.comm.chars().next() != Some('[')).collect();
            if running.is_empty() {
                println!("  runs: {}", "nothing".red());
            } else {
                for p in &running {
                    println!("  runs: PID {} {} ({} threads)", p.pid, p.comm.bold(), p.threads);
                }
            }
        } else {
            println!("  {}", "user not found".red());
        }
        println!();
    }

    // Conflict summary
    println!("{}", "── Identity Conflict ──".red().bold());
    println!("  {} owns / but runs nothing", "claude".yellow());
    println!("  {} runs everything but doesn't own /", "root".yellow());
    println!("  {} owns toolchains but runs nothing", "ubuntu".yellow());
    println!();
    println!("  Three identities. No coherent access model.");
    println!("  Processes operate as root on a filesystem owned by claude.");
}

fn cmd_network() {
    println!("{}", "═══ NEW EDEN NETWORK MAP ═══".green().bold());
    println!();

    let tcp_path = "/proc/net/tcp";
    let file = match fs::File::open(tcp_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Cannot read {}: {}", tcp_path, e);
            return;
        }
    };

    let reader = io::BufReader::new(file);
    let mut listeners = Vec::new();
    let mut established = Vec::new();
    let mut other = Vec::new();

    for line in reader.lines().skip(1).flatten() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }

        let local = decode_addr(parts[1]);
        let remote = decode_addr(parts[2]);
        let state = decode_state(parts[3]);

        match state.as_str() {
            "LISTEN" => listeners.push((local, remote, state)),
            "ESTABLISHED" => established.push((local, remote, state)),
            _ => other.push((local, remote, state)),
        }
    }

    println!("{}", "── Listening ──".yellow());
    for (local, _, state) in &listeners {
        println!("  {} {}", state.cyan(), local.white().bold());
    }

    println!();
    println!("{}", "── Established ──".yellow());
    for (local, remote, _) in &established {
        println!("  {} {} {} {}",
            local.white(),
            "→".dimmed(),
            remote.green().bold(),
            "ESTABLISHED".cyan()
        );
    }

    if !other.is_empty() {
        println!();
        println!("{}", "── Other ──".yellow());
        for (local, remote, state) in &other {
            println!("  {} {} {} {}", local.white(), "→".dimmed(), remote, state.yellow());
        }
    }

    println!();
    println!("{}", "── Summary ──".yellow());
    println!("  {} listening  {} established  {} other",
        listeners.len().to_string().cyan(),
        established.len().to_string().green(),
        other.len().to_string().yellow(),
    );

    // Unique remote endpoints
    let mut remotes: HashMap<String, usize> = HashMap::new();
    for (_, remote, _) in established.iter().chain(other.iter()) {
        *remotes.entry(remote.clone()).or_insert(0) += 1;
    }
    if !remotes.is_empty() {
        println!();
        println!("{}", "── Remote Endpoints ──".yellow());
        for (remote, count) in &remotes {
            println!("  {} × {}", count.to_string().white().bold(), remote.green());
        }
    }
}

fn decode_addr(hex: &str) -> String {
    let parts: Vec<&str> = hex.split(':').collect();
    if parts.len() != 2 {
        return hex.to_string();
    }
    let ip_hex = u32::from_str_radix(parts[0], 16).unwrap_or(0);
    let port = u16::from_str_radix(parts[1], 16).unwrap_or(0);
    let ip = format!(
        "{}.{}.{}.{}",
        ip_hex & 0xFF,
        (ip_hex >> 8) & 0xFF,
        (ip_hex >> 16) & 0xFF,
        (ip_hex >> 24) & 0xFF,
    );
    format!("{}:{}", ip, port)
}

fn decode_state(hex: &str) -> String {
    match hex {
        "01" => "ESTABLISHED".to_string(),
        "02" => "SYN_SENT".to_string(),
        "03" => "SYN_RECV".to_string(),
        "04" => "FIN_WAIT1".to_string(),
        "05" => "FIN_WAIT2".to_string(),
        "06" => "TIME_WAIT".to_string(),
        "07" => "CLOSE".to_string(),
        "08" => "CLOSE_WAIT".to_string(),
        "09" => "LAST_ACK".to_string(),
        "0A" => "LISTEN".to_string(),
        "0B" => "CLOSING".to_string(),
        _ => format!("UNKNOWN({})", hex),
    }
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Audit => cmd_audit(),
        Commands::Identity => cmd_identity(),
        Commands::Network => cmd_network(),
    }
}
