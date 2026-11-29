//! Worker thread. It owns the items between the scan and the clean (the
//! Disk Cleanup handlers are COM objects tied to this thread) and reports
//! to the window through [`Event`]s.

use std::sync::mpsc::{Receiver, Sender, channel};

use common::tr;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use crate::rules::{self, Places};
use crate::task::{Ctx, Event, Task};
use crate::{leftovers, registry, volcache};

pub enum Command {
    Scan {
        session_days: u32,
    },
    /// Items to clean, with their weight for the progress bar.
    Clean {
        items: Vec<(usize, u64)>,
    },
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
                    Command::Scan { session_days } => {
                        tasks.clear(); // releases the handlers of the previous scan
                        tasks = build(session_days);
                        scan(&mut tasks, &ev_tx, &repaint);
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

fn scan(tasks: &mut [Box<dyn Task>], tx: &Sender<Event>, repaint: &impl Fn()) {
    // Every item shows up at once; sizes fill in as the scan goes.
    for (idx, t) in tasks.iter().enumerate() {
        let _ = tx.send(Event::Added { idx, info: t.info().clone() });
    }
    repaint();
    let n = tasks.len().max(1);
    let mut ctx = Ctx::new(tx.clone());
    ctx.prefix = format!("{} ", tr("Analisando:", "Scanning:"));
    for (idx, t) in tasks.iter_mut().enumerate() {
        ctx.idx = idx;
        ctx.label = t.info().label.clone();
        let _ = tx.send(Event::Progress { fraction: idx as f32 / n as f32, label: ctx.line("") });
        repaint();
        t.scan(&mut ctx);
    }
    let _ = tx.send(Event::Progress { fraction: 1.0, label: tr("Análise concluída", "Scan finished").into() });
    let _ = tx.send(Event::ScanDone);
    repaint();
}

fn clean(tasks: &mut [Box<dyn Task>], items: &[(usize, u64)], tx: &Sender<Event>, repaint: &impl Fn()) {
    let mut ctx = Ctx::new(tx.clone());
    ctx.prefix = format!("{} ", tr("Excluindo:", "Deleting:"));
    ctx.total = items.iter().map(|(_, w)| *w).sum::<u64>().max(1);
    let mut freed = 0u64;
    for &(idx, weight) in items {
        let Some(t) = tasks.get_mut(idx) else { continue };
        ctx.idx = idx;
        ctx.label = t.info().label.clone();
        let _ = tx.send(Event::Progress { fraction: ctx.base as f32 / ctx.total as f32, label: ctx.line("") });
        repaint();
        let out = t.clean(&mut ctx);
        freed += out.bytes;
        let _ = tx.send(Event::Cleaned { idx, bytes: out.bytes, count: out.count, failed: out.failed });
        ctx.base += weight;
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
        cmd.send(Command::Scan { session_days: crate::config::SESSION_DAYS }).unwrap();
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
}
