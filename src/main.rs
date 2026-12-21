mod app_index;
mod catalog;
mod hotkey;
mod kestrel;
mod launcher;
mod settings;

fn main() {
    kestrel::Kestrel::run();
}
