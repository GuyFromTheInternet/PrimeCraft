//! The harness offscreen, running a short script: a fresh flat world, variables, waiting, the origin and a script
//! file with an include and a failing line. Skipped where there is no GPU.

use pc_client::ClientError;
use pc_harness::TestHarness;
use pc_harness::harness_config::HarnessConfig;
use pc_harness::reply::Status;
use std::path::PathBuf;

fn harness(name: &str) -> Option<TestHarness> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = HarnessConfig {
        game_dir: dir.clone(),
        out_dir: dir.join("screenshots"),
        port: 0,
        width: 320,
        height: 240,
        ..HarnessConfig::default()
    };
    match pc_harness::harness_main::start_offscreen(config) {
        Ok(mut h) => {
            h.on_startup().unwrap();
            Some(h)
        }
        Err(ClientError::Gpu(e)) => {
            eprintln!("no GPU, skipped: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn a_short_script_runs_headless() {
    pc_core::mth::init();
    let Some(mut h) = harness("script_headless") else { return };
    let reply = h.run_line("reset");
    assert!(reply.is_ok(), "{reply:?}");
    assert_eq!(reply.lines, ["reset: world harness, origin 0 64 0"]);

    let ticks = h.ticks;
    assert!(h.run_line("wait 3").is_ok());
    assert!(h.ticks >= ticks + 3);
    assert_eq!(h.run_line("set greeting hello there").status, Status::Ok);
    assert_eq!(h.run_line("echo $greeting, $world at $ox $oy $oz").lines, ["hello there, harness at 0 64 0"]);
    assert_eq!(h.run_line("echo $nope").message.as_deref(), Some("Unknown variable $nope"));
    assert_eq!(h.run_line("origin ~1 ~-1 ~2").lines, ["origin 1 63 2"]);

    let dir = h.config.game_dir.clone();
    std::fs::write(dir.join("inner.txt"), "echo inside\nwait x\n").unwrap();
    std::fs::write(dir.join("outer.txt"), "# a comment\necho start\ninclude inner.txt\n\necho end\n").unwrap();
    let reply = h.run_line(&format!("run \"{}\"", dir.join("outer.txt").display().to_string().replace('\\', "\\\\")));
    assert_eq!(reply.status, Status::Fail);
    assert_eq!(reply.message.as_deref(), Some("1 of 4 commands failed in outer.txt"));
    assert_eq!(
        reply.lines[..8],
        [
            "> echo start",
            "  start",
            "> echo inside",
            "  inside",
            "> wait x",
            "  ERROR (inner.txt:2): ticks must be a whole number, not 'x'; usage: wait <ticks>",
            "> echo end",
            "  end",
        ]
    );
    assert!(reply.lines[8].starts_with("outer.txt: 3 passed, 1 failed ("));
    h.client.shutdown();
    h.server.stop();
}
