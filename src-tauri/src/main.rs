// Release derlemesinde konsol penceresi acilmaz.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fade_launcher_lib::run()
}
