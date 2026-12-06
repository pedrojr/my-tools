//! Worker thread. It owns the items between the scan and the clean (the
//! Disk Cleanup handlers are COM objects tied to this thread) and reports
//! to the window through [`Event`]s.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use common::tr;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use crate::rules::{self, Places};
use crate::task::{Ctx, Event, Group, Task};
use crate::{leftovers, registry, volcache};

pub enum Command {
    Scan {
        session_days: u32,
        /// How long each item took in earlier scans, in ms, by item id.
        timings: std::collections::BTreeMap<String, u64>,
    },
    /// Items to clean, with their weight for the progress bar.
    Clean { items: Vec<(usize, u64)> },
}

pub fn spawn(repaint: impl Fn() + Send + 'static) -> (Sender<Command>, Receiver<Event>) {
    let (cmd_tx, cmd_rx) = channel::<Command>();
    let (ev_tx, ev_rx) = channel::<Event>();
    std::thread::Builder::new()
        .name("wclear-worker".into())
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let mut tasks: Vec<Box<dyn Task>> = Vec::new();
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    Command::Scan { session_days, timings } => {
                        tasks.clear(); // releases the handlers of the previous scan
                        tasks = build(session_days);
                        scan(&mut tasks, &timings, &ev_tx, &repaint);
                    }
                    Command::Clean { items } => {
                        clean(&mut tasks, &items, &ev_tx, &repaint);
                        tasks.clear();
                    }
                }
            }
            tasks.clear();
            unsafe { CoUninitialize() };
        })
        .expect("failed to start the worker thread");
    (cmd_tx, ev_rx)
}

fn build(session_days: u32) -> Vec<Box<dyn Task>> {
    let p = Places::from_env();
    let mut t: Vec<Box<dyn Task>> = Vec::new();
    t.extend(volcache::handlers().into_iter().map(|x| Box::new(x) as Box<dyn Task>));
    // File items in priority order: an earlier item keeps a file found twice.
    for group in [rules::system(&p), rules::ai(&p, session_days), rules::browsers(&p), rules::apps(&p), rules::dev(&p)]
    {
        t.extend(group.into_iter().map(|x| Box::new(x) as Box<dyn Task>));
    }
    t.push(Box::new(leftovers::empty_dirs(&p)));
    t.extend(leftovers::shortcuts(&p).into_iter().map(|x| Box::new(x) as Box<dyn Task>));
    t.extend(registry::tasks().into_iter().map(|x| Box::new(x) as Box<dyn Task>));
    t
}

/// Expected scan time of an item never timed before: a Disk Cleanup
/// handler usually takes much longer than a file rule.
fn guess_ms(group: Group) -> u64 {
    match group {
        Group::Windows => 1500,
        Group::Registry | Group::Leftovers => 400,
        _ => 150,
    }
}

fn scan(
    tasks: &mut [Box<dyn Task>],
    timings: &std::collections::BTreeMap<String, u64>,
    tx: &Sender<Event>,
    repaint: &impl Fn(),
) {
    // Every item shows up at once; sizes fill in as the scan goes.
    for (idx, t) in tasks.iter().enumerate() {
        let _ = tx.send(Event::Added { idx, info: t.info().clone() });
    }
    repaint();
    // The bar moves by each item's expected time, from the last scans.
    let expected: Vec<u64> = tasks
        .iter()
        .map(|t| timings.get(&t.info().id).copied().unwrap_or_else(|| guess_ms(t.info().group)).max(10))
        .collect();
    let total = expected.iter().sum::<u64>().max(1) as f64;
    let n = tasks.len();
    let mut done = 0u64;
    let mut ctx = Ctx::new(tx.clone());
    for (idx, t) in tasks.iter_mut().enumerate() {
        ctx.prefix = format!("{} ({}/{n}) ", tr("Analisando", "Scanning"), idx + 1);
        ctx.idx = idx;
        ctx.label = t.info().label.clone();
        let _ = tx.send(Event::Progress { fraction: (done as f64 / total) as f32, label: ctx.line("") });
        repaint();
        let _ = tx.send(Event::Pace { span: (expected[idx] as f64 / total) as f32, ms: expected[idx] });
        let start = Instant::now();
        t.scan(&mut ctx);
        let ms = start.elapsed().as_millis() as u64;
        let _ = tx.send(Event::Timed { idx, ms });
        done += expected[idx];
    }
    let _ = tx.send(Event::Progress { fraction: 1.0, label: tr("Análise concluída", "Scan finished").into() });
    let _ = tx.send(Event::ScanDone);
    repaint();
}

fn clean(tasks: &mut [Box<dyn Task>], items: &[(usize, u64)], tx: &Sender<Event>, repaint: &impl Fn()) {
    let mut ctx = Ctx::new(tx.clone());
    ctx.total = items.iter().map(|(_, w)| *w).sum::<u64>().max(1);
    let n = items.len();
    let mut freed = 0u64;
    for (i, &(idx, weight)) in items.iter().enumerate() {
        let Some(t) = tasks.get_mut(idx) else { continue };
        ctx.prefix = format!("{} ({}/{n}) ", tr("Excluindo", "Deleting"), i + 1);
        ctx.idx = idx;
        ctx.weight = weight;
        ctx.label = t.info().label.clone();
        let _ = tx.send(Event::Progress { fraction: ctx.fraction(0), label: ctx.line("") });
        repaint();
        let out = t.clean(&mut ctx);
        freed += out.bytes;
        let _ = tx.send(Event::Cleaned {
            idx,
            bytes: out.bytes,
            count: out.count,
            failed: out.failed,
            skipped: out.skipped,
        });
        ctx.base += weight;
        let _ = tx.send(Event::Progress { fraction: ctx.fraction(0), label: ctx.line("") });
        repaint();
    }
    let _ = tx.send(Event::Progress { fraction: 1.0, label: tr("Limpeza concluída", "Cleaning finished").into() });
    let _ = tx.send(Event::CleanDone { bytes: freed });
    repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scans this machine and prints what would be cleaned. Removes nothing.
    /// Run with `cargo test -p wclear -- --ignored --nocapture scan_report`.
    #[test]
    #[ignore = "reads the whole machine; run by hand"]
    fn scan_report() {
        let (cmd, events) = spawn(|| {});
        cmd.send(Command::Scan { session_days: crate::config::SESSION_DAYS, timings: Default::default() }).unwrap();
        let mut rows: Vec<(String, String, u64, u64, String)> = Vec::new();
        for ev in events.iter() {
            match ev {
                Event::Added { idx, info } => {
                    rows.resize(idx + 1, Default::default());
                    rows[idx] = (format!("{:?}", info.group), info.label, 0, 0, String::new());
                }
                Event::Renamed { idx, label, detail, .. } => {
                    rows[idx].1 = label;
                    if detail.contains('•') {
                        println!("{detail}");
                    }
                }
                Event::Found { idx, bytes, count } => (rows[idx].2, rows[idx].3) = (bytes, count),
                Event::Note { idx, text } => rows[idx].4 = text,
                Event::ScanDone => break,
                _ => {}
            }
        }
        let mut total = 0;
        for (group, label, bytes, count, note) in &rows {
            if *bytes > 0 || *count > 0 || !note.is_empty() {
                total += bytes;
                println!("{group:<10} {:>12} {count:>7}  {label} {note}", crate::app::human_size(*bytes));
            }
        }
        println!("TOTAL {}", crate::app::human_size(total));
    }

    /// Scans, cleans the items checked by default (AI sessions excluded),
    /// scans again and prints, per item, what was found, what the clean
    /// reported and what is left. It deletes files: run by hand with
    /// `cargo test -p wclear -- --ignored --nocapture clean_report`.
    #[test]
    #[ignore = "deletes temporary files and caches; run by hand"]
    fn clean_report() {
        let (cmd, events) = spawn(|| {});
        let scan = |cmd: &Sender<Command>| {
            cmd.send(Command::Scan { session_days: crate::config::SESSION_DAYS, timings: Default::default() }).unwrap();
            let mut rows: Vec<(crate::task::Info, u64, u64)> = Vec::new();
            for ev in events.iter() {
                match ev {
                    Event::Added { idx, info } => {
                        if rows.len() <= idx {
                            rows.resize(idx + 1, (info.clone(), 0, 0));
                        }
                        rows[idx].0 = info;
                    }
                    Event::Renamed { idx, label, default_on, .. } => {
                        rows[idx].0.label = label;
                        if let Some(on) = default_on {
                            rows[idx].0.default_on = on;
                        }
                    }
                    Event::Found { idx, bytes, count } => (rows[idx].1, rows[idx].2) = (bytes, count),
                    Event::ScanDone => break,
                    _ => {}
                }
            }
            rows
        };
        let before = scan(&cmd);
        let items: Vec<(usize, u64)> = before
            .iter()
            .enumerate()
            .filter(|(_, (info, b, c))| info.default_on && info.group != Group::Ai && (*b > 0 || *c > 0))
            .map(|(i, (_, b, c))| (i, crate::task::weight(*b, *c)))
            .collect();
        cmd.send(Command::Clean { items: items.clone() }).unwrap();
        let mut outcome = std::collections::HashMap::new();
        let mut progress = Vec::new();
        for ev in events.iter() {
            match ev {
                Event::Cleaned { idx, bytes, count, failed, skipped } => {
                    outcome.insert(idx, (bytes, count, failed, skipped));
                }
                Event::Progress { fraction, .. } if !fraction.is_nan() => progress.push(fraction),
                Event::CleanDone { .. } => break,
                _ => {}
            }
        }
        let after = scan(&cmd);
        let h = crate::app::human_size;
        for (idx, _) in &items {
            let (info, b, c) = &before[*idx];
            let (fb, fc, ff, fs) = outcome.get(idx).copied().unwrap_or_default();
            let left = after.iter().find(|r| r.0.id == info.id).map(|r| (r.1, r.2)).unwrap_or_default();
            println!(
                "{:<45} found {:>10} {c:>6} | freed {:>10} {fc:>6} failed {ff:>5} skipped {fs:>5} | left {:>10} {:>6}",
                info.label.chars().take(45).collect::<String>(),
                h(*b),
                h(fb),
                h(left.0),
                left.1
            );
        }
        let backwards = progress.windows(2).filter(|w| w[1] + 1e-6 < w[0]).count();
        println!("progress events {} backwards {backwards}", progress.len());
    }
}
