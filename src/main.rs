mod app_index;
mod catalog;
mod hotkey;
mod kestrel;
mod launcher;

fn main() {
    kestrel::Kestrel::run();
}
