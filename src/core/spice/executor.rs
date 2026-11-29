use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub fn execute_spice_netlist(netlist_file_name: &str, temp_dir: &str, ngspice_exe: &str, raw_file_name: &str, timeout: Duration) -> Result<String, String> {


    let mut child = Command::new(ngspice_exe)
        .arg("-b")
        .arg(netlist_file_name)
        .current_dir(temp_dir)
        .stdin(Stdio::null())          // never wait for keyboard input
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not launch '{}': {}", ngspice_exe, e))?;

    // drain both pipes on their own threads so the child can never block on a full pipe
    let mut out_pipe = child.stdout.take().ok_or("could not capture stdout")?;
    let mut err_pipe = child.stderr.take().ok_or("could not capture stderr")?;

    let out_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out_pipe.read_to_end(&mut buf);
        buf
    });
    let err_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err_pipe.read_to_end(&mut buf);
        buf
    });

    // poll until it exits or the deadline passes
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();   // reap it, so no zombie process is left
                    return Err(format!(
                        "ngspice did not finish within {:.1} s and was killed. \
                         The circuit may be too large or the netlist may hang.",
                        timeout.as_secs_f64()
                    ));
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(format!("could not check ngspice status: {}", e)),
        }
    };

    let stdout = String::from_utf8_lossy(&out_thread.join().unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(&err_thread.join().unwrap_or_default()).to_string();

    if !status.success() {
        return Err(format!(
            "ngspice exited with {}.\nstderr: {}\nstdout: {}",
            status, stderr, stdout
        ));
    }

    if !Path::new(temp_dir).join(raw_file_name).exists() {
        return Err(format!(
            "ngspice finished but '{}' was not created.\nstdout: {}",
            raw_file_name, stdout
        ));
    }

    Ok(stdout)
}