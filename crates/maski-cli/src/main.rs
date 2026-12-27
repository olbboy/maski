//! `maski` for terminals, scripts and CI. Same core and same data as the desktop app.
#[cfg(feature = "dev-server")]
mod dev_server;

use clap::{Parser, Subcommand};
use maski_core::agents::Env;
use maski_core::deploy::Change;
use maski_core::views::{CellState, Flag};
use maski_core::{Error, Maski, Result, api, library};
use serde_json::{Value, json};
use std::process::ExitCode;
use std::sync::Arc;

#[derive(Parser)]
#[command(name = "maski", version, about = "Đúng bản skill đã thử, cho đúng ADE, quay lui được.")]
struct Args {
    /// In JSON thay cho chữ
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Việc cần để ý. Trả mã 1 khi có thư mục lệch hoặc mất, dùng được trong CI
    Status,
    /// Liệt kê skill
    Skills,
    /// Ghi nhận những bản đang nằm trên máy, không sửa thư mục nào
    Adopt { skills: Vec<String> },
    /// Xem trước, và triển khai khi có --yes
    Deploy {
        skill: String,
        /// Mã release, hoặc `latest`
        release: String,
        /// Mã agent, ví dụ claude, codex, cursor
        #[arg(long, required = true)]
        agent: Vec<String>,
        /// Mã hoặc tên dự án; bỏ trống là toàn máy
        #[arg(long)]
        project: Option<String>,
        /// Lý do, bắt buộc khi có cảnh báo cần xác nhận
        #[arg(long)]
        reason: Option<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Đưa một lần triển khai về trạng thái trước đó
    Rollback {
        id: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Hỏi các kho nguồn xem có bản mới không
    Check,
    /// Gọi thẳng một lệnh của lõi, ví dụ: maski call skill '{"name":"pdf"}'
    Call {
        method: String,
        #[arg(default_value = "{}")]
        params: String,
    },
    #[cfg(feature = "dev-server")]
    /// Máy chủ cục bộ cho lúc phát triển giao diện
    Serve {
        #[arg(long, default_value_t = 4417)]
        port: u16,
        /// Dùng một máy giả trong thư mục này: home, bin và data đều nằm ở đó
        #[arg(long)]
        machine: Option<std::path::PathBuf>,
    },
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(code) => code,
        Err(e) if args.json => {
            println!("{}", json!({"error": e}));
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("Lỗi {}: {}", e.code, e.detail);
            ExitCode::from(2)
        }
    }
}

fn run(args: &Args) -> Result<ExitCode> {
    let env = environment(&args.command).ok_or_else(|| Error::new("env.noHome", ""))?;
    let data = library::default_data_dir(&env).ok_or_else(|| Error::new("env.noDataFolder", ""))?;
    let m = Arc::new(Maski::open(env, data)?);
    let show = |v: &Value, text: &dyn Fn()| {
        if args.json {
            println!("{v:#}");
        } else {
            text();
        }
    };
    match &args.command {
        Command::Status => {
            let o = m.overview()?;
            show(&serde_json::to_value(&o)?, &|| {
                println!("{} skill, {} vị trí, {} đã ghi nhận", o.skills, o.places, o.tracked);
                for g in &o.attention {
                    println!("\n{} ({})", flag(g.flag), g.entries.len());
                    g.entries.iter().for_each(|e| println!("  {}", e.skill));
                }
            });
            let bad =
                o.attention.iter().any(|g| matches!(g.flag, Flag::Drifted | Flag::Missing)) || !o.stuck.is_empty();
            return Ok(ExitCode::from(u8::from(bad)));
        }
        Command::Skills => {
            let rows = m.skills()?;
            show(&serde_json::to_value(&rows)?, &|| {
                for r in &rows {
                    let flags: Vec<&str> = r.flags.iter().map(|f| flag(*f)).collect();
                    println!(
                        "{:<38} {:>3} vị trí  {:>2} bản  {}",
                        r.name,
                        r.places,
                        r.variants.len(),
                        flags.join(", ")
                    );
                }
            });
        }
        Command::Adopt { skills } => {
            let n = m.adopt(skills)?;
            show(&json!(n), &|| println!("Đã ghi nhận {n} vị trí."));
        }
        Command::Deploy { skill, release, agent, project, reason, yes } => {
            return deploy(&m, args.json, skill, release, agent, project.as_deref(), reason.as_deref(), *yes);
        }
        Command::Rollback { id, reason } => {
            let d = m.rollback(id, reason.as_deref())?;
            show(&serde_json::to_value(&d)?, &|| println!("Đã quay lui bằng lượt {}.", d.id));
        }
        Command::Check => {
            let r = m.check_sources(None)?;
            show(&serde_json::to_value(&r)?, &|| {
                for c in &r {
                    let what = match c.state.as_str() {
                        "new" => "có bản mới, chờ xem",
                        "current" => "không đổi",
                        _ => c.error.as_deref().unwrap_or("lỗi"),
                    };
                    println!("{:<38} {what}", c.skill);
                }
            });
        }
        Command::Call { method, params } => println!("{:#}", api::call(&m, method, &serde_json::from_str(params)?)?),
        #[cfg(feature = "dev-server")]
        Command::Serve { port, .. } => dev_server::serve(&m, *port)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// The real machine, or for tests a made-up one that shares nothing with it.
fn environment(command: &Command) -> Option<Env> {
    #[cfg(feature = "dev-server")]
    if let Command::Serve { machine: Some(dir), .. } = command {
        let dir = std::path::absolute(dir).ok()?;
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let data = dir.join("data").display().to_string();
        let vars = [("PATH".to_string(), path), ("MASKI_DATA".to_string(), data)];
        return Some(Env { home: dir.join("home"), vars: vars.into_iter().collect() });
    }
    let _ = command;
    Env::from_system()
}

#[allow(clippy::too_many_arguments)]
fn deploy(
    m: &Maski,
    as_json: bool,
    skill: &str,
    release: &str,
    agents: &[String],
    project: Option<&str>,
    reason: Option<&str>,
    yes: bool,
) -> Result<ExitCode> {
    let detail = m.skill(skill)?;
    let release = match release {
        "latest" => detail.row.latest.map(|r| r.id).ok_or_else(|| Error::new("skill.noReadyRelease", skill))?,
        id => id.to_string(),
    };
    let scope = match project {
        None => "global".to_string(),
        Some(p) => {
            let row = detail.matrix.iter().find(|r| r.path.is_some() && (r.scope == p || r.name == p));
            row.map(|r| r.scope.clone()).ok_or_else(|| Error::new("project.notFound", p))?
        }
    };
    let changes: Vec<Change> = agents
        .iter()
        .map(|a| Change { skill: skill.into(), agent: a.clone(), scope: scope.clone(), release: Some(release.clone()) })
        .collect();
    let plan = m.plan(&changes)?;
    if !as_json {
        for i in &plan.items {
            println!("{}  +{} ~{} -{}", i.path, i.added, i.modified, i.removed);
            i.notices.iter().for_each(|n| println!("  {:?}: {} {}", n.severity, n.code, n.params.join(" ")));
        }
    }
    if !yes {
        if as_json {
            println!("{:#}", serde_json::to_value(&plan)?);
        } else {
            println!("\nMới là xem trước, chưa ghi gì. Thêm --yes để triển khai.");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let d = m.deploy(&changes, &plan.token, reason)?;
    if as_json {
        println!("{:#}", serde_json::to_value(&d)?);
    } else {
        println!("Đã triển khai. Quay lui: maski rollback {}", d.id);
    }
    // Confirms with a fresh scan instead of trusting that the write succeeded.
    m.rescan()?;
    let after = m.skill(skill)?;
    let cells = after.matrix.iter().filter(|r| r.scope == scope).flat_map(|r| &r.cells);
    let ok = cells.filter(|c| agents.contains(&c.agent)).all(|c| c.state == CellState::InSync);
    Ok(ExitCode::from(u8::from(!ok)))
}

fn flag(f: Flag) -> &'static str {
    match f {
        Flag::Drifted => "bị sửa sau khi triển khai",
        Flag::Missing => "mất thư mục",
        Flag::Ambiguous => "agent thấy nhiều bản",
        Flag::Diverged => "lệch bản",
        Flag::Candidate => "có bản mới chờ xem",
        Flag::Outdated => "chưa dùng bản mới nhất",
        Flag::Broken => "hỏng",
        Flag::Malformed => "phần khai báo lỗi",
        Flag::Untracked => "chưa ghi nhận",
    }
}
