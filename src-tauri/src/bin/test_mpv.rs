use libmpv2::Mpv;

fn main() {
    let mpv = Mpv::new().expect("Failed");
    println!("MPV initialized");
}