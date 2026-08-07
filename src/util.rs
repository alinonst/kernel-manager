use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

pub type LogFn = Box<dyn Fn(&str) + Send>;

pub fn run_stream(
    program: &str,
    args: &[&str],
    on_line: impl Fn(&str) + Send + 'static,
) -> Result<i32, String> {
    run_stream_in(None, program, args, on_line)
}

pub fn run_stream_in(
    cwd: Option<&str>,
    program: &str,
    args: &[&str],
    on_line: impl Fn(&str) + Send + 'static,
) -> Result<i32, String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 {program}: {e}"))?;
    let stdout = child.stdout.take().expect("stdout");
    let stderr = child.stderr.take().expect("stderr");
    let t_out = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            on_line(&line);
        }
    });
    let t_err = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            on_line(&line);
        }
    });
    let status = child.wait().map_err(|e| format!("等待进程失败: {e}"))?;
    let _ = t_out.join();
    let _ = t_err.join();
    status.code().ok_or_else(|| format!("{program} 被信号终止"))
}

pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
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

pub fn run_quiet(program: &str, args: &[&str]) -> Result<(), String> {
    run(program, args).map(|_| ())
}

pub fn exists(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_url(url: &str, timeout: Duration) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(timeout)
        .timeout_read(timeout)
        .build();
    match agent.get(url).call() {
        Ok(resp) => {
            let mut body = resp.into_body();
            let mut buf = [0u8; 64];
            match body.read(&mut buf) {
                Ok(n) => n > 0,
                Err(_) => false,
            }
        }
        Err(_) => false,
    }
}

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
