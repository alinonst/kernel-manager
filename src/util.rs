//! 通用工具：命令执行（流式输出）、网络可达性探测、权限判断。

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// 日志回调类型：`Arc<dyn Fn(&str)>`，可克隆后跨线程传入子进程输出流。
pub type LogFn = Arc<dyn Fn(&str) + Send + Sync>;

/// 以当前工作目录流式运行命令，stdout/stderr 逐行回调。
///
/// 返回进程退出码；仅当进程无法启动时才返回 `Err`。
pub fn run_stream(
    program: &str,
    args: &[&str],
    on_line: impl Fn(&str) + Send + Sync + 'static,
) -> Result<i32, String> {
    run_stream_env_in(None, program, args, &[], on_line)
}

/// 流式运行命令并附加环境变量（供 pacman 的 `LC_ALL=C` 使用）。
pub fn run_stream_env(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
    on_line: impl Fn(&str) + Send + Sync + 'static,
) -> Result<i32, String> {
    run_stream_env_in(None, program, args, env, on_line)
}

/// 在指定工作目录中流式运行命令（供 makepkg 等需要在包目录内执行的场景）。
pub fn run_stream_in(
    cwd: Option<&str>,
    program: &str,
    args: &[&str],
    on_line: impl Fn(&str) + Send + Sync + 'static,
) -> Result<i32, String> {
    run_stream_env_in(cwd, program, args, &[], on_line)
}

/// 流式运行命令的完整实现：工作目录 + 环境变量。
///
/// 实现细节：stdout/stderr 各起一个线程逐行回调，主线程等待进程结束。
/// 回调被包装为 `Arc<dyn Fn>` 以便两个线程安全共享。
///
/// `pub` 供 AUR 后端的 runuser 构建场景使用。
pub fn run_stream_env_in(
    cwd: Option<&str>,
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
    on_line: impl Fn(&str) + Send + Sync + 'static,
) -> Result<i32, String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .envs(env.iter().map(|(k, v)| (*k, *v)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 {program}: {e}"))?;
    let stdout = child.stdout.take().expect("stdout");
    let stderr = child.stderr.take().expect("stderr");
    let cb: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(on_line);
    let cb_out = cb.clone();
    let cb_err = cb.clone();
    let t_out = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            cb_out(&line);
        }
    });
    let t_err = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            cb_err(&line);
        }
    });
    let status = child.wait().map_err(|e| format!("等待进程失败: {e}"))?;
    let _ = t_out.join();
    let _ = t_err.join();
    status.code().ok_or_else(|| format!("{program} 被信号终止"))
}

/// 一次性运行命令并捕获全部 stdout（stderr 并入错误信息）。
pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    run_env(program, args, &[])
}

/// 与 [`run`] 相同，但允许附加环境变量。
pub fn run_env(program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = Command::new(program);
    cmd.args(args).envs(env.iter().map(|(k, v)| (*k, *v)));
    let out = cmd
        .output()
        .map_err(|e| format!("无法启动 {program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(format!(
            "{program} 退出码 {:?}\n{stdout}{stderr}",
            out.status.code()
        ))
    }
}

/// 运行命令并忽略输出，仅关心成功与否。
pub fn run_quiet(program: &str, args: &[&str]) -> Result<(), String> {
    run(program, args).map(|_| ())
}

/// 与 [`run_quiet`] 相同，但允许附加环境变量。
pub fn run_quiet_env(program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    run_env(program, args, env).map(|_| ())
}

/// 检测命令是否可执行（通过 `--version` 探活）。
pub fn exists(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// 探测 URL 是否可达：发起 GET 并确认能读到响应体首字节。
///
/// 用于镜像源的连通性探测（如 USTC CachyOS 镜像）。
pub fn probe_url(url: &str, timeout: Duration) -> bool {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .new_agent();
    match agent.get(url).call() {
        Ok(resp) => {
            let mut reader = resp.into_body().into_reader();
            let mut buf = [0u8; 64];
            match reader.read(&mut buf) {
                Ok(n) => n > 0,
                Err(_) => false,
            }
        }
        Err(_) => false,
    }
}

/// 判断当前进程是否以 root 运行（通过 `id -u`）。
pub fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(|uid| uid == 0)
        .unwrap_or(false)
}
