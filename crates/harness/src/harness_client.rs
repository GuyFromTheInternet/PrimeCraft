//! Sends commands to a running harness and prints the replies (Java: `HarnessClient`).
//!
//! ```text
//!   primecraft-harness client [--port n] [--wait seconds] command words...   run one command
//!   primecraft-harness client [--port n] [--wait seconds] --file script.txt   send each line of a file
//!   primecraft-harness client [--port n] [--wait seconds]                     read commands from standard input
//! ```
//!
//! `--wait` retries the connection for that long, for scripts that start the game and then drive it. A file's lines
//! all go, whatever fails. Exit code: 0 when every command succeeded, 1 when one failed or errored, 2 when the
//! harness could not be reached.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::{Duration, Instant};

/// Runs the client with its arguments; returns the exit code.
pub fn main(args: &[String]) -> i32 {
    let mut port = 25599u16;
    let mut wait_seconds = 0u64;
    let mut file = None;
    let mut words: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let has_value = i + 1 < args.len();
        if words.is_empty() && a == "--port" && has_value {
            i += 1;
            port = args[i].parse().unwrap_or(port);
        } else if words.is_empty() && a == "--wait" && has_value {
            i += 1;
            wait_seconds = args[i].parse().unwrap_or(0);
        } else if words.is_empty() && a == "--file" && has_value {
            i += 1;
            file = Some(args[i].clone());
        } else {
            words.push(a.clone());
        }
        i += 1;
    }
    let Some(socket) = connect(port, wait_seconds) else {
        eprintln!("No harness is listening on 127.0.0.1:{port}");
        return 2;
    };
    let Ok(write) = socket.try_clone() else { return 2 };
    let mut out = write;
    let mut input = BufReader::new(socket);
    let mut ok = true;
    if !words.is_empty() {
        ok = send(&join(&words), &mut input, &mut out, false);
    } else if let Some(file) = file {
        let Ok(text) = std::fs::read_to_string(&file) else {
            eprintln!("Cannot read {file}");
            return 1;
        };
        for line in text.lines() {
            let line = line.trim_matches(|c: char| c <= ' ');
            if !line.is_empty() && !line.starts_with('#') {
                ok &= send(line, &mut input, &mut out, true);
            }
        }
    } else {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let line = line.trim_matches(|c: char| c <= ' ');
            if !line.is_empty() && !line.starts_with('#') {
                ok &= send(line, &mut input, &mut out, true);
            }
        }
    }
    if ok { 0 } else { 1 }
}

/// The words as one command line, quoting again the ones the shell unquoted so they stay one argument.
pub fn join(words: &[String]) -> String {
    let mut sb = String::new();
    for w in words {
        if !sb.is_empty() {
            sb.push(' ');
        }
        let spaced = (w.contains(' ') || w.contains('\t')) && !w.starts_with('{') && !w.starts_with('[');
        if w.is_empty() || spaced {
            sb.push('"');
            sb.push_str(&w.replace('\\', "\\\\").replace('"', "\\\""));
            sb.push('"');
        } else {
            sb.push_str(w);
        }
    }
    sb
}

fn connect(port: u16, wait_seconds: u64) -> Option<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(wait_seconds);
    loop {
        match TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Some(s);
            }
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => return None,
        }
    }
}

fn send(command: &str, input: &mut impl BufRead, out: &mut impl Write, echo: bool) -> bool {
    if echo {
        println!("> {command}");
    }
    if writeln!(out, "{command}").and_then(|_| out.flush()).is_err() {
        println!("ERROR: the harness closed the connection");
        return false;
    }
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match input.read_until(b'\n', &mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let text = String::from_utf8_lossy(&buffer);
        let line = text.trim_end_matches(['\n', '\r']);
        if let Some(status) = line.strip_prefix("<<< ") {
            if status == "ok" {
                return true;
            }
            match status.strip_prefix("fail") {
                Some(rest) => println!("FAIL{rest}"),
                None => println!("ERROR{}", status.strip_prefix("error").unwrap_or(status)),
            }
            return false;
        }
        println!("{line}");
    }
    println!("ERROR: the harness closed the connection");
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_quoted_again() {
        let words: Vec<String> =
            ["echo", "two words", "", "{a: 1}", r#"say "hi""#].iter().map(|s| s.to_string()).collect();
        assert_eq!(join(&words), r#"echo "two words" "" {a: 1} "say \"hi\"""#);
    }
}
