//! Cancelling a React export while its runtime does not answer: in
//! `prepare()` and in a frame.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use celesta_exporter::{ExportCancellation, ExportError, ExportOptions, ReactRuntimeOptions};
use celesta_gpu_renderer::GpuRenderError;

use crate::common::{root, skip_without_gpu};

/// Writes `source` to `film.tsx` in a new directory under `packages/cli`,
/// with `{pid}` replaced by the JSON path of `pid.txt` beside it, where the
/// entry writes its runtime's process id once it stops answering.
fn entry(source: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    let pid_file = directory.path().join("pid.txt");
    std::fs::write(
        &entry,
        source.replace("{pid}", &serde_json::to_string(&pid_file).unwrap()),
    )
    .unwrap();
    (directory, entry, pid_file)
}

/// The process id in `pid_file`, once the entry wrote it.
fn written_pid(pid_file: &Path) -> Option<String> {
    std::fs::read_to_string(pid_file)
        .ok()
        .filter(|pid| !pid.is_empty())
}

/// Whether process `pid` still runs.
#[cfg(unix)]
fn running(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether process `pid` still runs: `tasklist` lists it by its id.
#[cfg(windows)]
fn running(pid: &str) -> bool {
    let output = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .expect("tasklist runs");
    String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\""))
}

/// The names of the files in `directory`.
fn files_in(directory: &Path) -> BTreeSet<String> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// Exports `entry` to `film.mp4` beside it on another thread, cancels the
/// export once the entry wrote its runtime's process id, and checks that
/// the export ends as cancelled at once, its runtime is gone, and nothing
/// but the entry and the id is left in its directory. Returns early without
/// a GPU adapter when the export needs one before the entry stops answering.
fn cancel_once_unanswered(entry: &Path, pid_file: &Path) {
    let runtime = ReactRuntimeOptions::new("node", crate::runtime());
    let output = entry.with_file_name("film.mp4");
    let cancellation = ExportCancellation::default();
    let (sender, finished) = mpsc::channel();
    let exporting = {
        let (entry, cancellation) = (entry.to_owned(), cancellation.clone());
        std::thread::spawn(move || {
            let result = crate::exporter(ExportOptions::default()).export_react_entry_cancellable(
                &entry,
                &runtime,
                &output,
                &cancellation,
                |_| {},
            );
            let _ = sender.send(result);
        })
    };

    let deadline = Instant::now() + Duration::from_secs(60);
    let pid = loop {
        if let Some(pid) = written_pid(pid_file) {
            break pid;
        }
        match finished.try_recv() {
            Ok(Err(ExportError::Render(GpuRenderError::RequestAdapter(error)))) => {
                exporting.join().unwrap();
                skip_without_gpu(&error);
                return;
            }
            Ok(result) => panic!("the export ended before the entry hung: {result:?}"),
            Err(_) => {}
        }
        assert!(Instant::now() < deadline, "the entry did not hang");
        std::thread::sleep(Duration::from_millis(50));
    };

    let cancelled = Instant::now();
    cancellation.cancel();
    let result = finished
        .recv_timeout(Duration::from_secs(10))
        .expect("the cancel ended the export");
    exporting.join().unwrap();
    assert!(
        matches!(result, Err(ExportError::Cancelled)),
        "{:?}",
        result.err()
    );
    assert!(
        cancelled.elapsed() < Duration::from_secs(10),
        "{:?}",
        cancelled.elapsed()
    );
    assert!(!running(&pid), "the runtime {pid} still runs");
    assert_eq!(
        files_in(entry.parent().unwrap()),
        BTreeSet::from(["film.tsx".to_owned(), "pid.txt".to_owned()])
    );
}

#[test]
fn cancel_ends_a_react_export_waiting_on_prepare() {
    let (_directory, entry, pid_file) = entry(
        r##"
import { writeFileSync } from 'node:fs';
import { Composition, Rect } from '@celesta.studio/react';
export async function prepare() {
  writeFileSync({pid}, String(process.pid));
  await new Promise(() => setInterval(() => {}, 1000));
}
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Rect width={32} height={32} fill="#ff0000" />
  </Composition>;
}
"##,
    );
    cancel_once_unanswered(&entry, &pid_file);
}

#[test]
fn cancel_ends_a_react_export_waiting_on_a_frame() {
    let (_directory, entry, pid_file) = entry(
        r##"
import { writeFileSync } from 'node:fs';
import { Composition, Rect, useCurrentFrame } from '@celesta.studio/react';
function Hang() {
  if (useCurrentFrame() === 2) {
    writeFileSync({pid}, String(process.pid));
    for (;;) {}
  }
  return <Rect width={32} height={32} fill="#ff0000" />;
}
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={4}>
    <Hang />
  </Composition>;
}
"##,
    );
    cancel_once_unanswered(&entry, &pid_file);
}
