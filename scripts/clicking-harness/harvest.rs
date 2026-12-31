//! Reads the control lists of real programs and writes them to files, for the simulation.
//! `harvest <list.txt> <folder>`: each line of the list is `name TAB what to start` (parts divided by `|`).
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
}
#[cfg(windows)]
fn main() {
    use nexus_clicking::live::*;
    let args: Vec<String> = std::env::args().collect();
    let list = std::fs::read_to_string(&args[1]).expect("list");
    let out = std::path::PathBuf::from(&args[2]);
    std::fs::create_dir_all(&out).expect("folder");
    let at_start = windows();
    for line in list.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let (name, what) = line.split_once('\t').expect("name TAB program");
        let Some(w) = start(what, 12_000) else {
            println!("{name}\tno window");
            continue;
        };
        place(w.hwnd, 20, 20, 1180, 700);
        to_front(w.hwnd);
        sleep(900);
        match dump(&w, name, &out) {
            Ok((n, ms)) => println!("{name}\t{n} parts\t{ms} ms\t{}", class(w.hwnd)),
            Err(e) => println!("{name}\t{e}"),
        }
        for h in windows().into_iter().filter(|h| !at_start.contains(h)) {
            close(h);
        }
        sleep(500);
    }
}
